/**
 * Mock 提醒调度核心：暂停机、下次触发时间与到点分发。
 *
 * Rust 阶段这套逻辑常驻后台进程；Mock 阶段由 `installMock()` 每秒调用 `tick()` 模拟。
 * 本模块只负责判定与改状态（`state.page` / `state.corner` / `state.player`），
 * 改完通过 `emitter.emit` 通知前端。
 *
 * 约定：
 * - 暂停状态、状态文字、胶囊与圆点的取值全部来自这里，命令行与界面不重复判断；
 * - 提醒内容取草稿列表 `state.reminders`（编辑即时影响调度），设置取已生效的 `configApplied`；
 * - 定时器只在本模块与 `installMock()` 出现，组件侧不排程。
 */
import { EVENT_NAMES } from '../api/events';
import type {
  AppConfig,
  Id,
  LibraryItem,
  PauseSource,
  Reminder,
  ShellView,
  ToastItem,
  TrayDotState,
} from '../api/types';
import { NO_VIDEO, RANDOM_CONTENT } from '../api/types';
import { emit } from './emitter';
import { playCue } from './media';
import { isDirty } from './ops/settings-state';
import { scheduleText } from './ops/shared-views';
import { createInitialCorner, createInitialPage } from './seed';
import { state } from './state';

/** 到点判定容差：超过 60 秒的错过不再补（计划 3.3.4 第 7 条）。 */
const MISS_SKIP_MS = 60_000;

/** 一天的毫秒数，用于定时提醒跨天。 */
const DAY_MS = 24 * 60 * 60 * 1000;

/** 用户在暂停时段内手动恢复过的时段键集合，键为 `${from}-${to}`。 */
export const suppressedWindow = new Set<string>();

/** 上一次参与计算的间隔分钟数，用于识别「间隔被改动」并立即重排。 */
const seenGap = new Map<Id, number>();

/** 进程内提示条自增序号，避免同一毫秒内 id 重复。 */
let toastSeq = 0;

/**
 * 清空调度模块自己的运行时集合。
 *
 * `resetState()` 只换状态字段，模块级的抑制集合、间隔快照与提示条序号
 * 需要单独清掉，`window.__jjMock.seed()` 后调度的行为才真正回到初始态。
 */
export function resetSchedulerRuntime(): void {
  suppressedWindow.clear();
  seenGap.clear();
  toastSeq = 0;
}

/** 到点后挑选的内容组合。 */
export interface PickedContent {
  /** 最终展示形态。 */
  mode: 'video' | 'image';
  /** 选中的视频，背景图模式下可能为 `null`。 */
  video: LibraryItem | null;
  /** 选中的背景图，没有图片时为 `null`。 */
  bg: LibraryItem | null;
}

/** 把秒数格式化成 `mm:ss`，与原型 `fmt()` 一致。 */
function fmtClock(totalSeconds: number): string {
  const seconds = Math.max(0, Math.round(totalSeconds));
  const minutes = Math.floor(seconds / 60);
  return `${String(minutes).padStart(2, '0')}:${String(seconds % 60).padStart(2, '0')}`;
}

/** 把秒数格式化成「3 分 20 秒」，与原型 `fmtSpan()` 一致。 */
function fmtSpan(totalSeconds: number): string {
  const seconds = Math.max(0, Math.round(totalSeconds));
  const minutes = Math.floor(seconds / 60);
  const rest = seconds % 60;
  if (!minutes) {
    return `${rest} 秒`;
  }
  return `${minutes} 分${rest ? ` ${rest} 秒` : '钟'}`;
}

/** 把 `HH:MM` 解析成分钟数，非法值返回 `null`。 */
function minutesOf(text: string): number | null {
  const matched = /^(\d{1,2}):(\d{2})$/.exec(String(text ?? '').trim());
  if (!matched) {
    return null;
  }
  const hours = Number(matched[1]);
  const minutes = Number(matched[2]);
  if (hours > 23 || minutes > 59) {
    return null;
  }
  return hours * 60 + minutes;
}

