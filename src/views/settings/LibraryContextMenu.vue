<script setup lang="ts">
/**
 * 内容卡片的右键操作菜单：重命名、详情信息与删除。
 *
 * 重命名只发出请求，由父组件打开独立的重命名弹窗；菜单定位由父组件传入视口坐标。
 */
import { computed } from 'vue';

const emit = defineEmits<{
  /** 请求打开重命名弹窗。 */
  rename: [];
  /** 打开详情信息弹窗。 */
  detail: [];
  /** 删除条目。 */
  delete: [];
}>();

const props = defineProps<{
  /** 菜单出现的视口横坐标。 */
  x: number;
  /** 菜单出现的视口纵坐标。 */
  y: number;
}>();

/** 菜单定位样式，简单防溢出：靠近右/下边缘时往回收。 */
const style = computed(() => ({
  left: `${Math.min(props.x, window.innerWidth - 150)}px`,
  top: `${Math.min(props.y, window.innerHeight - 140)}px`,
}));
</script>

<template>
  <div class="lib-ctx" :style="style" role="menu" aria-label="内容操作">
    <button type="button" class="lib-ctx-item" role="menuitem" @click="emit('rename')">重命名</button>
    <button type="button" class="lib-ctx-item" role="menuitem" @click="emit('detail')">详情信息</button>
    <button type="button" class="lib-ctx-item lib-ctx-danger" role="menuitem" @click="emit('delete')">删除</button>
  </div>
</template>

<style>
.lib-ctx {
  position: fixed;
  z-index: 900;
  min-width: 132px;
  background: var(--panel, #fff);
  border: 1px solid var(--border, #ddd);
  border-radius: 8px;
  box-shadow: 0 6px 24px rgb(0 0 0 / 18%);
  padding: 4px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.lib-ctx-item {
  border: 0;
  background: none;
  text-align: left;
  font: inherit;
  font-size: 12.5px;
  padding: 6px 10px;
  border-radius: 6px;
  cursor: pointer;
  color: inherit;
}

.lib-ctx-item:hover {
  background: var(--accent-soft, #eef);
}

.lib-ctx-danger:hover {
  background: var(--danger-soft, #fee);
  color: var(--danger-text, #c33);
}
</style>
