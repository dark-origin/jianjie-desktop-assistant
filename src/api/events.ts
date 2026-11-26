/**
 * 前端订阅事件的唯一出口。
 *
 * 约定：`listen(` 只允许出现在本文件。store 一律经 `onEvent()` 订阅 Rust 广播的事件。
 */

import { listen } from '@tauri-apps/api/event';

/** 取消订阅函数，调用后不再收到该事件。 */
export type Unsubscribe = () => void;

/** 事件名常量：取值与 Rust 的 `app/events.rs` 逐字一致。 */
export const EVENT_NAMES = {
  shellChanged: 'shell://changed',
  settingsChanged: 'settings://changed',
  reminderChanged: 'reminder://changed',
  templatesChanged: 'templates://changed',
  libraryChanged: 'library://changed',
  taskTreeChanged: 'task-tree://changed',
  todayChanged: 'today://changed',
  playerChanged: 'player://changed',
  toastChanged: 'toast://changed',
  videoModalChanged: 'video://changed',
  dataChanged: 'data://changed',
  sessionChanged: 'session://changed',
  schedulerChanged: 'scheduler://changed',
  windowMaximized: 'window://maximized',
  noiseChanged: 'noise://changed',
} as const;

/** 事件名取值类型。 */
export type EventName = (typeof EVENT_NAMES)[keyof typeof EVENT_NAMES];

/**
 * 订阅一个事件，只把载荷交给回调。
 *
 * @param name 事件名，通常取 `EVENT_NAMES` 的某个值。
 * @param cb 载荷处理函数，参数按 `T` 收窄。
 * @returns 取消订阅函数。
 */
export async function onEvent<T>(name: string, cb: (payload: T) => void): Promise<Unsubscribe> {
  return listen<T>(name, (event) => cb(event.payload));
}