/** 当前时刻的分钟数。 */
function nowMinutes(date = new Date()): number {
  return date.getHours() * 60 + date.getMinutes();
}

/** 判断某个分钟数是否落在 `from–to` 区间内；起止相同视为无时段。 */
function withinWindow(from: string, to: string, current: number): boolean {
  const start = minutesOf(from);
  const end = minutesOf(to);
  if (start === null || end === null || start === end) {
    return false;
  }
  return start < end ? current >= start && current < end : current >= start || current < end;
}

/** 提醒自身的生效时段是否包含当前时间。 */
function reminderInWindow(reminder: Reminder, current: number): boolean {
  return withinWindow(reminder.from, reminder.to, current);
}

/** 暂停时段键，`suppressedWindow` 与状态镜像都用它。 */
function windowKey(config: AppConfig): string {
  return `${config.pauseFrom}-${config.pauseTo}`;
}

/** 把内部抑制集合同步成状态里的布尔字段。 */
function syncSuppressedFlag(): void {
  state.scheduler.suppressedWindow = suppressedWindow.has(windowKey(state.configApplied));
}

/** 清空抑制集合里不属于当前时段键的记录。 */
function pruneSuppressed(config: AppConfig): void {
  if (!state.scheduler.suppressedWindow) {
    suppressedWindow.clear();
    return;
  }
  const keep = windowKey(config);
  for (const key of Array.from(suppressedWindow)) {
    if (key !== keep) {
      suppressedWindow.delete(key);
    }
  }
  syncSuppressedFlag();
}

/**
 * 判断当前是否处于自动暂停时段。
 *
 * @returns 时段开关打开、起止填完整且当前时间落在区间内时为 `true`
 */
export function inPauseWindow(): boolean {
  const config = state.configApplied;
  if (!config.pauseWindow) {
    return false;
  }
  return withinWindow(config.pauseFrom, config.pauseTo, nowMinutes());
}

/**
 * 暂停全部提醒，只记录第一个原因。
 *
 * @param reason 暂停来源：手动、时段或全屏
 * @returns 本次是否真正进入暂停；已在暂停中返回 `false`
 */
export function pauseAll(reason: PauseSource): boolean {
  if (state.scheduler.pauseReason !== null) {
    return false;
  }
  state.scheduler.pauseReason = reason;
  state.scheduler.pausedUntil = reason === 'window' ? state.configApplied.pauseTo : null;
  notifyShell();
  return true;
}

/**
 * 解除暂停。
 *
 * @param reason 指定来源时只在来源匹配时解除；省略表示强制解除
 * @returns 是否由本次调用解除
 */
export function resumeAll(reason?: PauseSource | null): boolean {
  if (state.scheduler.pauseReason === null) {
    return false;
  }
  if (reason && state.scheduler.pauseReason !== reason) {
    return false;
  }
  state.scheduler.pauseReason = null;
  state.scheduler.pausedUntil = null;
  ensureNextFires();
  notifyShell();
  return true;
}

/**
 * 用户从胶囊或菜单手动暂停。
 *
 * @returns 是否由本次调用进入暂停
 */
export function pauseFromUser(): boolean {
  return pauseAll('manual');
}

/**
 * 用户手动恢复提醒。
 *
 * 若恢复时仍处于暂停时段内，记录本时段已抑制，避免下一次时段检查立刻重新暂停。
 *
 * @returns 是否由本次调用解除暂停
 */
export function resumeFromUser(): boolean {
  if (!resumeAll(null)) {
    return false;
  }
  const config = state.configApplied;
  if (inPauseWindow()) {
    suppressedWindow.add(windowKey(config));
    syncSuppressedFlag();
  }
  ensureNextFires();
  return true;
}

