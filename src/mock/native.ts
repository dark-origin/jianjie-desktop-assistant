/**
 * @file 浏览器环境的原生命令替身。
 *
 * 只在非 Tauri 环境加载：真实多窗口下这些命令由 Rust 实现，浏览器联调台里
 * 换成一份内存状态，让既有用例与截图配方仍能跑通。这里不做调度规则推导，
 * 只维护暂停标记、当前会话、共享数据快照、提示条队列与窗口最大化标记。
 */
import { callCommand } from '../api/commands';
import { EVENT_NAMES } from '../api/events';
import type {
  AppConfig,
  LibraryItem,
  LockSessionView,
  NoiseItem,
  NoiseView,
  PauseSource,
  PreviewRequest,
  Reminder,
  SchedulerView,
  SessionView,
  SharedData,
  Snapshot,
  ToastConfig,
} from '../api/types';
import { emit } from './emitter';
import { playCue } from './media';
import {
  buildLockView,
  buildPopupCard,
  buildPrelockCard,
  fmtClock,
  pickContent,
  type PickResult,
} from './ops/preview-views';
import { createBuiltinNoiseItems } from './seed';
import { state } from './state';
import { dismissLocalToast, localToastList, pushLocalToast } from './sync';

/** 正式锁屏完成层自动关闭的秒数。 */
const COMPLETE_AUTO_CLOSE_SEC = 15;

/** 卡片倒计时推进间隔（毫秒）：比 1 秒心跳更密，保证到点不差一秒。 */
const CARD_TICK_MS = 250;

/** 导入音频允许的扩展名。 */
const NOISE_EXTS = ['mp3', 'wav', 'ogg', 'm4a', 'flac'];

/** 单个音频文件大小上限：20MB。 */
const NOISE_MAX_BYTES = 20 * 1024 * 1024;

/** 文件选择框关闭后的等待时间（毫秒）：窗口重新聚焦且没有 change 事件即视为取消。 */
const NOISE_PICK_GRACE_MS = 600;

/** 会话计时器：倒计时截止、休息开始时刻、暂停起点与累计暂停时长。 */
interface SessionTiming {
  /** 卡片倒计时截止时间戳；`null` 表示不计时。 */
  deadline: number | null;
  /** 休息计时开始时刻；未进入锁屏时为 `null`。 */
  startedAt: number | null;
  /** 暂停起点；未暂停时为 `null`。 */
  pausedAt: number | null;
  /** 累计暂停时长（毫秒）。 */
  pausedTotal: number;
}

/** 共享数据版本号，未初始化时为 0。 */
let revision = 0;

/** 共享数据本体，首次 `data_init` 前为 `null`。 */
let data: SharedData | null = null;

/** 提醒是否暂停中。 */
let paused = false;

/** 暂停来源；浏览器替身只产生手动暂停。 */
let pauseReason: PauseSource | null = null;

/** 当前会话视图。 */
let session: SessionView = emptySession();

/** 当前会话的计时状态。 */
let timing: SessionTiming = emptyTiming();

/** 卡片倒计时计时器。 */
let cardTimer: ReturnType<typeof setInterval> | undefined;

/** 看板窗口是否最大化。 */
let maximized = false;

/** 上一次随机挑选的背景图 id，避免连续重复。 */
let lastRandomBgId: string | null = null;

/** 导入音频的对象 URL，按条目 id 保存：删除单条与复位时逐个释放，避免内存泄漏。 */
const noiseUrls = new Map<string, string>();

/**
 * 生成一份空会话。
 *
 * @returns 没有会话时的视图。
 */
function emptySession(): SessionView {
  return {
    kind: 'none',
    form: 'fullscreen',
    preview: false,
    card: null,
    lock: null,
    paused: false,
    noises: [],
    noiseDefaultId: 'builtin-white',
  };
}

/**
 * 生成一份空计时状态。
 *
 * @returns 计时全部归零的状态。
 */
