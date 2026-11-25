<script setup lang="ts">
/**
 * 背景管理页签：内容库背景图列表与详情。
 *
 * 与视频页签共用 `LibraryPanel`，差异只在页签参数与 Mock 下发的文案。
 */
import LibraryPanel from './LibraryPanel.vue';
</script>

<template>
  <section class="panel lib-panel">
    <LibraryPanel kind="image" />
  </section>
</template>
