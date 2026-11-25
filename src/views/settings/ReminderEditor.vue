<script setup lang="ts">
/**
 * 提醒编辑器外壳：名称行与启用开关、时间与弹出内容、提醒内容、底部预览按钮。
 *
 * 组件只把控件取值转发给父级命令，名称、换算后的数字、计数与节奏全部来自视图；
 * 具体设置行分别在 `ReminderScheduleFields` 与 `ReminderContentPanel` 里。
 */
import { computed } from 'vue';

import type { ReminderContentOption, ReminderMode, ReminderView } from '../../api/types';
import AppIcon from '../../components/AppIcon.vue';
import ReminderContentPanel from './ReminderContentPanel.vue';
import ReminderScheduleFields from './ReminderScheduleFields.vue';

const props = defineProps<{
  /** 当前编辑的提醒，字段已由 Mock 换算好显示值。 */
  reminder: ReminderView;
  /** 「弹出内容 · 视频」的可选项。 */
  videos: ReminderContentOption[];
  /** 「弹出内容 · 背景」的可选项。 */
  backgrounds: ReminderContentOption[];
}>();

const emit = defineEmits<{
  /** 改一个普通字段。 */
  field: [field: string, value: unknown];
  /** 切换提醒方式。 */
  mode: [mode: ReminderMode];
  /** 添加一组时间点。 */
  'time-add': [];
  /** 删除一组时间点。 */
  'time-del': [index: number];
  /** 改某一组时间点。 */
  time: [index: number, value: string];
  /** 在光标处插入 `{remaining}`。 */
  variable: [caret: number];
  /** 打开当前提醒对应的预览页面。 */
  preview: [];
  /** 进入 60 秒锁屏预览。 */
  'lock-preview': [];
  /** 删除当前提醒。 */
  delete: [];
  /** 切换启用开关。 */
  toggle: [];
}>();

/** 是否为锁屏型提醒，决定底部预览按钮。 */
const isLock = computed(() => props.reminder.kind === 'lock');

/** 读取名称输入框的文本并交给命令。 */
function onName(event: Event): void {
  emit('field', 'name', (event.target as HTMLInputElement).value);
}
</script>

<template>
  <div id="rem-edit" class="rem-edit">
    <div class="rem-head">
      <span class="type-badge">{{ reminder.kindLabel }}提醒</span>
      <input
        class="input"
        type="text"
        :value="reminder.name"
        data-act="rem-field"
        :data-id="reminder.id"
        data-field="name"
        aria-label="提醒名称"
        @input="onName"
      >
      <el-switch
        :model-value="reminder.enabled"
        data-act="rem-on"
        :data-id="reminder.id"
        :aria-label="`启用${reminder.name}`"
        @change="emit('toggle')"
      />
      <button
        type="button"
        class="icon-btn"
        data-act="rem-del"
        :data-id="reminder.id"
        :aria-label="`删除${reminder.name}`"
        @click="emit('delete')"
      >
        <AppIcon name="trash" :size="14" />
      </button>
    </div>

    <ReminderScheduleFields
      :reminder="reminder"
      :videos="videos"
      :backgrounds="backgrounds"
      @field="(field: string, value: unknown) => emit('field', field, value)"
      @mode="(mode: ReminderMode) => emit('mode', mode)"
      @time-add="emit('time-add')"
      @time-del="(index: number) => emit('time-del', index)"
      @time="(index: number, value: string) => emit('time', index, value)"
    />
    <ReminderContentPanel
      :reminder="reminder"
      @field="(field: string, value: unknown) => emit('field', field, value)"
      @variable="(caret: number) => emit('variable', caret)"
    />

    <div class="rem-actions">
      <template v-if="isLock">
        <button type="button" class="btn btn-ghost btn-sm" data-act="rem-preview" :data-id="reminder.id" @click="emit('preview')">
          <AppIcon name="play" :size="12" /> 预览预提醒
        </button>
        <button type="button" class="btn btn-ghost btn-sm" data-act="rem-lock-preview" :data-id="reminder.id" @click="emit('lock-preview')">
          <AppIcon name="lock" :size="12" /> 预览锁屏（60 秒）
        </button>
      </template>
      <button v-else type="button" class="btn btn-ghost btn-sm" data-act="rem-preview" :data-id="reminder.id" @click="emit('preview')">
        <AppIcon name="play" :size="12" /> 预览弹窗
      </button>
      <span class="hint">保存后提醒引擎按新规则重新计时</span>
    </div>
  </div>
</template>

<style src="../../styles/modules/03-reminders.css"></style>