function emptyTiming(): SessionTiming {
  return { deadline: null, startedAt: null, pausedAt: null, pausedTotal: 0 };
}

/**
 * 把联调台的实时状态整理成共享数据的六个域。
 *
 * 用例会直接改 `__jjMock.state.reminders`（例如把弹出时长改成 3 秒），所以这里
 * 读的是同一份状态而不是启动时的快照，替身与 Mock 才不会各存一份。
 *
 * @returns 六个共享域。
 */
function liveShared(): SharedData {
  return {
    configSaved: state.configSaved,
    configApplied: state.configApplied,
    remindersSaved: state.reminders,
    library: state.library,
    templates: state.templates,
    board: { lanes: state.board.lanes, lines: state.board.lines, laneWidth: state.board.laneWidth },
    today: { items: state.today.items },
  };
}

/**
 * 取当前可见的共享数据：已提交过就用提交的数据，否则读联调台的实时状态。
 *
 * @returns 六个共享域。
 */
function effectiveData(): SharedData {
  return data ?? liveShared();
}

/**
 * 取已生效的设置。
 *
 * @returns 当前生效的设置对象。
 */
function currentConfig(): AppConfig {
  return effectiveData().configApplied;
}

/**
 * 组装共享数据快照。
 *
 * @returns 版本号、初始化标记与数据本体。
 */
function snapshot(): Snapshot {
  return { revision, initialized: data !== null, data };
}

/**
 * 组装调度视图。
 *
 * @returns 暂停状态与状态文字。
 */
function schedulerView(): SchedulerView {
  const text = paused ? '已暂停' : '运行中';
  return {
    paused,
    pauseSource: pauseReason,
    pauseStatusText: text,
    menuPauseText: text,
    nextFireAt: {},
  };
}

/**
 * 组装会话视图，把暂停标记合并进去。
 *
 * @returns 当前会话视图。
 */
function view(): SessionView {
  return {
    ...session,
    paused,
    noises: state.noise.items,
    noiseDefaultId: state.noise.defaultId,
  };
}

/**
 * 广播会话变化并返回视图。
 *
 * @returns 广播后的会话视图。
 */
function publishSession(): SessionView {
  const next = view();
  emit(EVENT_NAMES.sessionChanged, next);
  return next;
}

/**
 * 广播调度变化并返回视图。
 *
 * @returns 广播后的调度视图。
 */
function publishScheduler(): SchedulerView {
  const next = schedulerView();
  emit(EVENT_NAMES.schedulerChanged, next);
  return next;
}

/**
 * 停掉卡片倒计时：会话变化或清空时调用，避免旧计时器推进新会话。
 */
function stopCardTicker(): void {
  if (cardTimer !== undefined) {
    clearInterval(cardTimer);
    cardTimer = undefined;
  }
}

/**
 * 清空当前会话与计时，并停掉卡片倒计时。
 */
function clearSession(): void {
  session = emptySession();
  timing = emptyTiming();
  stopCardTicker();
}

/**
 * 卡片倒计时归零：弹窗卡收起，预提醒进入正式锁屏。
 */
function expireCard(): void {
  const reminder = findReminder(session.card?.reminderId);
  if (session.kind === 'prelock' && reminder) {
    enterLock(reminder, null, false);
    pushLocalToast({ title: '预提醒结束', body: '倒计时归零，已进入健康锁屏。' });
    return;
  }
  clearSession();
  publishSession();
}

/**
 * 推进一步卡片倒计时：刷新剩余秒数，到点后交给 {@link expireCard}。
 *
 * 卡片数据每秒换成新对象再广播：视图里的卡片是同一个引用时，原地改字段不会
 * 触发 Vue 的依赖通知，界面会看不出倒计时在走。
 */
function stepCard(): void {
  if ((session.kind !== 'prelock' && session.kind !== 'popup') || timing.deadline === null || !session.card) {
    stopCardTicker();
    return;
  }
  const left = Math.max(0, Math.ceil((timing.deadline - Date.now()) / 1000));
  if (left <= 0) {
    expireCard();
    return;
  }
  if (session.card.countdownSec !== left) {
    session.card = { ...session.card, countdownSec: left };
    emit(EVENT_NAMES.sessionChanged, view());
  }
}

