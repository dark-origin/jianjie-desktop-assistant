/**
 * @file 07 提醒页、角落卡与视频弹窗的视图拼装。
 *
 * 全部是「把状态拼成界面要的字段」的纯拼装：格式化时长、按提醒生成卡片、
 * 生成视频弹窗视图、把页面与角落卡恢复成关闭态。命令处理函数只调这些函数，
 * 判断留在 `handlers/pages.ts`，两边都不重复算同一份文案。
 */
import { POSITION_LABELS } from '../../api/contract';
import type {
  Id,
  LibraryItem,
  PageCardView,
  Reminder,
  VideoModalView,
} from '../../api/types';
import { pickContent } from '../scheduler';
import { createInitialCorner, createInitialPage, createInitialVideoModal } from '../seed';
import { state } from '../state';
import { scheduleText } from './shared-views';

/** 没有可用背景图时的兜底封面。 */
const FALLBACK_BG = '/assets/stock/plant.jpg';

/** 把秒数格式化成 `mm:ss`，与原型 `fmt()` 一致。 */
export function fmtClock(totalSeconds: number): string {
  const seconds = Math.max(0, Math.round(totalSeconds));
  const minutes = Math.floor(seconds / 60);
  return `${String(minutes).padStart(2, '0')}:${String(seconds % 60).padStart(2, '0')}`;
}

/** 把秒数格式化成「3 分 20 秒」，与原型 `fmtSpan()` 一致。 */
export function fmtSpan(totalSeconds: number): string {
  const seconds = Math.max(0, Math.round(totalSeconds));
  const minutes = Math.floor(seconds / 60);
  const rest = seconds % 60;
  if (!minutes) {
    return `${rest} 秒`;
  }
  return `${minutes} 分${rest ? ` ${rest} 秒` : '钟'}`;
}

/** 把数值夹到区间内。 */
export function clamp(value: number, min: number, max: number): number {
  return Math.min(Math.max(value, min), max);
}

/** 按提醒规则挑一张封面图，供页面与卡片使用。 */
function coverOf(reminder: Reminder): { src: string; alt: string } {
  const picked = pickContent(reminder);
  return {
    src: picked.bg?.src || picked.video?.cover || FALLBACK_BG,
    alt: picked.bg?.alt || reminder.title,
  };
}

/**
 * 拼一张弹窗页卡片。
 *
 * @param reminder 弹窗型提醒
 * @returns 卡片数据，倒计时取「弹出时长」
 */
export function buildPopupCard(reminder: Reminder): PageCardView {
  const title = reminder.title || '该休息一下了';
  const cover = coverOf(reminder);
  const hold = Math.max(0, Math.round(reminder.popupHold));
  return {
    kind: 'popup',
    kicker: scheduleText(reminder),
    title,
    preBody: reminder.preBody,
    body: reminder.body,
    img: cover.src,
    alt: cover.alt,
    position: state.configApplied.position,
    positionLabel: POSITION_LABELS[state.configApplied.position],
    countdownSec: hold,
    holdSec: hold,
    snooze: [...state.configApplied.snooze],
    reminderId: reminder.id,
    titleCount: title.length,
  };
}

/**
 * 拼一张预提醒页卡片。
 *
 * `preBody` 保留未替换的 `{remaining}`，由页面按倒计时实时替换；`body` 是打开
 * 那一刻的成品，供不支持动态替换的场景兜底。
 *
 * @param reminder 锁屏型提醒
 * @returns 卡片数据，倒计时取「提前时间」
 */
export function buildPrelockCard(reminder: Reminder): PageCardView {
  const title = reminder.title || '该休息一下了';
  const cover = coverOf(reminder);
  const countdown = Math.max(0, Math.round(reminder.advance));
  const template = String(reminder.preBody || reminder.body || '');
  return {
    kind: 'lock',
    kicker: '锁屏预提醒',
    title,
    preBody: template,
    body: template.replace(/\{remaining\}/g, fmtSpan(countdown)),
    img: cover.src,
    alt: cover.alt,
    position: state.configApplied.position,
    positionLabel: POSITION_LABELS[state.configApplied.position],
    countdownSec: countdown,
    holdSec: 0,
    snooze: [...state.configApplied.snooze],
    reminderId: reminder.id,
    titleCount: title.length,
  };
}

/** 把整屏提醒页恢复成关闭态，视频弹窗状态原样保留。 */
export function resetPage(): void {
  state.page = { ...createInitialPage(state.configApplied.volume), video: state.page.video };
}

/** 把角落卡恢复成关闭态，位置与稍后选项取已生效设置。 */
export function resetCorner(): void {
  state.corner = createInitialCorner(state.configApplied.position, state.configApplied.snooze);
}

/** 在内容库里按 id 找一条视频。 */
export function findVideo(id: Id): LibraryItem | null {
  return state.library.items.find((item) => item.id === id && item.type === 'video') ?? null;
}

/**
 * 用内容库条目拼一份刚打开的视频弹窗视图。
 *
 * @param item 视频条目
 * @returns 进度归零、默认音量取已生效设置的弹窗视图
 */
export function buildVideoModal(item: LibraryItem): VideoModalView {
  return {
    open: true,
    itemId: item.id,
    title: item.title,
    cover: item.cover,
    alt: item.alt,
    badge: `视频 · ${fmtClock(item.duration)}`,
    durationSec: item.duration,
    elapsedSec: 0,
    playing: true,
    muted: false,
    volume: state.configApplied.volume,
    maxed: false,
  };
}

/** 把视频弹窗恢复成关闭态，音量回到已生效的默认值。 */
export function resetVideo(): void {
  state.page = { ...state.page, video: createInitialVideoModal(state.configApplied.volume) };
}

/**
 * 改视频弹窗的一处状态。
 *
 * 每次换成新的页面与视频对象：Mock 的状态与界面看到的是同一份数据，原地改字段
 * 触发不了界面更新。
 *
 * @param patch 要覆盖的视频字段
 */
export function patchVideo(patch: Partial<VideoModalView>): void {
  state.page = { ...state.page, video: { ...state.page.video, ...patch } };
}
