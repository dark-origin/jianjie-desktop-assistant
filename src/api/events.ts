/**
 * 前端订阅事件的唯一出口。
 *
 * 约定：`listen(` 只允许出现在本文件。store 一律经 `onEvent()` 订阅；
 * 浏览器环境由 `src/mock/index.ts` 把事件源换成「本地分发器 + 原生事件」的合并。
 */

import { listen } from '@tauri-apps/api/event';

/** 取消订阅函数，调用后不再收到该事件。 */
export type Unsubscribe = () => void;

/** 事件名常量：取值与 Rust 的 `app/events.rs`、Mock 分发器逐字一致。 */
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

/**
 * 直接订阅 Tauri 事件，不经过可替换的事件源。
 *
 * 只在 Tauri 环境下调用；浏览器里 `listen` 会直接失败，调用方需要自行判断环境。
 *
 * @param name 事件名。
 * @param cb 载荷处理函数。
 * @returns 取消订阅函数。
 */
export async function onTauriEvent<T>(name: string, cb: (payload: T) => void): Promise<Unsubscribe> {
  return listen<T>(name, (event) => cb(event.payload));
}