/**
 * 启动卡片倒计时；没有截止时间时只是停掉旧计时器。
 */
function startCardTicker(): void {
  stopCardTicker();
  if (timing.deadline === null) {
    return;
  }
  cardTimer = setInterval(stepCard, CARD_TICK_MS);
}

/**
 * 在已保存的提醒里按 id 找一条。
 *
 * @param id 提醒 id。
 * @returns 找到的提醒；不存在时为 `null`。
 */
function findReminder(id: string | undefined): Reminder | null {
  if (!id) {
    return null;
  }
  return effectiveData().remindersSaved.find((item) => item.id === id) ?? null;
}

/**
 * 按预览请求挑出内容来源提醒。
 *
 * 顺序：直接给的提醒 → 按 id 取 → 该类型第一条。
 *
 * @param request 预览请求。
 * @returns 挑中的提醒；该类型一条都没有时为 `null`。
 */
function resolveReminder(request: PreviewRequest): Reminder | null {
  if (request.reminder) {
    return request.reminder;
  }
  const saved = effectiveData().remindersSaved;
  const byId = saved.find((item) => item.id === request.reminderId);
  if (byId) {
    return byId;
  }
  const kind = request.kind === 'prelock' ? 'lock' : request.kind;
  return saved.find((item) => item.kind === kind) ?? null;
}

/**
 * 挑选一张卡片内容，并记录随机背景，避免连续重复。
 *
 * @param reminder 来源提醒。
 * @param config 已生效设置。
 * @param library 内容库。
 * @returns 展示形态与选中内容。
 */
function pickFor(reminder: Reminder, config: AppConfig, library: SharedData['library']): PickResult {
  const picked = pickContent(reminder, config, library, lastRandomBgId);
  lastRandomBgId = picked.lastRandomBg;
  return picked;
}

/**
 * 进入锁屏会话并重置计时。
 *
 * @param reminder 来源提醒，可为 `null` 表示用兜底内容。
 * @param item 内容库条目，试播时给出。
 * @param preview 是否预览。
 * @returns 新会话视图。
 */
function enterLock(reminder: Reminder | null, item: LibraryItem | null, preview: boolean): SessionView {
  stopCardTicker();
  const library = effectiveData().library;
  session = {
    kind: 'lock',
    form: 'fullscreen',
    preview,
    card: null,
    lock: buildLockView(reminder, item, preview, currentConfig(), library),
    paused: false,
    noises: state.noise.items,
    noiseDefaultId: state.noise.defaultId,
  };
  timing = { deadline: null, startedAt: Date.now(), pausedAt: null, pausedTotal: 0 };
  const next = publishSession();
  playCue('start');
  return next;
}

/**
 * 从当前卡片进入正式锁屏，并沿用卡片来源提醒。
 *
 * @returns 锁屏会话视图。
 */
function lockNow(): SessionView {
  if (session.kind === 'lock') {
    return publishSession();
  }
  const fromCard = findReminder(session.card?.reminderId);
  const reminder = fromCard ?? effectiveData().remindersSaved.find((item) => item.kind === 'lock') ?? null;
  return enterLock(reminder, null, false);
}

/**
 * 进入完成层。
 *
 * @param lock 锁屏数据，原地改写完成字段。
 */
function markComplete(lock: LockSessionView): void {
  const firstTime = !lock.complete;
  lock.complete = true;
  lock.completeTitle = lock.preview ? '预览结束' : '休息完成';
  lock.completeText = lock.preview
    ? '这是一次预览，未计入休息时长。'
    : `已休息 ${fmtClock(lock.elapsedSec)}，工作现场已恢复。`;
  lock.autoCloseLeft = lock.preview ? 0 : COMPLETE_AUTO_CLOSE_SEC;
  if (firstTime) {
    playCue('end');
  }
}