/**
 * 时段检查：进入时段自动暂停，离开时段自动恢复。
 *
 * 每 20 秒由 `installMock()` 调用一次；用户在时段内手动恢复过的时段不再自动暂停。
 */
export function checkPauseWindow(): void {
  if (state.shell.appQuit) {
    return;
  }
  const config = state.configApplied;
  if (!inPauseWindow()) {
    suppressedWindow.clear();
    syncSuppressedFlag();
    if (state.scheduler.pauseReason === 'window' && resumeAll('window')) {
      pushToast('暂停时段结束', '提醒已按原计划恢复。');
    }
    return;
  }

  pruneSuppressed(config);
  if (state.scheduler.pauseReason !== null) {
    return;
  }
  if (suppressedWindow.has(windowKey(config))) {
    return;
  }
  if (pauseAll('window')) {
    pushToast('已开始暂停全部提醒', `所有弹窗、锁屏与提醒暂停到 ${config.pauseTo || '时段结束'}。`);
  }
}

/**
 * 设置页的暂停状态文字。
 *
 * @returns 运行中 / 时段内自动暂停 / 已暂停 / 全屏播放中 / 暂停到 HH:MM
 */
export function pauseStatusText(): string {
  const config = state.configApplied;
  const reason = state.scheduler.pauseReason;
  if (reason === null) {
    if (config.pauseWindow && inPauseWindow() && !suppressedWindow.has(windowKey(config))) {
      return '时段内自动暂停';
    }
    return '运行中';
  }
  if (reason === 'stage') {
    return '全屏播放中';
  }
  if (reason === 'window') {
    return `暂停到 ${config.pauseTo || '时段结束'}`;
  }
  return '已暂停';
}

/**
 * 任务栏暂停胶囊文案。
 *
 * @returns 未暂停时为空串（胶囊不显示）
 */
export function pillText(): string {
  const reason = state.scheduler.pauseReason;
  if (reason === null) {
    return '';
  }
  if (reason === 'stage') {
    return '全屏中 · 提醒暂停';
  }
  if (reason === 'window') {
    return `已暂停至 ${state.configApplied.pauseTo || '时段结束'}`;
  }
  return '提醒已暂停';
}

/**
 * 托盘菜单里暂停项右侧的状态文字。
 *
 * @returns 与设置页相同的五种状态文字
 */
export function menuPauseText(): string {
  return pauseStatusText();
}

/**
 * 托盘圆点状态，优先级：护眼播放 > 暂停 > 提醒中 > 常态。
 *
 * @returns 圆点状态
 */
export function dotState(): TrayDotState {
  if (state.player.open) {
    return 'eyecare';
  }
  if (state.scheduler.pauseReason !== null || state.shell.appQuit) {
    return 'paused';
  }
  if (state.corner.open) {
    return 'reminding';
  }
  return 'normal';
}

/**
 * 组装外壳视图，供调度改动状态后广播 `shell://changed`。
 *
 * 调度自己改不了窗口与设置，但会改暂停、圆点与提示条，因此外壳视图在这里统一成型；
 * 01 的壳 handler 复用本函数，避免两处拼装产生偏差。
 *
 * @returns 完整的外壳视图
 */
export function buildShellView(): ShellView {
  const config = state.configApplied;
  return {
    win: state.shell.win,
    appQuit: state.shell.appQuit,
    dirty: isDirty(),
    theme: resolvedTheme(),
    paused: state.scheduler.pauseReason !== null,
    pauseReason: state.scheduler.pauseReason,
    pauseStatusText: pauseStatusText(),
    pillText: pillText(),
    menuPauseText: menuPauseText(),
    pausedUntil: state.scheduler.pausedUntil,
    dotState: dotState(),
    trayMenuOpen: state.shell.trayMenuOpen,
    previewMenuOpen: state.shell.previewMenuOpen,
    settingsTab: state.shell.settingsTab,
    position: config.position,
    toasts: [...state.toasts],
    hotkeyRecording: state.shell.hotkeyRecording,
    clock: state.shell.clock || fmtClock(nowMinutes() * 60),
    boardMaxed: state.board.maxed,
  };
}

