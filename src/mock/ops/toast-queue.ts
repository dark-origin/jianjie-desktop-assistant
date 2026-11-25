/**
 * @file 提示条的生命周期：驻留计时与移除。
 *
 * 提示条由各模块经 `ctx.toast()` 推入 `state.toasts` 并发 `toast://push`，本模块
 * 给每条新提示条安排自动移除（普通 5.2 秒、常驻 9 秒），并在移除后广播外壳视图，
 * 让界面的提示条堆叠与 `ShellView.toasts` 同步。
 */
import { TOAST_MS, TOAST_STICKY_MS } from '../../api/contract';
import { EVENT_NAMES } from '../../api/events';
import type { ToastItem } from '../../api/types';
import { on } from '../emitter';
import { notifyShell } from '../scheduler';
import { state } from '../state';

/** 每条提示条的驻留计时器，键为提示条 id。 */
const toastTimers = new Map<string, ReturnType<typeof setTimeout>>();

/**
 * 移掉一条提示条并广播外壳。
 *
 * @param id 提示条 id
 * @returns 确实移掉了这一条时为 `true`；已经不在列表里为 `false`
 */
export function dropToast(id: string): boolean {
  const index = state.toasts.findIndex((item) => item.id === id);
  if (index < 0) {
    return false;
  }
  state.toasts.splice(index, 1);
  clearTimeout(toastTimers.get(id));
  toastTimers.delete(id);
  notifyShell();
  return true;
}

/**
 * 给一条提示条安排自动移除。
 *
 * @param item 提示条
 */
function scheduleToastExpiry(item: ToastItem): void {
  clearTimeout(toastTimers.get(item.id));
  const delay = item.sticky ? TOAST_STICKY_MS : TOAST_MS;
  const timer = setTimeout(() => {
    toastTimers.delete(item.id);
    dropToast(item.id);
  }, delay);
  toastTimers.set(item.id, timer);
}

/** 订上 `toast://push`，此后每条新提示条都会按语义色对应的时限自动消失。 */
export function installToastExpiry(): void {
  on(EVENT_NAMES.toastPush, (payload) => {
    const item = payload as ToastItem;
    if (state.toasts.some((entry) => entry.id === item.id)) {
      scheduleToastExpiry(item);
    }
  });
}