/**
 * 提示条入队并广播，同时排好到期移除。
 *
 * @param cfg 提示条参数。
 * @returns 无返回值，与命令契约一致。
 */
function pushToast(cfg: ToastConfig): null {
  pushLocalToast(cfg);
  return null;
}

/**
 * 按 id 移除提示条并广播。
 *
 * @param id 提示条 id。
 * @returns 无返回值。
 */
function removeToast(id: string): null {
  dismissLocalToast(id);
  return null;
}

/**
 * 处理共享数据命令。
 *
 * @param name 命令名。
 * @param args 命令入参。
 * @returns 命令结果；不是数据命令时为 `undefined`。
 */
function dataCommand(name: string, args: Record<string, unknown>): Snapshot | undefined {
  switch (name) {
    case 'data_pull':
      return snapshot();
    case 'data_init':
      if (data === null) {
        data = args.data as SharedData;
        revision = 1;
        emit(EVENT_NAMES.dataChanged, { ...snapshot(), source: '' });
      }
      return snapshot();
    case 'data_commit': {
      if (args.baseRevision !== revision) {
        return {
          ok: false,
          code: 'stale',
          message: '数据已被其它窗口修改，请重试',
          stale: snapshot(),
        } as unknown as Snapshot;
      }
      data = args.data as SharedData;
      revision += 1;
      const next = snapshot();
      emit(EVENT_NAMES.dataChanged, { ...next, source: '' });
      return next;
    }
    default:
      return undefined;
  }
}

/**
 * 处理调度命令。
 *
 * @param name 命令名。
 * @returns 调度视图；不是调度命令时为 `undefined`。
 */
function schedulerCommand(name: string): SchedulerView | undefined {
  switch (name) {
    case 'scheduler_get':
      return schedulerView();
    case 'scheduler_pause':
      paused = true;
      pauseReason = 'manual';
      return publishScheduler();
    case 'scheduler_resume':
      paused = false;
      pauseReason = null;
      return publishScheduler();
    default:
      return undefined;
  }
}

/**
 * 处理会话命令。
 *
 * @param name 命令名。
 * @param args 命令入参。
 * @returns 命令结果；不是会话命令时为 `undefined`。
 */
function sessionCommand(name: string, args: Record<string, unknown>): unknown {
  switch (name) {
    case 'session_get':
      return view();
    case 'session_open_preview':
      return openPreview(args.request as PreviewRequest);
    case 'session_dismiss':
      pushLocalToast({ title: '提示已关闭', body: '锁屏计划仍按原规则执行。' });
      clearSession();
      return publishSession();
    case 'session_snooze': {
      const minutes = typeof args.minutes === 'number' ? Math.max(1, args.minutes) : 5;
      pushLocalToast({ title: `已稍后 ${minutes} 分钟`, body: '到时会再次打开预提醒页面。' });
      clearSession();
      return publishSession();
    }
    case 'session_cancel_lock':
      pushLocalToast({ title: '本次锁屏已取消', body: '提醒会按原规则重新计时。' });
      clearSession();
      return publishSession();
    case 'session_lock_now':
      return lockNow();
    case 'session_lock_toggle':
      return toggleLock();
    case 'session_lock_seek':
      return seekLock(typeof args.seconds === 'number' ? args.seconds : 0);
    case 'session_lock_complete': {
      if (session.lock) {
        markComplete(session.lock);
      }
      return publishSession();
    }
    case 'session_lock_exit':
      clearSession();
      return publishSession();
    case 'session_stage_fullscreen':
      return stageFullscreen(Boolean(args.on));
    case 'session_card_fit':
      return true;
    default:
      return undefined;
  }
}

/**
 * 打开一个预览会话。
 *
 * @param request 预览请求。
 * @returns 会话视图，或找不到提醒时的失败对象。
 */
