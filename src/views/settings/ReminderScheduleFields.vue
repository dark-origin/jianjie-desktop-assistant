<script setup lang="ts">
/**
 * 提醒的时间与弹出内容设置行：提醒方式、间隔/定时、提前时间、视频或弹出时长、背景图。
 *
 * 控件只负责把取值发给父级命令；数字已由 Mock 按当前单位换算，节奏与可选内容也来自视图。
 */
import { computed } from 'vue';

import {
  RANDOM_CONTENT,
  type DurationUnit,
  type ReminderContentOption,
  type PopupPosition,
  type ReminderMode,
  type ReminderView,
} from '../../api/types';
import { POSITION_LABELS } from '../../api/contract';
import AppIcon from '../../components/AppIcon.vue';

const props = defineProps<{
  /** 当前编辑的提醒。 */
  reminder: ReminderView;
  /** 「背景图片」的可选项。 */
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
}>();

/** 间隔与锁屏时长可选单位：需求要求提醒间隔只到分钟，不允许「秒」。 */
const GAP_UNITS: readonly { value: DurationUnit; label: string }[] = [
  { value: 'min', label: '分钟' },
  { value: 'hour', label: '小时' },
];

/** 弹出时长单位：这个字段本身就是秒级语义，保留「秒」。 */
const POSITIONS: readonly PopupPosition[] = ['bottomRight', 'bottomLeft', 'topRight', 'topLeft', 'center'];

/** 弹窗位置取值：空串表示跟随全局设置。 */
const POSITION_FOLLOW = '';

const POPUP_UNITS: readonly { value: DurationUnit; label: string }[] = [
  { value: 'sec', label: '秒' },
  { value: 'min', label: '分钟' },
  { value: 'hour', label: '小时' },
];


/** 是否为锁屏型提醒。 */
const isLock = computed(() => props.reminder.kind === 'lock');
/** 弹窗时长按当前单位换算后的显示值；0 表示不自动收起。 */
const popupHoldDisplay = computed(() => {
  const seconds = props.reminder.popupHold ?? 0;
  const unit = props.reminder.popupHoldUnit ?? 'min';
  const value = unit === 'hour' ? seconds / 3600 : unit === 'min' ? seconds / 60 : seconds;
  return Math.round(value * 100) / 100;
});
/** 背景图下拉的当前取值。 */
const backgroundValue = computed(() => props.reminder.contentBg || RANDOM_CONTENT);

/** 输入框失焦或回车后写入数字字段。 */
function onNumber(field: 'gap' | 'lockDuration' | 'popupHold', value: number | undefined): void {
  if (typeof value === 'number') emit('field', field, value);
}

/** 切换显示单位。 */
function onUnit(field: 'gapUnit', value: string): void {
  emit('field', field, value);
}
</script>

