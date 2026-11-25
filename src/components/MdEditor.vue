<script setup lang="ts">
/**
 * Markdown 编辑器：提示行 + 文本域，双向绑定文本。
 *
 * 结构与原型 lane 的 Markdown 视图一致（`.md-wrap` > `.md-hint` + `.md-editor`），
 * 供看板分组、模板、今日清单复用。
 */
const props = withDefaults(
  defineProps<{
    /** 当前文本，配合 `v-model` 使用。 */
    modelValue: string;
    /** 文本域前的说明文案。 */
    hint?: string;
    /** 文本域的无障碍名称，通常带上所在分组或清单名。 */
    ariaLabel?: string;
  }>(),
  {
    hint: '- 内容 或 - [ ] 内容 都算未完成，- [x] 表示已完成；缩进两格为下一级',
    ariaLabel: 'Markdown 清单',
  },
);

const emit = defineEmits<{
  /** 文本变化，配合 `v-model` 使用。 */
  'update:modelValue': [value: string];
}>();

/** 把输入框内容同步给父组件。 */
function onInput(event: Event): void {
  emit('update:modelValue', (event.target as HTMLTextAreaElement).value);
}
</script>

<template>
  <div class="md-wrap">
    <p class="md-hint">{{ props.hint }}</p>
    <textarea
      class="md-editor"
      :value="props.modelValue"
      :aria-label="props.ariaLabel"
      spellcheck="false"
      @input="onInput"
    ></textarea>
  </div>
</template>