function openPreview(request: PreviewRequest): SessionView | { ok: false; code: string; message: string } {
  const library = effectiveData().library;
  const config = currentConfig();

  const item = request.itemId
    ? library.items.find((entry) => entry.id === request.itemId) ?? null
    : null;
  if (item) {
    if (session.kind === 'lock') {
      return { ok: false, code: 'session-busy', message: '健康锁屏已在进行' };
    }
    return enterLock(null, item, true);
  }

  const reminder = resolveReminder(request);
  if (!reminder) {
    return { ok: false, code: 'session-empty', message: '还没有这类提醒。' };
  }

  if (request.kind === 'lock') {
    if (session.kind === 'lock') {
      return { ok: false, code: 'session-busy', message: '健康锁屏已在进行' };
    }
    return enterLock(reminder, null, true);
  }

  const picked = pickFor(reminder, config, library);
  const videos = reminder.showVideo === false
    ? []
    : library.items.filter((entry) => entry.type === 'video');
  const card = request.kind === 'prelock'
    ? buildPrelockCard(reminder, picked, config, Math.max(0, Math.round(reminder.advance)))
    : buildPopupCard(reminder, picked, config, videos);
  session = {
    kind: request.kind,
    form: request.form ?? 'fullscreen',
    preview: true,
    card,
    lock: null,
    paused: false,
    noises: state.noise.items,
    noiseDefaultId: state.noise.defaultId,
  };
  timing = {
    ...emptyTiming(),
    deadline: card.countdownSec > 0 ? Date.now() + card.countdownSec * 1000 : null,
  };
  startCardTicker();
  return publishSession();
}

/**
 * 暂停或继续休息计时。
 *
 * @returns 会话视图。
 */
function toggleLock(): SessionView {
  if (!session.lock) {
    return publishSession();
  }
  const lock = session.lock;
  const now = Date.now();
  lock.playing = !lock.playing;
  if (lock.playing) {
    if (timing.pausedAt !== null) {
      timing.pausedTotal += now - timing.pausedAt;
      timing.pausedAt = null;
    }
  } else {
    timing.pausedAt = now;
  }
  return publishSession();
}

/**
 * 把休息计时拖到指定秒数。
 *
 * @param seconds 目标秒数，超过总时长按总时长处理。
 * @returns 会话视图。
 */
function seekLock(seconds: number): SessionView {
  if (!session.lock) {
    return publishSession();
  }
  const lock = session.lock;
  const target = Math.min(Math.max(0, seconds), lock.durationSec);
  lock.elapsedSec = target;
  if (timing.pausedAt !== null) {
    timing.pausedTotal += Date.now() - timing.pausedAt;
    timing.pausedAt = Date.now();
  }
  timing.startedAt = Date.now() - timing.pausedTotal - target * 1000;
  // 拖到最右等于这次休息做完，直接进完成层（预览与正式相同）。
  if (target >= lock.durationSec) {
    markComplete(lock);
  }
  return publishSession();
}

/**
 * 切换舞台全屏；背景图模式没有视频画面，拒绝切换。
 *
 * @param on 目标开关状态。
 * @returns 会话视图，或不是视频画面时的失败对象。
 */
function stageFullscreen(on: boolean): SessionView | { ok: false; code: string; message: string } {
  if (!session.lock) {
    return publishSession();
  }
  if (on && session.lock.mode === 'image') {
    return { ok: false, code: 'not-video', message: '当前不是视频画面' };
  }
  session.lock.stageFullscreen = on;
  return publishSession();
}

/**
 * 处理窗口命令。
 *
 * @param name 命令名。
 * @param args 命令入参。
 * @returns 命令结果；不是窗口命令时为 `undefined`。
 */
async function windowCommand(name: string, args: Record<string, unknown>): Promise<unknown> {
  switch (name) {
    case 'window_open':
      await callCommand('open-window', { win: String(args.target ?? '') });
      return null;
    case 'window_close':
      await callCommand('minimize');
      return null;
    case 'window_toggle_maximize':
      maximized = !maximized;
      emit(EVENT_NAMES.windowMaximized, maximized);
      return null;
    case 'window_get_state':
      return { visible: true, focused: true, maximized, position: [0, 0], size: [0, 0] };
    default:
      return undefined;
  }
}