/** 解析当前生效的配色，「跟随系统」时读系统偏好。 */
function resolvedTheme(): 'light' | 'dark' {
  const mode = state.configApplied.themeMode;
  if (mode === 'dark') {
    return 'dark';
  }
  if (mode === 'light') {
    return 'light';
  }
  const media = window.matchMedia('(prefers-color-scheme: dark)');
  return media.matches ? 'dark' : 'light';
}

/** 广播外壳视图。 */
export function notifyShell(): void {
  emit(EVENT_NAMES.shellChanged, buildShellView());
}

/**
 * 追加一条提示条并广播。
 *
 * 自动收起的计时由 07 的提示条 store 负责，这里只投递内容。
 *
 * @param title 提示条标题
 * @param body 补充说明，可为空
 */
function pushToast(title: string, body: string): void {
  toastSeq += 1;
  const toast: ToastItem = {
    id: `st${Date.now().toString(36)}${toastSeq}`,
    kind: 'ok',
    title,
    body,
    sticky: false,
    actionLabel: null,
  };
  state.toasts.push(toast);
  emit(EVENT_NAMES.toastPush, toast);
}

/**
 * 广播一次到点结果：页面、播放器、调度快照与外壳。
 *
 * 调试接口在手动组装角落卡或页面后也调用它，保证载荷形状只有一份。
 */
export function notifyFire(): void {
  emit(EVENT_NAMES.pageChanged, state.page);
  emit(EVENT_NAMES.playerChanged, state.player);
  emit(EVENT_NAMES.schedulerTick, {
    nextFireAt: { ...state.scheduler.nextFireAt },
    corner: state.corner,
  });
  notifyShell();
}

/** 在全部提醒里按 id 查找。 */
function findReminder(id: Id): Reminder | undefined {
  return state.reminders.find((reminder) => reminder.id === id);
}

/**
 * 计算定时提醒的下一次触发时间：今天未来最近的时间点，没有则取明天最早一组。
 *
 * @param reminder 提醒
 * @param now 当前时间戳
 * @returns 下次触发时间戳
 */
function nextFixedAt(reminder: Reminder, now: number): number {
  const times = reminder.times
    .map(minutesOf)
    .filter((value): value is number => value !== null)
    .sort((left, right) => left - right);
  if (!times.length) {
    return now + DAY_MS;
  }

  const today = new Date(now);
  const current = nowMinutes(today);
  const upcoming = times.find((minutes) => minutes > current);
  const target = new Date(now);
  if (upcoming !== undefined) {
    target.setHours(Math.floor(upcoming / 60), upcoming % 60, 0, 0);
    return target.getTime();
  }
  const first = times[0];
  target.setDate(target.getDate() + 1);
  target.setHours(Math.floor(first / 60), first % 60, 0, 0);
  return target.getTime();
}

/** 提醒时段的下一段起点：今天该时刻已过则顺延到明天。 */
function nextWindowStart(reminder: Reminder, from: number): number {
  const start = minutesOf(reminder.from);
  if (start === null) {
    return from;
  }
  const target = new Date(from);
  target.setHours(Math.floor(start / 60), start % 60, 0, 0);
  if (target.getTime() <= from) {
    target.setDate(target.getDate() + 1);
  }
  return target.getTime();
}

/**
 * 计算间隔提醒的下一次触发时间：上次触发 + 间隔，落在生效时段内。
 *
 * 已过去的间隔不补：顺延一个间隔后再对齐到最近的时段起点。
 *
 * @param reminder 间隔型提醒
 * @param now 当前时间戳
 * @returns 下次触发时间戳
 */
