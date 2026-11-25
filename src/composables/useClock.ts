/**
 * 任务栏时钟：每 30 秒刷新一次 `HH:MM`。
 *
 * 时钟只做显示，不参与调度；跨分钟时最多滞后 30 秒，与原型行为一致。
 */
import { onUnmounted, ref, type Ref } from 'vue';

/** 刷新间隔，毫秒。 */
const REFRESH_MS = 30_000;

/** 按本地时间格式化为两位小时与分钟的 `HH:MM`。 */
function formatClock(date = new Date()): string {
  const hours = String(date.getHours()).padStart(2, '0');
  const minutes = String(date.getMinutes()).padStart(2, '0');
  return `${hours}:${minutes}`;
}

/**
 * 创建会自动销毁的时钟引用。
 *
 * @returns 响应式的当前时间 `HH:MM`。
 */
export function useClock(): Ref<string> {
  const clock = ref(formatClock());
  const timer = setInterval(() => {
    clock.value = formatClock();
  }, REFRESH_MS);

  onUnmounted(() => clearInterval(timer));

  return clock;
}
