/**
 * Mock 进程内事件分发器。
 *
 * 替代 Tauri 的事件总线：`installMock()` 把 `on()` 包装成 `EventSource` 注入通道，
 * 处理函数改完状态后用 `emit()` 通知前端。订阅者异常互不影响，单条失败只告警。
 */

/** 事件订阅回调，只接收载荷本体。 */
type Handler = (payload: unknown) => void;

/** 事件名 → 订阅者集合。 */
const listeners = new Map<string, Set<Handler>>();

/**
 * 订阅一个事件。
 *
 * @param name 事件名，通常取 `EVENT_NAMES` 的某个值
 * @param cb 载荷处理函数
 * @returns 取消订阅函数，重复调用无副作用
 */
export function on(name: string, cb: Handler): () => void {
  let handlers = listeners.get(name);
  if (!handlers) {
    handlers = new Set<Handler>();
    listeners.set(name, handlers);
  }
  handlers.add(cb);

  return () => {
    const current = listeners.get(name);
    if (!current) {
      return;
    }
    current.delete(cb);
    if (current.size === 0) {
      listeners.delete(name);
    }
  };
}

/**
 * 同步通知某个事件的全部订阅者。
 *
 * 遍历当前订阅者的快照，回调里再订阅或退订不会影响本次分发；单个回调抛错时
 * 单独捕获并打印，避免一个界面错误中断其余订阅。
 *
 * @param name 事件名
 * @param payload 事件载荷
 */
export function emit(name: string, payload: unknown): void {
  const handlers = listeners.get(name);
  if (!handlers) {
    return;
  }
  for (const handler of Array.from(handlers)) {
    try {
      handler(payload);
    } catch (error) {
      console.error(`Mock 事件处理失败：${name}`, error);
    }
  }
}

/** 清空全部订阅，供热更新与 `stopMock()` 清理。 */
export function clearAll(): void {
  listeners.clear();
}
