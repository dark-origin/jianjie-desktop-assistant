<script setup lang="ts">
/**
 * 设置中心界面（骨架占位）。
 */
import ModulePlaceholder from '../../components/ModulePlaceholder.vue';
import { MODULE_TITLES } from '../../config/app';
</script>

<template>
  <ModulePlaceholder :title="MODULE_TITLES.settings" note="左侧页签、常规设置、提醒管理、内容库与数据页占位。" />
</template>
