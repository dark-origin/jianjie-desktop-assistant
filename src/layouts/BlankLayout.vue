<script setup lang="ts">
/**
 * 空白外壳：供全屏提醒页面与健康锁屏使用，不渲染任务栏。
 */
</script>

<template>
  <div class="blank-layout">
    <router-view />
  </div>
</template>

<style scoped>
.blank-layout {
  height: 100%;
}
</style>
