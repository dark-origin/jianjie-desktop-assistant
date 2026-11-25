<script setup lang="ts">
/**
 * 退出卡片：退出态下桌面与任务栏整体隐去，只剩这张卡片与「重新启动简颉」。
 *
 * 页面文案与原型 964–969 行一致；是否显示只看外壳视图的 `appQuit`。
 */
import { computed } from 'vue';

import { useShellStore } from '../../stores/useShellStore';

const shell = useShellStore();

/** 是否处于退出态。 */
const appQuit = computed(() => shell.state?.appQuit ?? false);

/** 点「重新启动简颉」：复位退出态并回到设置中心。 */
function restart(): void {
  void shell.dispatch('restart-app');
}
</script>

<template>
  <div class="quit-card" id="quit-card" v-show="appQuit">
    <span class="app-mark quit-mark" aria-hidden="true">简</span>
    <h2>简颉已在后台退出</h2>
    <p>托盘图标与全局热键已移除，提醒引擎停止运行。</p>
    <button type="button" class="btn btn-primary" data-act="restart-app" @click="restart">重新启动简颉</button>
  </div>
</template>

<style scoped>
/* 卡片在原型里由舞台网格居中；现在挂在根节点，改用固定定位居中 */
#quit-card {
  position: fixed;
  left: 50%;
  top: 50%;
  transform: translate(-50%, -50%);
  z-index: 500;
}

.quit-mark {
  width: 34px;
  height: 34px;
  border-radius: 10px;
  font-size: 17px;
  margin: 0 auto;
}
</style>
