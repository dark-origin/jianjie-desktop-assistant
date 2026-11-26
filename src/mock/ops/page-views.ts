/**
 * @file 07 视频弹窗的视图拼装。
 *
 * 只保留弹窗自己的拼装：时长格式化、按 id 找视频、生成弹窗视图、恢复关闭态。
 * 整屏提醒页与角落卡的拼装已迁到 `ops/preview-views.ts`，那边服务浏览器替身与
 * 提醒管理的预览入口，两边不共用实现。
 */
import type { Id, LibraryItem, VideoModalView } from '../../api/types';
import { createInitialVideoModal } from '../seed';
import { state } from '../state';

/** 把秒数格式化成 `mm:ss`，与原型 `fmt()` 一致。 */
export function fmtClock(totalSeconds: number): string {
  const seconds = Math.max(0, Math.round(totalSeconds));
  const minutes = Math.floor(seconds / 60);
  return `${String(minutes).padStart(2, '0')}:${String(seconds % 60).padStart(2, '0')}`;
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
  state.videoModal = createInitialVideoModal(state.configApplied.volume);
}

/**
 * 改视频弹窗的一处状态。
 *
 * 每次换成新的对象：Mock 的状态与界面看到的是同一份数据，原地改字段触发不了界面更新。
 *
 * @param patch 要覆盖的弹窗字段
 */
export function patchVideo(patch: Partial<VideoModalView>): void {
  state.videoModal = { ...state.videoModal, ...patch };
}