/**
 * 处理提示条命令。
 *
 * @param name 命令名。
 * @param args 命令入参。
 * @returns 命令结果；不是提示条命令时为 `undefined`。
 */
function toastCommand(name: string, args: Record<string, unknown>): unknown {
  switch (name) {
    case 'toast_push':
      return pushToast(args.cfg as ToastConfig);
    case 'toast_dismiss':
      return removeToast(String(args.id ?? ''));
    case 'toast_list':
      return localToastList();
    case 'toast_fit':
      return true;
    default:
      return undefined;
  }
}

/**
 * 处理托盘与调试命令。
 *
 * @param name 命令名。
 * @param args 命令入参。
 * @returns 命令结果；不是这类命令时为 `undefined`。
 */
async function trayCommand(name: string, args: Record<string, unknown>): Promise<unknown> {
  switch (name) {
    case 'tray_get_state':
      return {
        dotState: paused ? 'paused' : 'normal',
        pauseText: paused ? '已暂停' : '运行中',
        trayStyle: currentConfig().trayStyle ?? 'color',
      };
    case 'app_quit':
      return true;
    case 'debug_tray_item':
      return debugTrayItem(String(args.item ?? ''));
    case 'debug_hotkey':
      return debugHotkey(String(args.key ?? ''));
    case 'debug_resume':
      return true;
    default:
      return undefined;
  }
}

/**
 * 执行托盘菜单项；锁屏与暂停两项真的生效，其余只回成功。
 *
 * @param item 菜单项 id。
 * @returns 命令结果。
 */
function debugTrayItem(item: string): unknown {
  if (item === 'lock') {
    return lockNow();
  }
  if (item === 'pause') {
    paused = !paused;
    pauseReason = paused ? 'manual' : null;
    return publishScheduler();
  }
  return true;
}

/**
 * 执行一组快捷键；锁屏、暂停、看板与今日四项真的生效。
 *
 * @param key 快捷键标识：`lock`、`pause`、`board`、`task`。
 * @returns 命令结果。
 */
async function debugHotkey(key: string): Promise<unknown> {
  if (key === 'lock') {
    return lockNow();
  }
  if (key === 'pause') {
    paused = !paused;
    pauseReason = paused ? 'manual' : null;
    return publishScheduler();
  }
  if (key === 'board' || key === 'task') {
    await callCommand('open-window', { win: key === 'board' ? 'board' : 'today' });
    return null;
  }
  return true;
}

/**
 * 组装白噪音视图。
 *
 * @returns 当前列表副本与默认项 id
 */
function noiseView(): NoiseView {
  return { items: [...state.noise.items], defaultId: state.noise.defaultId };
}

/**
 * 广播白噪音变化并返回视图。
 *
 * @returns 广播后的白噪音视图
 */
function emitNoise(): NoiseView {
  const next = noiseView();
  emit(EVENT_NAMES.noiseChanged, next);
  return next;
}

/**
 * 弹出系统文件选择框，让用户挑一个音频文件。
 *
 * 浏览器无法直接得知用户是否取消：窗口重新聚焦后等一小段时间仍没有 change 事件，
 * 就按取消处理并返回 `null`。
 *
 * @returns 选中的文件；取消时为 `null`
 */
function pickNoiseFile(): Promise<File | null> {
  return new Promise((resolve) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = 'audio/*';
    input.style.display = 'none';
    document.body.appendChild(input);

    let settled = false;
    const finish = (file: File | null): void => {
      if (settled) {
        return;
      }
      settled = true;
      window.removeEventListener('focus', onFocus);
      input.removeEventListener('change', onChange);
      input.remove();
      resolve(file);
    };
    const onChange = (): void => {
      finish(input.files?.[0] ?? null);
    };
    const onFocus = (): void => {
      window.setTimeout(() => finish(input.files?.[0] ?? null), NOISE_PICK_GRACE_MS);
    };

    input.addEventListener('change', onChange);
    window.addEventListener('focus', onFocus);
    input.click();
  });
}

