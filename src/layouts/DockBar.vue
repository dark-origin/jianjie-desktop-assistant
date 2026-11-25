<script setup lang="ts">
/**
 * 任务栏外壳：下方固定任务栏，上方承载主界面内容。
 *
 * 骨架阶段只有结构与占位文字；任务栏按钮、窗口高亮、时钟与暂停胶囊
 * 都等 Rust 侧窗口状态就绪后再补。
 */
</script>

<template>
  <div class="dock-layout">
    <main class="dock-layout__body">
      <router-view />
    </main>
    <footer class="dock-layout__bar">任务栏占位</footer>
  </div>
</template>

<style scoped>
.dock-layout {
  display: flex;
  flex-direction: column;
  height: 100%;
}

.dock-layout__body {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

.dock-layout__bar {
  flex: none;
  padding: calc(var(--jj-space-unit) * 3) calc(var(--jj-space-unit) * 4);
  border-top: 1px solid var(--jj-color-border);
  background: var(--jj-color-surface);
  color: var(--jj-color-text-muted);
  font-size: 13px;
}
</style>
