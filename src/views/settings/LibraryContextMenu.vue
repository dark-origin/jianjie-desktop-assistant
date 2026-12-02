<script setup lang="ts">
/**
 * 内容卡片的右键操作菜单：重命名、详情信息与删除。
 *
 * 重命名先在行内输入框里确认，确认后把新名字交给父组件（Rust 会同步
 * 重命名物理文件）；菜单定位由父组件传入视口坐标。
 */
import { nextTick, ref } from 'vue';

const emit = defineEmits<{
  /** 确认重命名，携带清洗后的新名字。 */
  rename: [value: string];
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

/** 是否处于重命名输入状态。 */
const renaming = ref(false);
/** 重命名输入框内容。 */
const draft = ref('');
/** 输入框 DOM 引用，进入编辑后聚焦。 */
const inputEl = ref<HTMLInputElement | null>(null);

/** 菜单定位样式，简单防溢出：靠近右/下边缘时往回收。 */
const style = ref({
  left: `${Math.min(props.x, window.innerWidth - 150)}px`,
  top: `${Math.min(props.y, window.innerHeight - 140)}px`,
});

/** 进入重命名输入。 */
function startRename(): void {
  renaming.value = true;
  void nextTick(() => inputEl.value?.focus());
}

/**
 * 确认重命名。
 *
 * @param event 提交事件
 */
function submitRename(event?: Event): void {
  event?.preventDefault();
  const value = draft.value.trim();
  if (!value) return;
  emit('rename', value);
}

</script>

<template>
  <div ref="rootEl" class="lib-ctx" :style="style" role="menu" aria-label="内容操作">
    <template v-if="!renaming">
      <button type="button" class="lib-ctx-item" role="menuitem" @click="startRename">重命名</button>
      <button type="button" class="lib-ctx-item" role="menuitem" @click="emit('detail')">详情信息</button>
      <button type="button" class="lib-ctx-item lib-ctx-danger" role="menuitem" @click="emit('delete')">删除</button>
    </template>
    <form v-else class="lib-ctx-form" @submit="submitRename">
      <input
        ref="inputEl"
        v-model="draft"
        class="input"
        type="text"
        placeholder="输入新名称"
        aria-label="新名称"
        @keydown.esc="renaming = false"
      />
      <button type="submit" class="btn btn-primary btn-sm">确定</button>
    </form>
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

.lib-ctx-form {
  display: flex;
  gap: 6px;
  padding: 4px;
}

.lib-ctx-form .input {
  min-width: 120px;
}
</style>