/**
 * 校验导入文件：扩展名在白名单内且不超过 20MB。
 *
 * @param file 用户选中的文件
 * @returns 失败时的错误码与提示文案；通过时为 `null`
 */
function noiseFileProblem(file: File): { code: string; message: string } | null {
  const ext = file.name.split('.').pop()?.toLowerCase() ?? '';
  if (!NOISE_EXTS.includes(ext)) {
    return { code: 'extension', message: '只支持 MP3、WAV、OGG、M4A、FLAC 音频文件。' };
  }
  if (file.size > NOISE_MAX_BYTES) {
    return { code: 'too-large', message: '音频文件不能超过 20MB。' };
  }
  return null;
}

/**
 * 生成下一个 `noise-<n>` id：取现有导入条目（内置 `builtin-*` 不参与）的最大编号加一。
 *
 * 不复用中间被删掉的编号，与 Rust 侧规则一致。
 *
 * @returns 新的导入条目 id
 */
function nextNoiseId(): string {
  let max = 0;
  for (const item of state.noise.items) {
    const matched = /^noise-(\d+)$/.exec(item.id);
    if (matched) {
      max = Math.max(max, Number(matched[1]));
    }
  }
  return `noise-${max + 1}`;
}

/**
 * 与现有条目重名时依次追加 ` (2)`、` (3)`，与 Rust 侧规则一致。
 *
 * @param base 文件主名（去扩展名）
 * @returns 库内唯一的显示名
 */
function uniqueNoiseName(base: string): string {
  let name = base;
  let seq = 2;
  while (state.noise.items.some((entry) => entry.name === name)) {
    name = `${base} (${seq})`;
    seq += 1;
  }
  return name;
}

/**
 * 处理白噪音命令。
 *
 * 导入项的文件路径换成 blob URL 供播放器直接读取；每次成功变更都广播
 * `noise://changed`，让设置中心与锁屏同时刷新。
 *
 * @param name 命令名
 * @param args 命令入参
 * @returns 白噪音视图、失败对象；不是噪声命令时为 `undefined`
 */
async function noiseCommand(name: string, args: Record<string, unknown>): Promise<unknown> {
  switch (name) {
    case 'noise_get':
      return noiseView();
    case 'noise_import': {
      const file = await pickNoiseFile();
      if (!file) {
        return noiseView();
      }
      const problem = noiseFileProblem(file);
      if (problem) {
        return { ok: false, ...problem };
      }
      const base = file.name.replace(/\.[^.]+$/, '') || '导入的音频';
      const id = nextNoiseId();
      const src = URL.createObjectURL(file);
      noiseUrls.set(id, src);
      const item: NoiseItem = {
        id,
        name: uniqueNoiseName(base),
        src,
        builtin: null,
        size: file.size,
      };
      state.noise.items.push(item);
      return emitNoise();
    }
    case 'noise_delete': {
      const id = String(args.id ?? '');
      const item = state.noise.items.find((entry) => entry.id === id);
      if (!item) {
        return { ok: false, code: 'not-found', message: '声源不存在或已被删除。' };
      }
      if (item.builtin) {
        return { ok: false, code: 'builtin', message: '内置声源不能删除。' };
      }
      URL.revokeObjectURL(noiseUrls.get(id) ?? item.src);
      noiseUrls.delete(id);
      state.noise.items = state.noise.items.filter((entry) => entry.id !== id);
      if (state.noise.defaultId === id) {
        // 与 Rust 一致：默认项被删后回落到剩余第一条，空库为空串。
        state.noise.defaultId = state.noise.items[0]?.id ?? '';
      }
      return emitNoise();
    }
    case 'noise_default': {
      const id = String(args.id ?? '');
      if (!state.noise.items.some((entry) => entry.id === id)) {
        return { ok: false, code: 'not-found', message: '声源不存在或已被删除。' };
      }
      state.noise.defaultId = id;
      return emitNoise();
    }
    default:
      return undefined;
  }
}

