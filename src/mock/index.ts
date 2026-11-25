/**
 * Mock 装配入口。
 *
 * `installMock()` 把命令通道与事件通道换成进程内实现，并启动调度与暂停时段检查；
 * 这是 Mock 阶段唯一的开关点，接入 Rust 后删掉 `src/mock/` 与本次调用即可。
 */
import { resetCommandTransport, setCommandTransport } from '../api/commands';
import { resetEventSource, setEventSource } from '../api/events';
import { installDebug, uninstallDebug } from './debug';
import { clearAll, on } from './emitter';
import { handle } from './handlers';

/** 调度判定间隔（毫秒）：每秒算一次下次触发。 */
const TICK_INTERVAL_MS = 1000;

/** 暂停时段检查间隔（毫秒）：每 20 秒比一次时段。 */
const PAUSE_CHECK_INTERVAL_MS = 20_000;

/** 调度模块的类型，用动态导入取得，模块缺失时 Mock 其余部分仍可用。 */
type SchedulerModule = typeof import('./scheduler');

/** 是否已装配，避免重复注入。 */
let installed = false;

/** 已加载的调度模块，加载成功后复用。 */
let scheduler: SchedulerModule | null = null;

/** 调度模块缺失的告警只打一次，避免每秒刷屏。 */
let schedulerWarned = false;

/** 本次装配启动的定时器，`stopMock()` 逐个清理。 */
let timers: ReturnType<typeof setInterval>[] = [];

/**
 * 加载调度模块。
 *
 * @returns 调度模块；尚未实现时返回 `null` 并只告警一次
 */
async function loadScheduler(): Promise<SchedulerModule | null> {
  if (scheduler) {
    return scheduler;
  }
  try {
    scheduler = await import('./scheduler');
  } catch (error) {
    if (!schedulerWarned) {
      schedulerWarned = true;
      console.warn('[mock] 调度模块尚未就绪，定时判定暂不生效', error);
    }
    return null;
  }
  return scheduler;
}

/**
 * 装配 Mock：注入命令传输与事件源、启动两个定时器、挂调试接口。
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

  setCommandTransport((name, args) => handle(name, args));
  setEventSource((name, cb) => Promise.resolve(on(name, cb)));

  timers = [
    setInterval(() => {
      void loadScheduler().then((module) => module?.tick());
    }, TICK_INTERVAL_MS),
    setInterval(() => {
      void loadScheduler().then((module) => module?.checkPauseWindow());
    }, PAUSE_CHECK_INTERVAL_MS),
  ];

  installDebug();
}

/** 停止 Mock：清定时器、撤调试接口、恢复默认通道并清空订阅。 */
export function stopMock(): void {
  for (const timer of timers) {
    clearInterval(timer);
  }
  timers = [];
  uninstallDebug();
  clearAll();
  resetCommandTransport();
  resetEventSource();
  scheduler = null;
  schedulerWarned = false;
  installed = false;
}
