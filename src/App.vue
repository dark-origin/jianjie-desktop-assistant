<script setup lang="ts">
/**
 * 窗口外壳：Tauri 下每个窗口只渲染自己那一块，浏览器下渲染联调台。
 *
 * 窗口标识由 `main.ts` 从地址读出来后再传进来；联调台只在开发构建里存在，
 * 生产构建与桌面窗口都不包含它。
 */
import { onMounted, ref, watch } from 'vue';

import ConfirmDialog from './components/ConfirmDialog.vue';
import { applyTheme } from './composables/useTheme';
import DevStage from './dev/DevStage.vue';
import { startStores, type WindowLabel } from './stores/start';
import { useSettingsStore } from './stores/useSettingsStore';
import BoardWindow from './views/board/BoardWindow.vue';
import ToastStack from './views/corner/ToastStack.vue';
import ReminderWindow from './views/pages/ReminderWindow.vue';
import VideoModal from './views/corner/VideoModal.vue';
import LockScreen from './views/player/LockScreen.vue';
import SettingsWindow from './views/settings/SettingsWindow.vue';
import TodayWindow from './views/today/TodayWindow.vue';
import TrayPanel from './views/tray/TrayPanel.vue';

const props = defineProps<{
  /** 当前窗口标识；浏览器联调台为 `null`。 */
  label: WindowLabel | null;
}>();

const settings = useSettingsStore();
/** 当前窗口所需视图加载完成后再渲染内容，避免看板首次打开短暂读取到空快照。 */
const storesReady = ref(false);

/**
 * 已生效配色同步到本窗口。
 *
 * 设置中心保存或应用后，`appliedThemeMode` 会随设置视图广播到每个窗口；
 * 窗口打开时也会先取一次设置视图，因此重新打开的窗口沿用同一配色。
 */
watch(
  () => settings.state?.appliedThemeMode,
  (mode) => {
    if (mode) applyTheme(mode);
  },
  { immediate: true },
);

onMounted(async () => {
  await startStores(props.label ?? 'dev');
  storesReady.value = true;
});
</script>

<template>
  <DevStage v-if="!props.label && storesReady" />
  <template v-else-if="storesReady">
    <div class="window-root" :data-win-root="props.label">
      <SettingsWindow v-if="props.label === 'settings'" />
      <BoardWindow v-else-if="props.label === 'board'" />
      <TodayWindow v-else-if="props.label === 'today'" />
      <LockScreen v-else-if="props.label === 'lock'" />
      <ToastStack v-else-if="props.label === 'toast'" />
      <TrayPanel v-else-if="props.label === 'tray'" />
      <VideoModal v-else-if="props.label === 'video'" />
      <ReminderWindow v-else />
    </div>
    <ConfirmDialog v-if="props.label !== 'toast' && props.label !== 'tray' && props.label !== 'popup' && props.label !== 'prelock'" />
  </template>
</template>

<style>
/* 挂载点撑满窗口，桌面网格与锁屏才有整屏可用高度 */
#app {
  height: 100%;
}

.window-root {
  height: 100%;
}
</style>
