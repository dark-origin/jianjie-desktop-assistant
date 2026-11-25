<script setup lang="ts">
/**
 * 根组件：单窗口模拟桌面的装配点。
 *
 * 结构照搬原型的 body：桌面与任务栏（`DockBar`）、整屏浮层（`BlankLayout` 内的
 * 提醒页 / 锁屏 / 角落卡）、任务栏弹出菜单、退出卡片与应用级弹窗。
 * 组件顺序即叠放顺序，越往后层级越高。挂载时启动全部 store。
 */
import { onMounted } from 'vue';

import BlankLayout from './layouts/BlankLayout.vue';
import DockBar from './layouts/DockBar.vue';
import ConfirmDialog from './components/ConfirmDialog.vue';
import { startStores } from './stores/start';
import CornerLayer from './views/corner/CornerLayer.vue';
import PageScene from './views/pages/PageScene.vue';
import LockScreen from './views/player/LockScreen.vue';
import DockPreviewMenu from './views/shell/DockPreviewMenu.vue';
import QuitCard from './views/shell/QuitCard.vue';
import TrayMenu from './views/shell/TrayMenu.vue';

onMounted(() => {
  void startStores();
});
</script>

<template>
  <div class="app-root">
    <DockBar />
    <BlankLayout>
      <PageScene />
      <LockScreen />
      <CornerLayer />
    </BlankLayout>
    <TrayMenu />
    <DockPreviewMenu />
    <QuitCard />
    <ConfirmDialog />
  </div>
</template>

<style>
/* 挂载点需要撑满窗口，单窗口内的桌面网格才有一整屏可用高度 */
#app {
  height: 100%;
}

/* 单根容器：多根片段在 store 异步刷新时会触发 Vue 的 fragment 卸除分支，
 * 这里收成一个根节点，布局与层级顺序不变。 */
.app-root {
  height: 100%;
}
</style>
