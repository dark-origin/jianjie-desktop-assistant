/**
 * Rust 事件订阅的唯一出口。
 *
 * 约定：其他前端文件一律不得直接调用 `listen(`。事件名必须与
 * `src-tauri/src/app/events.rs` 中的常量保持一致，改名时两处一起改。
 */
import { listen } from '@tauri-apps/api/event';

/** 取消订阅函数，调用后不再收到该事件。 */
export type Unsubscribe = () => void;

/** Rust 侧事件名常量。 */
export const EVENT_NAMES = {
  settingsChanged: 'settings://changed',
  reminderChanged: 'reminder://changed',
  schedulerTick: 'scheduler://tick',
  taskTreeChanged: 'task-tree://changed',
  libraryChanged: 'library://changed',
} as const;

/**
 * 订阅一个事件，只把载荷交给回调。
 *
 * @param name Rust 侧事件名。
 * @param handler 载荷处理函数。
 * @returns 取消订阅函数。
 */
async function subscribe<T>(name: string, handler: (payload: T) => void): Promise<Unsubscribe> {
  return listen<T>(name, (event) => handler(event.payload));
}

/**
 * 订阅设置变更事件。
 *
 * @param handler 最新设置快照。
 */
export function onSettingsChanged(handler: (payload: unknown) => void): Promise<Unsubscribe> {
  return subscribe(EVENT_NAMES.settingsChanged, handler);
}

/**
 * 订阅提醒定义变更事件。
 *
 * @param handler 最新提醒快照。
 */
export function onReminderChanged(handler: (payload: unknown) => void): Promise<Unsubscribe> {
  return subscribe(EVENT_NAMES.reminderChanged, handler);
}

/**
 * 订阅调度器心跳事件。
 *
 * @param handler 本次心跳的调度状态。
 */
export function onSchedulerTick(handler: (payload: unknown) => void): Promise<Unsubscribe> {
  return subscribe(EVENT_NAMES.schedulerTick, handler);
}

/**
 * 订阅任务树变更事件，计划看板与今日清单共用。
 *
 * @param handler 最新任务快照。
 */
export function onTaskTreeChanged(handler: (payload: unknown) => void): Promise<Unsubscribe> {
  return subscribe(EVENT_NAMES.taskTreeChanged, handler);
}

/**
 * 订阅内容库变更事件。
 *
 * @param handler 最新内容库快照。
 */
export function onLibraryChanged(handler: (payload: unknown) => void): Promise<Unsubscribe> {
  return subscribe(EVENT_NAMES.libraryChanged, handler);
}