function nextIntervalAt(reminder: Reminder, now: number): number {
  const gapMs = Math.max(1, reminder.gap) * 60_000;
  const lastFired = state.scheduler.lastFiredAt[reminder.id];
  let next = lastFired === undefined ? now + gapMs : lastFired + gapMs;
  if (next <= now) {
    next = now + gapMs;
  }
  if (!reminderInWindow(reminder, nowMinutes(new Date(next)))) {
    next = nextWindowStart(reminder, next);
  }
  return next;
}

/**
 * 锁屏型提醒的提前量（毫秒）。
 *
 * 提前量大于零时先用角落预提醒卡倒计时，因此调度表里排的是「预提醒时刻」
 * （规则时间减提前量），而不是规则时间本身。
 *
 * @param reminder 提醒
 * @returns 提前量毫秒数；弹窗型或提前量为零时为 0
 */
function advanceLeadMs(reminder: Reminder): number {
  if (reminder.kind !== 'lock' || !(reminder.advance > 0)) {
    return 0;
  }
  return Math.round(reminder.advance) * 1000;
}

/**
 * 按模式计算下次触发时间。
 *
 * 锁屏型带提前量时返回「规则时间 − 提前量」：预提醒卡在规则时间前弹出，
 * 倒计时归零正好落在规则时间进入锁屏。
 *
 * @param reminder 提醒
 * @param now 当前时间戳
 * @returns 下次触发时间戳
 */
function computeNext(reminder: Reminder, now: number): number {
  const ruleTime = reminder.mode === 'fixed' ? nextFixedAt(reminder, now) : nextIntervalAt(reminder, now);
  return ruleTime - advanceLeadMs(reminder);
}

/** 记录间隔取值，供下一次 tick 识别改动。 */
function trackGap(reminder: Reminder): void {
  if (reminder.mode === 'interval') {
    seenGap.set(reminder.id, reminder.gap);
  } else {
    seenGap.delete(reminder.id);
  }
}

/**
 * 重算全部启用的提醒的下次触发时间。
 *
 * 保存设置、保存提醒、增删提醒与恢复暂停后调用；停用的提醒从表里移除。
 */
export function ensureNextFires(): void {
  const now = Date.now();
  const next: Record<Id, number> = {};
  for (const reminder of state.reminders) {
    if (!reminder.enabled) {
      continue;
    }
    if (reminder.mode === 'interval' && state.scheduler.lastFiredAt[reminder.id] === undefined) {
      state.scheduler.lastFiredAt[reminder.id] = now;
    }
    next[reminder.id] = computeNext(reminder, now);
    trackGap(reminder);
  }
  state.scheduler.nextFireAt = next;
}

/** 挑选一张与上次不同的随机背景图。 */
function randomImage(images: LibraryItem[]): LibraryItem | null {
  if (!images.length) {
    return null;
  }
  let pick = images[Math.floor(Math.random() * images.length)];
  if (images.length > 1 && pick.id === state.scheduler.lastRandomBgId) {
    pick = images[(images.indexOf(pick) + 1) % images.length];
  }
  state.scheduler.lastRandomBgId = pick.id;
  return pick;
}

/**
 * 按提醒规则挑选内容（计划 3.3.4 第 8 条）。
 *
 * 指定了视频或背景就使用指定的；视频未指定回落到默认锁屏视频、再回落到第一条视频；
 * 背景未指定时随机挑选且与上一次不同。`showVideo === false` 或没有可用视频时走背景图模式。
 *
 * 副作用：随机背景会更新 `lastRandomBgId`。
 *
 * @param reminder 提醒
 * @returns 展示形态与选中的内容
 */
