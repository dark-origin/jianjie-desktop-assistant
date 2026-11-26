<script setup lang="ts">
/**
 * 浏览器联调台：把三个主窗口与四个浮层按单窗口的方式叠起来。
 *
 * 只在开发构建里出现，给 `tools/ui-check` 的界面用例与截图配方用；生产构建与
 * Tauri 窗口都不包含它。任务栏与托盘菜单已经移除，入口改由原生命令模拟：
 * `window_open` 只改这里的 `shell.win`，角落卡与整屏页分别挂载以免重复。
 */
import { computed } from 'vue';

import type { WindowName } from '../api/types';
import ConfirmDialog from '../components/ConfirmDialog.vue';
import { useShellStore } from '../stores/useShellStore';
import BoardWindow from '../views/board/BoardWindow.vue';
import CornerLayer from '../views/corner/CornerLayer.vue';
import ReminderWindow from '../views/pages/ReminderWindow.vue';
import LockScreen from '../views/player/LockScreen.vue';
import SettingsWindow from '../views/settings/SettingsWindow.vue';
import TodayWindow from '../views/today/TodayWindow.vue';

const shell = useShellStore();

/** 联调台当前显示的主窗口；未加载时先显示设置中心。 */
const current = computed<WindowName | null>(() => shell.state?.win ?? 'settings');
</script>

<template>
  <div class="dev-stage" data-stage="dev">
    <div class="dev-canvas">
      <SettingsWindow v-show="current === 'settings'" />
      <BoardWindow v-show="current === 'board'" />
      <TodayWindow v-show="current === 'today'" />
    </div>
    <CornerLayer />
    <ReminderWindow mode="page" />
    <LockScreen />
    <ConfirmDialog />
  </div>
</template>

<style>
/* 联调台铺满页面，三个主窗口叠在同一个舞台上，和原型一致 */
.dev-stage {
  position: relative;
  height: 100%;
  overflow: hidden;
  background: var(--desk);
}

.dev-canvas {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  padding: 14px 20px 6px;
}

.dev-canvas > * {
  grid-area: 1 / 1;
}
</style>
