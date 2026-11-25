<script setup lang="ts">
/**
 * 提醒清单：左侧一列，显示图标、名称、类型与节奏、启用圆点。
 *
 * 只渲染视图里的 `ReminderView` 并由点击发出选中/开关事件，不判断任何规则；
 * 节奏文案与类型文案都由 Mock 算好。
 */
import type { ReminderView } from '../../api/types';
import AppIcon from '../../components/AppIcon.vue';

defineProps<{
  /** 全部提醒，顺序即展示顺序。 */
  reminders: ReminderView[];
  /** 当前选中的提醒 id。 */
  selectedId: string;
}>();

const emit = defineEmits<{
  /** 点一行切换选中。 */
  select: [id: string];
}>();
</script>

<template>
  <div id="rem-list" class="rem-list">
    <div
      v-for="reminder in reminders"
      :key="reminder.id"
      class="rem-item"
      role="button"
      tabindex="0"
      data-act="rem-select"
      :data-id="reminder.id"
      :aria-current="selectedId === reminder.id"
      @click="emit('select', reminder.id)"
      @keydown.enter.prevent="emit('select', reminder.id)"
      @keydown.space.prevent="emit('select', reminder.id)"
    >
      <span class="rem-ic">
        <AppIcon :name="reminder.kind === 'lock' ? 'lock' : 'bell'" :size="15" />
      </span>
      <span>
        <strong>{{ reminder.name }}</strong>
        <span class="rem-meta">{{ reminder.kindLabel }} · {{ reminder.scheduleText }}</span>
      </span>
      <span
        class="rem-state"
        :data-on="String(reminder.enabled)"
        :title="reminder.enabled ? '已启用' : '已关闭'"
      />
    </div>
  </div>
</template>