export function pickContent(reminder: Reminder): PickedContent {
  const videos = state.library.items.filter((item) => item.type === 'video');
  const images = state.library.items.filter((item) => item.type === 'image');

  let video: LibraryItem | null = null;
  if (reminder.showVideo !== false && reminder.contentVideo !== NO_VIDEO) {
    if (reminder.contentVideo && reminder.contentVideo !== RANDOM_CONTENT) {
      video = videos.find((item) => item.id === reminder.contentVideo) ?? null;
    }
    if (!video && state.configApplied.videoId) {
      video = videos.find((item) => item.id === state.configApplied.videoId) ?? null;
    }
    video = video ?? videos[0] ?? null;
  }

  let bg: LibraryItem | null = null;
  if (reminder.contentBg && reminder.contentBg !== RANDOM_CONTENT && reminder.contentBg !== NO_VIDEO) {
    bg = images.find((item) => item.id === reminder.contentBg) ?? null;
  }
  bg = bg ?? randomImage(images);

  return { mode: video ? 'video' : 'image', video, bg };
}

/** 关掉角落卡，恢复成关闭状态。 */
function closeCorner(): void {
  state.corner = createInitialCorner(state.configApplied.position, state.configApplied.snooze);
}

/** 关掉整屏提醒页，恢复成关闭状态。 */
function closePage(): void {
  state.page = createInitialPage();
}

/**
 * 弹锁屏型的角落预提醒卡，倒计时归零由 `tick()` 接管。
 *
 * @param reminder 锁屏型提醒，`advance` 即倒计时秒数
 */
export function startPrelock(reminder: Reminder): void {
  const countdown = Math.max(0, Math.round(reminder.advance));
  const text = String(reminder.preBody || reminder.body || '').replace(/\{remaining\}/g, fmtSpan(countdown));
  const picked = pickContent(reminder);
  state.corner = {
    open: true,
    reminderId: reminder.id,
    kind: 'lock',
    flag: reminder.name,
    img: picked.video?.cover || picked.bg?.src || '/assets/stock/stretch.jpg',
    alt: reminder.title,
    title: reminder.title,
    text,
    kicker: '锁屏预提醒',
    position: state.configApplied.position,
    countdownSec: countdown,
    snooze: [...state.configApplied.snooze],
    videos: [],
  };
}

/** 视频列表把当前视频放到首位，与原型轮播顺序一致。 */
function orderVideos(videos: LibraryItem[], featured: LibraryItem | null): LibraryItem[] {
  if (!featured) {
    return [...videos];
  }
  return [featured, ...videos.filter((item) => item.id !== featured.id)];
}

/** 按退出方式生成底部提示文案，与原型 `openPlayer()` 一致。 */
function exitHintText(): string {
  const config = state.configApplied;
  const hints: Record<AppConfig['exitMethod'], string> = {
    button: '点击右上角「退出」返回工作现场',
    esc: '按 ESC 退出',
    click: '单击空白处退出',
    doubleClick: '双击空白处退出',
    hotkey: `按 ${config.lockHotkey.join(' + ')} 退出`,
  };
  return hints[config.exitMethod];
}

/**
 * 进入正式健康锁屏。
 *
 * 按提醒内容填好播放器视图；不在预览态，时长取已生效的休息时长。
 *
 * @param reminder 触发本次锁屏的提醒
 */