/**
 * 原生命令替身入口：按命令名分派。
 *
 * @param name 原生命令名，取值见 `NATIVE_COMMANDS`。
 * @param args 命令入参，字段用小驼峰。
 * @returns 命令结果；未知命令返回失败对象。
 */
export async function nativeStub(name: string, args?: Record<string, unknown>): Promise<unknown> {
  const input = args ?? {};
  const dataResult = dataCommand(name, input);
  if (dataResult !== undefined) {
    return dataResult;
  }
  const schedulerResult = schedulerCommand(name);
  if (schedulerResult !== undefined) {
    return schedulerResult;
  }
  const sessionResult = sessionCommand(name, input);
  if (sessionResult !== undefined) {
    return sessionResult;
  }
  const noiseResult = await noiseCommand(name, input);
  if (noiseResult !== undefined) {
    return noiseResult;
  }
  const windowResult = await windowCommand(name, input);
  if (windowResult !== undefined) {
    return windowResult;
  }
  const toastResult = toastCommand(name, input);
  if (toastResult !== undefined) {
    return toastResult;
  }
  const trayResult = await trayCommand(name, input);
  if (trayResult !== undefined) {
    return trayResult;
  }
  return { ok: false, code: 'unknown', message: `未知原生命令：${name}` };
}

/**
 * 每秒推进一步会话计时：卡片倒计时与休息计时。
 *
 * `src/mock/index.ts` 每秒调用一次；视图有变化时广播 `session://changed`。
 */
export function nativeTick(): void {
  const now = Date.now();
  let changed = false;

  if (session.kind === 'prelock' || session.kind === 'popup') {
    // 卡片倒计时由 CARD_TICK_MS 的计时器推进；这里只兜住计时器未启动的极端情况。
    if (timing.deadline !== null && now >= timing.deadline) {
      expireCard();
      return;
    }
  }

  if (session.kind === 'lock' && session.lock) {
    const lock = session.lock;
    if (!lock.complete && lock.playing && timing.startedAt !== null) {
      const pausedExtra = timing.pausedAt !== null ? now - timing.pausedAt : 0;
      const elapsed = Math.min(
        lock.durationSec,
        (now - timing.startedAt - timing.pausedTotal - pausedExtra) / 1000,
      );
      if (elapsed !== lock.elapsedSec) {
        lock.elapsedSec = elapsed;
        changed = true;
      }
      if (elapsed >= lock.durationSec) {
        markComplete(lock);
        changed = true;
      }
    } else if (lock.complete && !lock.preview && lock.autoCloseLeft > 0) {
      lock.autoCloseLeft -= 1;
      changed = true;
      if (lock.autoCloseLeft <= 0) {
        clearSession();
        pushLocalToast({ title: '休息结束', body: '已恢复到进入锁屏前的工作现场。' });
        emit(EVENT_NAMES.sessionChanged, view());
        return;
      }
    }
  }

  if (changed) {
    emit(EVENT_NAMES.sessionChanged, view());
  }
}

/**
 * 读取替身当前的会话视图，供调试接口把旧字段映射回来。
 *
 * @returns 当前会话视图。
 */
export function debugSessionView(): SessionView {
  return view();
}

/** 清空全部替身状态，供联调台复位使用。 */
export function resetNative(): void {
  for (const url of noiseUrls.values()) {
    URL.revokeObjectURL(url);
  }
  noiseUrls.clear();
  state.noise = { items: createBuiltinNoiseItems(), defaultId: 'builtin-white' };
  revision = 0;
  data = null;
  paused = false;
  pauseReason = null;
  clearSession();
  maximized = false;
  lastRandomBgId = null;
}
