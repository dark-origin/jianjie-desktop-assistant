<script setup lang="ts">
/**
 * 主窗口外壳：标题栏（品牌标记、标题、副标题、最小化与关闭）+ 内容区。
 *
 * 三个主窗口共用同一套外壳，窗口 id 按 `windowName` 生成（`#win-settings` 等），
 * 与原型一致，截图配方依赖这些 id。标题栏带 `data-tauri-drag-region`，
 * 让无系统边框的窗口可以按住拖动；最小化与关闭都发 `window_close`，
 * 由 Rust 隐藏当前窗口，状态由外壳 store 决定。
 */
import type { WindowName } from '../api/types';
import { useShellStore } from '../stores/useShellStore';

defineProps<{
  /** 窗口的无障碍名称，写到 `aria-label`。 */
  label: string;
  /** 标题栏主标题。 */
  title: string;
  /** 标题右侧的副标题说明。 */
  sub: string;
  /** 窗口标识，决定命令入参与默认元素 id。 */
  windowName: WindowName;
  /** 元素 id 覆盖：今日任务的 DOM id 在原型里叫 `#win-tasks`，与窗口标识不同名。 */
  domId?: string;
}>();

const shell = useShellStore();

/**
 * 隐藏当前窗口：最小化与关闭都走同一条原生命令，由 Rust 取调用窗口。
 *
 * 关闭请求被 Rust 拦住并改成隐藏，同时提示「已最小化到托盘」。
 */
function hideWindow(): void {
  void shell.dispatch('window_close');
}
</script>

<template>
  <section class="win" :id="domId ?? `win-${windowName}`" :aria-label="label">
    <div class="win-bar" data-tauri-drag-region>
      <span class="app-mark" aria-hidden="true" data-tauri-drag-region>简颉</span>
      <h1 data-tauri-drag-region>{{ title }}</h1>
      <span class="sub" data-tauri-drag-region>{{ sub }}</span>
      <div class="win-ctrls">
        <slot name="ctrls" />
        <button
          type="button"
          class="wc"
          data-act="minimize"
          aria-label="最小化到托盘"
          title="最小化到托盘"
          @click="hideWindow"
        >
          <svg
            class="od-icon"
            style="--od-icon-size: 12px"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.9"
            stroke-linecap="round"
            aria-hidden="true"
          >
            <path d="M5 12h14" />
          </svg>
        </button>
        <button
          type="button"
          class="wc close"
          data-act="close-window"
          aria-label="关闭窗口"
          title="关闭窗口"
          @click="hideWindow"
        >
          <svg
            class="od-icon"
            style="--od-icon-size: 12px"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.9"
            stroke-linecap="round"
            aria-hidden="true"
          >
            <path d="M6 6l12 12M18 6L6 18" />
          </svg>
        </button>
      </div>
    </div>
    <div class="win-body">
      <slot />
    </div>
  </section>
</template>
