<script setup lang="ts">
/**
 * 任务栏「页面预览」菜单：弹窗页面 / 预提醒页面 / 锁屏页面三项。
 *
 * 三项都是预览入口：先收起菜单，再发对应的页面命令。菜单由外壳视图控制显隐，
 * 组件只负责把菜单锚定在任务栏按钮上方、处理 Esc 与点击外部。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';

import { ESCAPE_PRIORITIES, registerEscape } from '../../composables/useEscapeStack';
import { useSchedulerStore } from '../../stores/useSchedulerStore';
import { useShellStore } from '../../stores/useShellStore';

/** 菜单项对应的页面命令。 */
const PAGE_COMMANDS = ['page-popup', 'page-prelock', 'page-lock'] as const;

/** 菜单宽度，与 `.dock-menu` 的 CSS 一致。 */
const MENU_WIDTH = 196;

const shell = useShellStore();
const scheduler = useSchedulerStore();

/** 菜单是否展开。 */
const open = computed(() => shell.state?.previewMenuOpen ?? false);

/** 菜单相对视口的定位，由任务栏按钮位置算出。 */
const anchor = ref({ left: 0, bottom: 0 });

/** Esc 处理器的注销函数，挂载后赋值、卸载时调用。 */
let unregisterEscape: () => void = () => {};

/** 菜单内联定位：原型里菜单贴在按钮上方 8px。 */
const menuStyle = computed(() => ({ left: `${anchor.value.left}px`, bottom: `${anchor.value.bottom}px` }));

/** 按 `#dock-preview` 的当前位置重算菜单落点。 */
function updateAnchor(): void {
  const button = document.querySelector('#dock-preview');
  if (!(button instanceof HTMLElement)) return;
  const rect = button.getBoundingClientRect();
  anchor.value = {
    left: Math.max(8, Math.min(rect.left, window.innerWidth - MENU_WIDTH - 8)),
    bottom: window.innerHeight - rect.top + 8,
  };
}

/** 收起菜单；展开时 `dock-preview` 只会关闭它。 */
function closeMenu(): void {
  if (open.value) void shell.dispatch('dock-preview');
}

/**
 * 预览一种页面：先收菜单，再打开对应页面。
 *
 * @param command 页面命令 id
 */
async function preview(command: (typeof PAGE_COMMANDS)[number]): Promise<void> {
  await shell.dispatch('dock-preview');
  await scheduler.dispatch(command);
}

/** 点击菜单外部时收起；点在菜单或按钮上不处理。 */
function onPointerDown(event: PointerEvent): void {
  if (!open.value) return;
  const target = event.target;
  if (!(target instanceof Element)) return;
  if (target.closest('#dock-preview-menu') || target.closest('#dock-preview')) return;
  closeMenu();
}

watch(open, async (expanded) => {
  if (expanded) {
    await nextTick();
    updateAnchor();
    window.addEventListener('resize', updateAnchor);
    return;
  }
  window.removeEventListener('resize', updateAnchor);
});

onMounted(() => {
  document.addEventListener('pointerdown', onPointerDown);
  unregisterEscape = registerEscape(ESCAPE_PRIORITIES.previewMenu, () => {
    if (!open.value) return false;
    closeMenu();
    return true;
  });
});

onBeforeUnmount(() => {
  document.removeEventListener('pointerdown', onPointerDown);
  window.removeEventListener('resize', updateAnchor);
  unregisterEscape();
});
</script>

<template>
  <div
    class="dock-menu"
    id="dock-preview-menu"
    role="menu"
    :hidden="!open"
    :style="menuStyle"
    aria-label="页面预览"
  >
    <button type="button" class="dm-item" role="menuitem" data-act="page-popup" @click="preview('page-popup')">
      弹窗页面
    </button>
    <button type="button" class="dm-item" role="menuitem" data-act="page-prelock" @click="preview('page-prelock')">
      预提醒页面
    </button>
    <button type="button" class="dm-item" role="menuitem" data-act="page-lock" @click="preview('page-lock')">
      锁屏页面
    </button>
  </div>
</template>

<style scoped>
/* 菜单挂载在根节点而非任务栏内，改为相对视口定位，落点由脚本按按钮位置算出 */
#dock-preview-menu {
  position: fixed;
}
</style>
