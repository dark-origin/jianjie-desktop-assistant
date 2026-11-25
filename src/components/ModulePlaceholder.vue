<script setup lang="ts">
/**
 * 模块占位：只显示模块名与一句说明，供骨架阶段的各视图复用。
 *
 * @param title 模块中文名。
 * @param note 可选说明，缺省时使用统一的占位文案。
 */
defineProps<{
  title: string;
  note?: string;
}>();
</script>

<template>
  <section class="module-placeholder">
    <h1 class="module-placeholder__title">{{ title }}</h1>
    <p class="module-placeholder__note">{{ note ?? '骨架占位，业务待实现。' }}</p>
  </section>
</template>

<style scoped>
.module-placeholder {
  padding: calc(var(--jj-space-unit) * 8);
}

.module-placeholder__title {
  margin: 0 0 calc(var(--jj-space-unit) * 2);
  font-size: 22px;
  font-weight: 600;
}

.module-placeholder__note {
  margin: 0;
  color: var(--jj-color-text-muted);
}
</style>
