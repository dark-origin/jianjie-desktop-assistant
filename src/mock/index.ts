/**
 * Mock 装配入口。
 *
 * 两种环境：
 * - 浏览器（`bun run dev` 的联调台）：命令由进程内 handler 执行，原生命令由
 *   `native.ts` 的替身接管，事件走本地分发器；每秒推进一次替身计时。
 * - Tauri：Mock 只接管非原生命令，执行后带版本号提交共享域；原生命令直连 Rust，
 *   事件源是「本地分发器 + Tauri 事件」的合并。
 *
 * 这是 Mock 阶段唯一的开关点，接入完整 Rust 后端后删掉 `src/mock/` 即可。
 */
import { invokeNative, isNative, setCommandTransport } from '../api/commands';
import { EVENT_NAMES, onTauriEvent, setEventSource, type Unsubscribe } from '../api/events';
import { installDebug, uninstallDebug } from './debug';
import { clearAll, emit, on } from './emitter';
import { handle } from './handlers';
import { nativeStub, nativeTick, resetNative } from './native';
import { flushToasts, inTauri, initSync } from './sync';

/** 替身计时的推进间隔（毫秒）。 */
const NATIVE_TICK_MS = 1000;

/** 是否已装配，避免重复注入。 */
let installed = false;

/** 浏览器环境下的替身计时器。 */
let nativeTimer: ReturnType<typeof setInterval> | undefined;

/** 已建立的 Tauri 事件订阅，卸载时逐个退订。 */
const tauriSubs: Unsubscribe[] = [];

/**
 * 把本地分发器与 Tauri 事件合并成一个事件源。
 *
 * @param name 事件名
 * @param handler 载荷处理函数
 * @returns 取消订阅函数
 */
async function mergedSource(
  name: string,
  handler: (payload: unknown) => void,
): Promise<Unsubscribe> {
  const offLocal = on(name, handler);
  try {
    const offTauri = await onTauriEvent<unknown>(name, handler);
    tauriSubs.push(offTauri);
    return () => {
      offLocal();
      offTauri();
    };
  } catch (error) {
    console.warn(`[mock] 订阅 Tauri 事件失败：${name}`, error);
    return offLocal;
  }
}

/**
 * 把 Tauri 的会话事件转投到本地分发器。
 *
 * Tauri 环境下会话由 Rust 产生，事件只走 Tauri 总线；而 Mock 的 player handler 仍用
 * `on()` 订阅本地分发器维护锁屏视图，不转发就会一直读到关闭态，`p-seek` 等本地命令
 * 便用空视频列表覆盖播放器 store。只做「Tauri → 本地」单向转发，不会与本地 emit
 * 形成回路；经合并事件源订阅的 store 会收到同一载荷两份，替换状态幂等，可以接受。
 */
async function forwardSessionEvents(): Promise<void> {
  try {
    const off = await onTauriEvent<unknown>(EVENT_NAMES.sessionChanged, (payload) => {
      emit(EVENT_NAMES.sessionChanged, payload);
    });
    tauriSubs.push(off);
  } catch (error) {
    console.warn('[mock] 转发会话事件失败', error);
  }
}

/**
 * 装配 Mock：注入命令传输与事件源、启动替身计时或同步层、挂调试接口。
 *
 * 设置 `VITE_USE_MOCK=false` 时不装配，命令与事件仍走 Tauri。
 */
export function installMock(): void {
  if (import.meta.env.VITE_USE_MOCK === 'false') {
    return;
  }
  if (installed) {
    return;
  }
  installed = true;

  if (inTauri()) {
    setCommandTransport((name, args) =>
      // 原生命令直连 Rust；其余交给 Mock，执行后提交共享域。
      isNative(name) ? invokeNative(name, args) : handle(name, args),
    );
    setEventSource(mergedSource);
    void forwardSessionEvents();
    void initSync();
  } else {
    setCommandTransport((name, args) => (isNative(name) ? nativeStub(name, args) : handle(name, args)));
    setEventSource((name, cb) => Promise.resolve(on(name, cb)));
    nativeTimer = setInterval(() => {
      nativeTick();
    }, NATIVE_TICK_MS);
  }

  installDebug();
}

/**
 * 停止 Mock：清定时器、撤调试接口、恢复默认通道并清空订阅。
 */
export function stopMock(): void {
  if (nativeTimer !== undefined) {
    clearInterval(nativeTimer);
    nativeTimer = undefined;
  }
  for (const off of tauriSubs) {
    off();
  }
  tauriSubs.length = 0;
  uninstallDebug();
  clearAll();
  resetNative();
  flushToasts();
  installed = false;
}
