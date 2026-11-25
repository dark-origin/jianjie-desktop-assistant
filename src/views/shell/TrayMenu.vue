<script setup lang="ts">
/**
 * 托盘右键菜单：六项分三组，向上弹出。
 *
 * 菜单开关、暂停状态文字与勾选都由外壳视图给出；本组件只负责把点击转成命令，
 * 以及退出项先走确认框。Esc 与点击菜单外部都会收起菜单。
 */
import { computed, onBeforeUnmount, onMounted } from 'vue';

import { useConfirm } from '../../composables/useConfirm';
import { ESCAPE_PRIORITIES, registerEscape } from '../../composables/useEscapeStack';
import { useShellStore } from '../../stores/useShellStore';

/** 托盘菜单里可点击的六项。 */
type TrayItem = 'settings' | 'board' | 'today' | 'lock' | 'pause' | 'quit';

const shell = useShellStore();
const { confirm } = useConfirm();

/** 外壳视图；未加载时按收起处理。 */
const view = computed(() => shell.state);
/** 菜单是否展开。 */
const open = computed(() => view.value?.trayMenuOpen ?? false);
/** 暂停项右侧的状态文字。 */
const pauseText = computed(() => view.value?.menuPauseText ?? '运行中');
/** 暂停项的勾选状态。 */
const paused = computed(() => view.value?.paused ?? false);

/** Esc 处理器的注销函数，挂载后赋值、卸载时调用。 */
let unregisterEscape: () => void = () => {};

/** 收起菜单；菜单已开时 `tray-click` 只会关闭它。 */
function closeMenu(): void {
  if (open.value) void shell.dispatch('tray-click');
}

/**
 * 执行一个托盘菜单项。
 *
 * 只有退出需要先确认：确认后仍走 `tray-item`，退出态由外壳命令统一收拾；
 * 打开设置/看板/今日、健康锁屏与暂停全部由外壳命令处理并顺手收起菜单。
 *
 * @param item 菜单项标识
 */
async function choose(item: TrayItem): Promise<void> {
  if (item === 'quit') {
    const ok = await confirm({
      title: '退出程序',
      body: '退出后托盘图标、全局热键与提醒引擎都会停止。',
      okLabel: '退出',
      danger: true,
    });
    if (!ok) return;
  }
  await shell.dispatch('tray-item', { item });
}

/** 点击菜单外部时收起；点在菜单或托盘按钮上不处理。 */
function onPointerDown(event: PointerEvent): void {
  if (!open.value) return;
  const target = event.target;
  if (!(target instanceof Element)) return;
  if (target.closest('#tray-menu') || target.closest('#tray-btn')) return;
  closeMenu();
}

onMounted(() => {
  document.addEventListener('pointerdown', onPointerDown);
  unregisterEscape = registerEscape(ESCAPE_PRIORITIES.trayMenu, () => {
    if (!open.value) return false;
    closeMenu();
    return true;
  });
});

onBeforeUnmount(() => {
  document.removeEventListener('pointerdown', onPointerDown);
  unregisterEscape();
});
</script>

<template>
  <div class="tray-menu" id="tray-menu" role="menu" :hidden="!open" aria-label="简颉托盘菜单">
    <button type="button" class="tm-item" role="menuitem" data-act="tray-item" data-item="settings" @click="choose('settings')">
      <svg
        class="od-icon"
        style="--od-icon-size: 14px"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="1.75"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
      >
        <path d="M4 7h8M16 7h4M4 12h3M11 12h9M4 17h10M18 17h2" />
        <circle cx="14" cy="7" r="2" />
        <circle cx="9" cy="12" r="2" />
        <circle cx="16" cy="17" r="2" />
      </svg>
      打开设置中心
    </button>
    <button type="button" class="tm-item" role="menuitem" data-act="tray-item" data-item="board" @click="choose('board')">
      <svg
        class="od-icon"
        style="--od-icon-size: 14px"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="1.75"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
      >
        <rect x="3.5" y="4" width="4.6" height="16" rx="1.4" />
        <rect x="9.7" y="4" width="4.6" height="11" rx="1.4" />
        <rect x="15.9" y="4" width="4.6" height="14" rx="1.4" />
      </svg>
      打开计划任务看板
    </button>
    <button type="button" class="tm-item" role="menuitem" data-act="tray-item" data-item="today" @click="choose('today')">
      <svg
        class="od-icon"
        style="--od-icon-size: 14px"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="1.75"
        stroke-linecap="round"
        aria-hidden="true"
      >
        <path d="M9 6.5h11M9 12h11M9 17.5h11" />
        <circle cx="4.5" cy="6.5" r="1.1" />
        <circle cx="4.5" cy="12" r="1.1" />
        <circle cx="4.5" cy="17.5" r="1.1" />
      </svg>
      打开今日任务
    </button>
    <button type="button" class="tm-item" role="menuitem" data-act="tray-item" data-item="lock" @click="choose('lock')">
      <svg
        class="od-icon"
        style="--od-icon-size: 14px"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="1.75"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
      >
        <rect x="5" y="10" width="14" height="10" rx="2" />
        <path d="M8.5 10V7.5a3.5 3.5 0 0 1 7 0V10" />
      </svg>
      开始健康锁屏
    </button>
    <div class="tm-sep" role="separator" />
    <button
      type="button"
      class="tm-item"
      role="menuitemcheckbox"
      data-act="tray-item"
      data-item="pause"
      id="tm-pause"
      :aria-checked="paused ? 'true' : 'false'"
      @click="choose('pause')"
    >
      <svg
        class="od-icon tm-check"
        style="--od-icon-size: 14px"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="2"
        stroke-linecap="round"
        aria-hidden="true"
      >
        <path d="M9 5v14M15 5v14" />
      </svg>
      暂停所有提醒
      <span class="tm-state" id="tm-pause-state">{{ pauseText }}</span>
    </button>
    <div class="tm-sep" role="separator" />
    <button
      type="button"
      class="tm-item danger"
      role="menuitem"
      data-act="tray-item"
      data-item="quit"
      @click="choose('quit')"
    >
      <svg
        class="od-icon"
        style="--od-icon-size: 14px"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="1.75"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
      >
        <path d="M15 5H6a1 1 0 0 0-1 1v12a1 1 0 0 0 1 1h9" />
        <path d="M17 8.5l3.5 3.5L17 15.5M20 12h-9" />
      </svg>
      退出程序
    </button>
  </div>
</template>
