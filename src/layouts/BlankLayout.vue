<script setup lang="ts">
/**
 * 浮层容器：整屏提醒页、健康锁屏与角落卡都挂在这里。
 *
 * 容器自身不接收指针事件（透明铺满整屏也不挡住桌面），每个子浮层在自己的
 * 根节点恢复接收，与原型 `figure#page-scene` 的透明底行为一致。
 */
</script>

<template>
  <div class="blank-layout">
    <slot />
  </div>
</template>

<style scoped>
.blank-layout {
  position: fixed;
  inset: 0;
  pointer-events: none;
}

.blank-layout :slotted(*) {
  pointer-events: auto;
}
</style>
