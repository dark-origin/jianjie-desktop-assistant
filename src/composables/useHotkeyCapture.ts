/**
 * 热键录入的按键捕获：录入态下把按下的组合键交给命令层，Esc 取消。
 *
 * 全局热键监听（`mock/hotkeys.ts`）在录入态主动让行，录入由这里独占；
 * 组件只提供「当前录入项」与两个回调，不判断组合键是否合法。
 */
import { onBeforeUnmount, onMounted } from 'vue';
import type { Ref } from 'vue';

import type { HotkeyKey } from '../api/types';

/** 修饰键名，与设置里保存的词条一致。 */
const MODIFIER_KEYS = ['Control', 'Alt', 'Shift', 'Meta'];

/** 录入捕获的入参。 */
export interface HotkeyCaptureOptions {
  /** 当前正在录入的热键项；`null` 表示未在录入。 */
  recording: Ref<HotkeyKey | null>;
  /** 收到完整组合键时调用。 */
  onSet: (key: HotkeyKey, parts: string[]) => void;
  /** 取消录入。 */
  onCancel: () => void;
}

/**
 * 把按键翻译成热键词条。
 *
 * @param event 键盘事件
 * @returns 词条数组；只按修饰键时返回 `null` 表示继续等待主键
 */
function comboParts(event: KeyboardEvent): string[] | null {
  if (MODIFIER_KEYS.includes(event.key)) return null;
  const parts: string[] = [];
  if (event.ctrlKey) parts.push('Ctrl');
  if (event.altKey) parts.push('Alt');
  if (event.shiftKey) parts.push('Shift');
  if (event.metaKey) parts.push('Meta');
  const key = event.key.length === 1 ? event.key.toUpperCase() : event.key;
  parts.push(key === ' ' ? 'Space' : key);
  return parts;
}

/**
 * 安装录入态按键监听；组件卸载时移除，并在仍在录入时取消录入。
 *
 * @param options 当前录入项与两个回调
 */
export function useHotkeyCapture(options: HotkeyCaptureOptions): void {
  function onKeydown(event: KeyboardEvent): void {
    const key = options.recording.value;
    if (!key) return;
    event.preventDefault();
    if (event.key === 'Escape') {
      options.onCancel();
      return;
    }
    const parts = comboParts(event);
    if (!parts) return;
    options.onSet(key, parts);
  }

  onMounted(() => document.addEventListener('keydown', onKeydown));
  onBeforeUnmount(() => {
    document.removeEventListener('keydown', onKeydown);
    if (options.recording.value) options.onCancel();
  });
}
