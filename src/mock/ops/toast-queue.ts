/**
 * @file 浏览器替身用的提示条定时器表。
 *
 * Tauri 环境里提示条队列与驻留计时归 Rust，本模块只在浏览器联调台里保留一张
 * 本地定时器表，供 `src/mock/native.ts` 与既有用例清空残留计时使用。
 */

/** 每条提示条的驻留计时器句柄，键为提示条 id。 */
const toastTimers = new Map<string, number>();

/**
 * 取消某条提示条的本地驻留计时。
 *
 * @param id 提示条 id
 * @returns 确实存在该 id 的计时器时为 `true`；没有记录为 `false`
 */
export function dropToast(id: string): boolean {
  const timer = toastTimers.get(id);
  if (timer === undefined) {
    return false;
  }
  clearTimeout(timer);
  toastTimers.delete(id);
  return true;
}

/** 清空全部本地驻留计时，供联调台复位使用。 */
export function clearToastTimers(): void {
  toastTimers.forEach((timer) => clearTimeout(timer));
  toastTimers.clear();
}
