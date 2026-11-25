/**
 * 前端订阅 Rust 事件的唯一出口。
 *
 * 约定：`listen(` 只允许出现在本文件。store 一律经 `onEvent()` 订阅；
 * Mock 阶段由 `installMock()` 把事件源换成进程内分发器。
 */

import { listen } from '@tauri-apps/api/event';

/** 取消订阅函数，调用后不再收到该事件。 */
export type Unsubscribe = () => void;

/** 事件名常量：取值与 Mock 分发器、后续 Rust 侧常量保持一致。 */
export const EVENT_NAMES = {
  shellChanged: 'shell://changed',
  settingsChanged: 'settings://changed',
  reminderChanged: 'reminder://changed',
  templatesChanged: 'templates://changed',
  libraryChanged: 'library://changed',
  taskTreeChanged: 'task-tree://changed',
  todayChanged: 'today://changed',
  schedulerTick: 'scheduler://tick',
  playerChanged: 'player://changed',
  pageChanged: 'page://changed',
  toastPush: 'toast://push',
} as const;

/** 事件名取值类型。 */
export type EventName = (typeof EVENT_NAMES)[keyof typeof EVENT_NAMES];

/**
 * 事件源实现：订阅一个事件名，把载荷交给回调，并返回取消订阅函数。
 *
 * @param name 事件名，通常取 `EVENT_NAMES` 的某个值。
 * @param handler 载荷处理函数，只接收载荷本体。
 * @returns 取消订阅函数。
 */
export type EventSource = (
  name: string,
  handler: (payload: unknown) => void,
) => Promise<Unsubscribe>;

/** 默认事件源：走 Tauri 的 `listen`。 */
const defaultSource: EventSource = (name, handler) =>
  listen<unknown>(name, (event) => handler(event.payload));

/** 当前生效的事件源，默认指向 Tauri。 */
let source: EventSource = defaultSource;

/**
 * 替换事件源实现，Mock 模式用它换成进程内分发器。
 *
 * @param fn 新的事件源实现。
 */
export function setEventSource(fn: EventSource): void {
  source = fn;
}

/** 恢复默认事件源，供测试与热更新清理使用。 */
export function resetEventSource(): void {
  source = defaultSource;
}

/**
 * 订阅一个事件，只把载荷交给回调。
 *
 * @param name 事件名，通常取 `EVENT_NAMES` 的某个值。
 * @param cb 载荷处理函数，参数按 `T` 收窄。
 * @returns 取消订阅函数。
 */
export async function onEvent<T>(name: string, cb: (payload: T) => void): Promise<Unsubscribe> {
  return source(name, (payload) => cb(payload as T));
}
