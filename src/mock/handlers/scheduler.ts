/**
 * @file 06 提醒调度的命令处理器。
 *
 * 调度算法全部在 `src/mock/scheduler.ts`，本文件只暴露读取快照与立即判定两个命令，
 * 供 `useSchedulerStore.load()` 与界面用例使用。模块初始化时重算一次下次触发时间，
 * 让页面打开即有可读的调度快照。
 */
import { ensureNextFires, tick } from '../scheduler';
import { state } from '../state';

/** 调度视图：每个启用提醒的下次触发时间戳（毫秒）。 */
interface SchedulerView {
  /** 提醒 id → 下次触发时间戳。 */
  nextFireAt: Record<string, number>;
}

/**
 * 读取当前调度快照。
 *
 * @returns 下次触发时间表的浅拷贝，避免调用方改到内部状态
 */
function getView(): SchedulerView {
  return { nextFireAt: { ...state.scheduler.nextFireAt } };
}

// 模块初始化即重算一次；`ensureNextFires()` 幂等，重复调用只会按当前时刻刷新时间表。
ensureNextFires();

export default {
  'scheduler.get': (): SchedulerView => getView(),
  'scheduler-tick': (): SchedulerView => {
    tick();
    return getView();
  },
};
