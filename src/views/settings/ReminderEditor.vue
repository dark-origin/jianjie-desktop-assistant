<script setup lang="ts">
/**
 * 提醒编辑器外壳：名称行与启用开关、时间与弹出内容、提醒内容、底部预览按钮。
 *
 * 组件只把控件取值转发给父级命令，名称、换算后的数字、计数与节奏全部来自视图；
 * 具体设置行分别在 `ReminderScheduleFields` 与 `ReminderContentPanel` 里。
 */
import { computed } from 'vue';

import type { NoiseItem, ReminderContentOption, ReminderMode, ReminderView } from '../../api/types';
import AppIcon from '../../components/AppIcon.vue';
import ReminderContentPanel from './ReminderContentPanel.vue';
import ReminderScheduleFields from './ReminderScheduleFields.vue';

const props = defineProps<{
  /** 当前编辑的提醒，字段已由 Mock 换算好显示值。 */
  reminder: ReminderView;
  /** 「背景图片」的可选项。 */
  backgrounds: ReminderContentOption[];
  /** 可选背景音乐声源，来自背景音乐管理页签。 */
  noiseItems: NoiseItem[];
  /** 默认背景音乐 id，用于标注「默认」选项落到哪一条。 */
  noiseDefaultId: string;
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

/** 下拉里「默认不播放」的哨兵值；空字符串会被 el-select 当成未选择而显示占位符。 */
const NOISE_NONE = 'none';

/** 背景音乐下拉的当前取值：关开关即「默认不播放」，特殊值与声源 id 直读。 */
const noiseSelect = computed(() => {
  const reminder = props.reminder;
  // 后端把「默认不播放」存成关开关 + `default`，两种形态都归到哨兵值。
  if (!reminder.noiseEnabled || !reminder.noiseId || reminder.noiseId === 'default') {
    return NOISE_NONE;
  }
  return reminder.noiseId;
});

/**
 * 背景音乐下拉的选项：按来源分组显示。
 *
 * 空值就是「默认不播放」，不另设「请选择」；固定音频直接列出名称（含默认那条）；
 * 随机播放与默认跟随归到同一组，避免用户误以为选不到具体声源。
 */
const noiseOptions = computed<{ label: string; options: { value: string; label: string }[] }[]>(() => {
  const fixed = props.noiseItems.map((item) => ({
    value: item.id,
    label: item.id === props.noiseDefaultId ? `${item.name}（默认）` : item.name,
  }));
  const groups = [
    {
      label: '播放方式',
      options: [
        { value: NOISE_NONE, label: '默认不播放' },
        { value: 'random-noise', label: '随机播放' },
      ],
    },
  ];
  if (fixed.length) {
    groups.push({ label: '固定音频', options: fixed });
  }
  return groups;
});

/** 把下拉取值交回后端：哨兵值对应「默认不播放」。 */
function onNoisePick(value: string): void {
  emit('field', 'noiseId', value === NOISE_NONE ? 'default' : value);
}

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
      :backgrounds="backgrounds"
      @field="(field: string, value: unknown) => emit('field', field, value)"
      @mode="(mode: ReminderMode) => emit('mode', mode)"
      @time-add="emit('time-add')"
      @time-del="(index: number) => emit('time-del', index)"
      @time="(index: number, value: string) => emit('time', index, value)"
    />
    <div class="set-row">
      <div class="set-label"><span>背景音乐</span><p>休息时播放的背景声，音量随锁屏音量</p></div>
      <div class="set-control">
        <el-select
          :model-value="noiseSelect"
          style="min-width: 180px"
          data-act="rem-field"
          :data-id="reminder.id"
          data-field="noiseId"
          aria-label="背景音乐"
          @change="(value: string) => onNoisePick(value)"
        >
          <el-option-group
            v-for="group in noiseOptions"
            :key="group.label"
            :label="group.label"
          >
            <el-option
              v-for="option in group.options"
              :key="`${group.label}-${option.value}`"
              :value="option.value"
              :label="option.label"
            />
          </el-option-group>
          <el-option v-if="!noiseItems.length" value="default" label="尚未添加音频" disabled />
        </el-select>
      </div>
    </div>
    <ReminderContentPanel
      :reminder="reminder"
      @field="(field: string, value: unknown) => emit('field', field, value)"
    />

    <div class="rem-actions">
      <template v-if="isLock">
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
