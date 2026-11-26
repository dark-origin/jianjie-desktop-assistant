/**
 * Mock 装配入口（仅浏览器）。
 *
 * `bun run dev` 的联调台没有 Rust：命令由进程内 handler 执行，原生命令由
 * `native.ts` 的替身接管，事件走本地分发器，每秒推进一次替身计时。
 * 桌面端完全不装配本模块（见 `src/main.ts`），命令与事件直连 Rust。
 */
import { isNative, setCommandTransport } from '../api/commands';
import { EVENT_NAMES, setEventSource } from '../api/events';
import type { SchedulerView } from '../api/types';
import { installDebug, uninstallDebug } from './debug';
import { clearAll, on } from './emitter';
import { handle } from './handlers';
import { nativeStub, nativeTick, resetNative } from './native';
import { state } from './state';

/** 替身计时的推进间隔（毫秒）。 */
const NATIVE_TICK_MS = 1000;

/** 是否已装配，避免重复注入。 */
let installed = false;

/** 浏览器环境下的替身计时器。 */
let nativeTimer: ReturnType<typeof setInterval> | undefined;

/**
 * 把调度视图镜像回 Mock 状态，供设置页与托盘菜单读取状态文字。
 *
 * 调度命令由 `native.ts` 的替身维护，视图经事件广播；调度 store 不再反向依赖 Mock。
 *
 * @param view 新的调度视图。
 */
function mirrorScheduler(view: unknown): void {
  if (!view || typeof view !== 'object' || !('paused' in view)) return;
  state.schedulerView = view as SchedulerView;
}

/**
 * 装配 Mock：注入命令传输与事件源、启动替身计时、镜像调度视图、挂调试接口。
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

  setCommandTransport((name, args) => (isNative(name) ? nativeStub(name, args) : handle(name, args)));
  setEventSource((name, cb) => Promise.resolve(on(name, cb)));
  on(EVENT_NAMES.schedulerChanged, mirrorScheduler);
  nativeTimer = setInterval(() => {
    nativeTick();
  }, NATIVE_TICK_MS);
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
  uninstallDebug();
  clearAll();
  resetNative();
  installed = false;
}
