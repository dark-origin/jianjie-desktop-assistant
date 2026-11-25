<script setup lang="ts">
/**
 * 视频管理页签：内容库视频列表与详情。
 *
 * 页面结构、搜索、卡片与详情全部由 `LibraryPanel` 完成；本文件只把页签声明成
 * `.panel.lib-panel`，保证与原型截图同名的卡片外壳一致。
 */
import LibraryPanel from './LibraryPanel.vue';
</script>

<template>
  <section class="panel lib-panel">
    <LibraryPanel kind="video" />
  </section>
</template>