<template>
  <div class="set-row">
    <div class="set-label"><span>提醒方式</span><p>按固定间隔反复，或每天定时触发</p></div>
    <div class="set-control">
      <div class="seg" role="group" aria-label="提醒方式">
        <button
          type="button"
          data-act="rem-seg"
          :data-id="reminder.id"
          data-field="mode"
          data-value="interval"
          :aria-pressed="reminder.mode === 'interval'"
          @click="emit('mode', 'interval')"
        >
          间隔提醒
        </button>
        <button
          type="button"
          data-act="rem-seg"
          :data-id="reminder.id"
          data-field="mode"
          data-value="fixed"
          :aria-pressed="reminder.mode === 'fixed'"
          @click="emit('mode', 'fixed')"
        >
          定时提醒
        </button>
      </div>
    </div>
  </div>

  <template v-if="reminder.mode === 'interval'">
    <div class="set-row">
      <div class="set-label"><span>提醒间隔</span><p>在下面的时间段内，每隔多久提醒一次</p></div>
      <div class="set-control">
        <div class="unit-row">
          <el-input-number
            class="rem-duration"
            :model-value="reminder.gapDisplay"
            :min="0"
            :step="1"
            :controls="false"
            data-act="rem-field"
            :data-id="reminder.id"
            data-field="gap"
            aria-label="提醒间隔"
            @change="(value: number | undefined) => onNumber('gap', value)"
          />
          <el-select
            class="unit-select"
            :model-value="reminder.gapUnit ?? 'min'"
            data-act="rem-field"
            :data-id="reminder.id"
            data-field="gapUnit"
            aria-label="提醒间隔的单位"
            @change="(value: string) => onUnit('gapUnit', value)"
          >
            <el-option v-for="unit in GAP_UNITS" :key="unit.value" :value="unit.value" :label="unit.label" />
          </el-select>
        </div>
      </div>
    </div>
    <div class="set-row">
      <div class="set-label"><span>生效时段</span><p>只在开始到结束之间提醒，时间段外不触发</p></div>
      <div class="set-control">
        <div class="time-list time-inline">
          <el-time-select
            class="rem-time"
            :model-value="reminder.from || '09:00'"
            start="00:00"
            step="00:15"
            end="23:45"
            data-act="rem-field"
            :data-id="reminder.id"
            data-field="from"
            aria-label="生效开始时间"
            @change="(value: string) => emit('field', 'from', value)"
          />
          <span class="hint">至</span>
          <el-time-select
            class="rem-time"
            :model-value="reminder.to || '18:00'"
            start="00:00"
            step="00:15"
            end="23:45"
            data-act="rem-field"
            :data-id="reminder.id"
            data-field="to"
            aria-label="生效结束时间"
            @change="(value: string) => emit('field', 'to', value)"
          />
        </div>
      </div>
    </div>
  </template>

  <div v-else class="time-block">
    <div class="time-block-head">
      <span class="sec-title">定时提醒</span>
      <div class="grow" />
      <button type="button" class="btn btn-ghost btn-sm" data-act="rem-time-add" :data-id="reminder.id" @click="emit('time-add')">
        <AppIcon name="plus" :size="12" /> 添加时间
      </button>
    </div>
    <div class="time-grid">
      <div v-for="(time, index) in reminder.times" :key="index" class="time-row">
        <el-time-select
          class="rem-time"
          :model-value="time"
          start="00:00"
          step="00:15"
          end="23:45"
          data-act="rem-time"
          :data-id="reminder.id"
          :data-index="index"
          :aria-label="`第 ${index + 1} 组时间`"
          @change="(value: string) => emit('time', index, value)"
        />
        <button
          type="button"
          class="icon-btn"
          data-act="rem-time-del"
          :data-id="reminder.id"
          :data-index="index"
          :aria-label="`删除这组时间`"
          @click="emit('time-del', index)"
        >
          <AppIcon name="close" :size="12" />
        </button>
      </div>
      <p v-if="!reminder.times.length" class="hint">还没有时间点，先添加一组。</p>
    </div>
    <p class="hint">可以添加多组时间，按顺序依次触发。</p>
  </div>

  <div v-if="isLock" class="set-row">
    <div class="set-label"><span>锁屏时长</span><p>这条提醒进入锁屏后持续多少分钟，0 表示跟随锁屏设置里的默认时长</p></div>
    <div class="set-control">
      <div class="unit-row">
        <el-input-number
          class="rem-duration"
          :model-value="reminder.lockDuration"
          :min="0"
          :step="1"
          :controls="false"
          data-act="rem-field"
          :data-id="reminder.id"
          data-field="lockDuration"
          aria-label="锁屏时长"
          @change="(value: number | undefined) => onNumber('lockDuration', value)"
        />
        <el-select
          class="unit-select"
          :model-value="reminder.lockDurationUnit ?? 'min'"
          data-act="rem-field"
          :data-id="reminder.id"
          data-field="lockDurationUnit"
          aria-label="锁屏时长的单位"
          @change="(value: string) => emit('field', 'lockDurationUnit', value)"
        >
          <el-option v-for="unit in GAP_UNITS" :key="unit.value" :value="unit.value" :label="unit.label" />
        </el-select>
      </div>
    </div>
  </div>

  <div class="set-row">
    <div class="set-label">
      <span v-if="!isLock">弹出时长</span>
      <p v-if="!isLock">弹窗停留多久后自动收起</p>
    </div>
    <div v-if="!isLock" class="set-control">
      <div class="unit-row">
        <el-input-number
          class="rem-duration"
          :model-value="popupHoldDisplay"
          :min="0"
          :step="1"
          :controls="false"
          data-act="rem-field"
          :data-id="reminder.id"
          data-field="popupHold"
          aria-label="弹出时长"
          @change="(value: number | undefined) => onNumber('popupHold', value)"
        />
        <el-select
          class="unit-select"
          :model-value="reminder.popupHoldUnit ?? 'min'"
          data-act="rem-field"
          :data-id="reminder.id"
          data-field="popupHoldUnit"
          aria-label="弹出时长的单位"
          @change="(value: string) => emit('field', 'popupHoldUnit', value)"
        >
          <el-option v-for="unit in POPUP_UNITS" :key="unit.value" :value="unit.value" :label="unit.label" />
        </el-select>
      </div>
    </div>
  </div>

  <div v-if="!isLock" class="set-row">
    <div class="set-label"><span>弹窗位置</span><p>只影响这条提醒；选「跟随全局」时用设置里的位置</p></div>
    <div class="set-control">
      <el-select
        class="unit-select"
        :model-value="reminder.position ?? POSITION_FOLLOW"
        data-act="rem-field"
        :data-id="reminder.id"
        data-field="position"
        aria-label="弹窗位置"
        @change="(value: string) => emit('field', 'position', value)"
      >
        <el-option :value="POSITION_FOLLOW" label="跟随全局设置" />
        <el-option v-for="pos in POSITIONS" :key="pos" :value="pos" :label="POSITION_LABELS[pos]" />
      </el-select>
    </div>
  </div>

  <div class="set-row">
    <div class="set-label"><span>背景图片</span><p>作为锁屏与弹窗背后的整屏底图</p></div>
    <div class="set-control">
      <el-select
        :model-value="backgroundValue"
        data-act="rem-field"
        :data-id="reminder.id"
        data-field="contentBg"
        aria-label="背景图"
        @change="(value: string) => emit('field', 'contentBg', value)"
      >
        <el-option :value="RANDOM_CONTENT" label="随机轮换" />
        <el-option v-for="image in backgrounds" :key="image.id" :value="image.id" :label="image.title" />
      </el-select>
    </div>
  </div>
</template>
