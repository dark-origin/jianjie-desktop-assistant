<script setup lang="ts">
/**
 * 模板列表：左栏逐条显示模板名、条目数与状态圆点，选中项带绿色边框。
 *
 * 列表只负责渲染与转发选择，条目数由视图里的条目数组长度得出。
 */
import type { Template } from '../../api/types';
import AppIcon from '../../components/AppIcon.vue';

defineProps<{
  /** 全部模板，按显示顺序给出。 */
  templates: Template[];
  /** 当前选中的模板 id。 */
  selectedId: string;
}>();

const emit = defineEmits<{
  /** 请求选中一个模板。 */
  select: [id: string];
}>();
</script>

<template>
  <div class="rem-list" id="tpl-list">
    <div
      v-for="template in templates"
      :key="template.id"
      class="rem-item"
      role="button"
      tabindex="0"
      data-act="tpl-select"
      :data-id="template.id"
      :aria-current="selectedId === template.id ? 'true' : 'false'"
      @click="emit('select', template.id)"
      @keydown.enter.prevent="emit('select', template.id)"
    >
      <span class="rem-ic"><AppIcon name="list" :size="15" /></span>
      <span>
        <strong>{{ template.name }}</strong>
        <span class="rem-meta">{{ template.items.length }} 条任务 · 可编辑清单</span>
      </span>
      <span class="rem-state" data-on="true" title="可用"></span>
    </div>
  </div>
</template>