export function startLockFor(reminder: Reminder): void {
  if (state.corner.open) {
    closeCorner();
  }
  if (state.page.open) {
    closePage();
  }

  const picked = pickContent(reminder);
  const video = picked.mode === 'video' ? picked.video : null;
  const allVideos = state.library.items.filter((item) => item.type === 'video');
  const durationSec = Math.max(1, state.configApplied.duration) * 60;
  const writing = String(reminder.body || '');
  const fallbackBody = picked.mode === 'image'
    ? '把视线从屏幕移开，慢慢呼吸。'
    : (video?.tip || '跟着视频慢慢活动，把呼吸放慢。');
  const body = writing.includes('{remaining}') ? fallbackBody : writing || fallbackBody;
  const volume = state.configApplied.volume;

  state.player = {
    open: true,
    preview: false,
    mode: picked.mode,
    kicker: reminder.name,
    when: picked.mode === 'image' ? '背景图 · 整屏铺满' : `视频 · ${fmtClock(video?.duration ?? 0)}`,
    title: reminder.title,
    body,
    img: picked.mode === 'image' ? (picked.bg?.src ?? '/assets/stock/plant.jpg') : (video?.cover || picked.bg?.src || ''),
    bg: picked.bg?.src ?? '',
    alt: picked.mode === 'image' ? (picked.bg?.alt ?? '') : (video?.alt ?? ''),
    mediaTitle: picked.mode === 'image' ? (picked.bg?.title ?? '') : (video?.title ?? ''),
    durationSec,
    elapsedSec: 0,
    playing: true,
    muted: volume === 0,
    volume,
    whiteNoise: false,
    stageFullscreen: false,
    tasksOpen: false,
    complete: false,
    completeTitle: '',
    completeText: '',
    autoCloseLeft: 0,
    exitHint: exitHintText(),
    exitButtonText: '退出',
    videos: picked.mode === 'video' ? orderVideos(allVideos, video) : [],
    videoIndex: 0,
    videoPlaying: true,
    videoDuration: video?.duration ?? durationSec,
    videoElapsed: 0,
    videoHasFile: Boolean(video?.src),
  };
  playCue('start');
}

/**
 * 弹窗型的角落提醒卡，`popupHold` 秒后自动收起（0 表示不收起）。
 *
 * @param reminder 弹窗型提醒
 */
export function showPopupCard(reminder: Reminder): void {
  const videos = reminder.showVideo === false
    ? []
    : state.library.items.filter((item) => item.type === 'video');
  const images = state.library.items.filter((item) => item.type === 'image');
  const cover = images.find((item) => item.id === reminder.contentBg) ?? images[0];
  state.corner = {
    open: true,
    reminderId: reminder.id,
    kind: 'popup',
    flag: reminder.name,
    img: cover?.src || '/assets/stock/stretch.jpg',
    alt: cover?.alt || reminder.title,
    title: reminder.title,
    text: reminder.body,
    kicker: scheduleText(reminder),
    position: state.configApplied.position,
    countdownSec: Math.max(0, Math.round(reminder.popupHold)),
    snooze: [...state.configApplied.snooze],
    videos,
  };
}

/**
 * 稍后提醒：把该提醒的下次触发设为当前时间加指定分钟，并收起卡片。
 *
 * @param id 提醒 id
 * @param minutes 稍后分钟数
 * @returns 找到并设置了提醒时为 `true`
 */
export function snooze(id: Id, minutes: number): boolean {
  const reminder = findReminder(id);
  if (!reminder) {
    return false;
  }
  state.scheduler.nextFireAt[id] = Date.now() + Math.max(1, Math.round(minutes)) * 60_000;
  if (state.corner.open && state.corner.reminderId === id) {
    closeCorner();
  }
  if (state.page.open) {
    closePage();
  }
  notifyFire();
  return true;
}

/**
 * 取消本次锁屏（预提醒卡或预提醒页上的「取消锁屏」）。
 *
 * 取消后按原规则从当下重排：间隔型从当前时间重新计时，定时型仍取下一个时间点。
 *
 * @param id 提醒 id
 */
export function cancelLock(id: Id): void {
  const reminder = findReminder(id);
  if (state.corner.open && state.corner.reminderId === id) {
    closeCorner();
  }
  if (state.page.open) {
    closePage();
  }
  if (reminder) {
    const lead = advanceLeadMs(reminder);
    const ruleTime = Date.now() + lead;
    state.scheduler.lastFiredAt[id] = ruleTime;
    state.scheduler.nextFireAt[id] = computeNext(reminder, lead > 0 ? ruleTime + 1000 : ruleTime);
  }
  notifyFire();
}

/** 递减角落卡倒计时；归零时预提醒进锁屏、弹窗卡自动收起。 */
function stepCorner(): boolean {
  const corner = state.corner;
  if (!corner.open || corner.countdownSec <= 0) {
    return false;
  }
  corner.countdownSec -= 1;
  if (corner.countdownSec > 0) {
    return true;
  }

  const reminderId = corner.reminderId;
  const kind = corner.kind;
  closeCorner();
  if (kind === 'lock') {
    const reminder = findReminder(reminderId);
    if (reminder) {
      pushToast('预提醒结束', '倒计时归零，已进入健康锁屏。');
      startLockFor(reminder);
    }
  } else {
    pushToast('弹窗提醒已收起', '按弹出时长自动收起，提醒会按原计划继续。');
  }
  return true;
}

/**
 * 识别间隔改动并立即重排。
 *
 * 间隔被改短时下一次触发立刻到期（改动即时可见）；改长时从当下重新计时。
 *
 * @returns 是否改动了 `nextFireAt`
 */
function syncGapChange(reminder: Reminder, now: number): boolean {
  if (reminder.mode !== 'interval') {
    seenGap.delete(reminder.id);
    return false;
  }
  const previous = seenGap.get(reminder.id);
  seenGap.set(reminder.id, reminder.gap);
  if (previous === undefined || previous === reminder.gap) {
    return false;
  }
  if (state.scheduler.nextFireAt[reminder.id] === undefined) {
    return false;
  }
  if (reminder.gap < previous) {
    state.scheduler.nextFireAt[reminder.id] = now;
  } else {
    state.scheduler.lastFiredAt[reminder.id] = now;
    state.scheduler.nextFireAt[reminder.id] = computeNext(reminder, now);
  }
  return true;
}

/** 触发一条提醒：锁屏型按提前时间先弹预提醒或直接锁屏，弹窗型弹角落卡。 */
function fire(reminder: Reminder, now: number): void {
  const lead = advanceLeadMs(reminder);
  const ruleTime = now + lead;
  state.scheduler.lastFiredAt[reminder.id] = ruleTime;
  // 预提醒已到点：下一次从规则时间之后重算，避免同一轮里再次命中同一个预提醒时刻。
  state.scheduler.nextFireAt[reminder.id] = computeNext(reminder, lead > 0 ? ruleTime + 1000 : now);
  if (reminder.kind === 'popup') {
    showPopupCard(reminder);
    return;
  }
  if (reminder.advance > 0) {
    startPrelock(reminder);
    return;
  }
  startLockFor(reminder);
}

/**
 * 调度主循环，每秒调用一次。
 *
 * 顺序：时段检查 → 角落卡倒计时 → 逐条判定是否到点。暂停中与退出态只更新状态不触发；
 * 错过超过 60 秒的跳过不补；同一时间只显示一张角落卡。
 */
export function tick(): void {
  const now = Date.now();
  checkPauseWindow();

  let changed = stepCorner();
  const blocked = state.scheduler.pauseReason !== null || state.shell.appQuit || state.player.open;
  if (blocked) {
    if (changed) {
      notifyFire();
    }
    return;
  }

  for (const reminder of state.reminders) {
    if (!reminder.enabled) {
      delete state.scheduler.nextFireAt[reminder.id];
      continue;
    }
    changed = syncGapChange(reminder, now) || changed;

    let next = state.scheduler.nextFireAt[reminder.id];
    if (next === undefined) {
      next = computeNext(reminder, now);
      state.scheduler.nextFireAt[reminder.id] = next;
      changed = true;
    }
    if (state.corner.open || now < next) {
      continue;
    }
    if (now - next > MISS_SKIP_MS) {
      state.scheduler.lastFiredAt[reminder.id] = now;
      state.scheduler.nextFireAt[reminder.id] = computeNext(reminder, now);
      changed = true;
      continue;
    }

    fire(reminder, now);
    changed = true;
  }

  if (changed) {
    notifyFire();
  }
}
