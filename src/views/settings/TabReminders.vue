<script setup lang="ts">
/**
 * 提醒管理页签：左侧提醒清单 + 右侧选中项的编辑器 + 底部两个新增按钮。
 *
 * 页面只做四件事：渲染 `RemindersView`、把用户动作转成 `reminders` 命令、删除前按
 *  `canDeleteSelected` 弹确认框、把背景音乐声源列表交给编辑器。
 * 所有文案、默认值、上下限与脏标记都由 Mock 负责。
 */
import { computed, onBeforeUnmount, onMounted } from 'vue';

import type { Unsubscribe } from '../../api/events';
import { POSITION_LABELS } from '../../api/contract';
import type { PopupPosition, ReminderKind, ReminderMode } from '../../api/types';
import { useConfirm } from '../../composables/useConfirm';
import { useNoiseStore } from '../../stores/useNoiseStore';
import { useRemindersStore } from '../../stores/useRemindersStore';
import { useSettingsStore } from '../../stores/useSettingsStore';
import ReminderEditor from './ReminderEditor.vue';
import ReminderList from './ReminderList.vue';

const reminders = useRemindersStore();
const settings = useSettingsStore();
const noise = useNoiseStore();
const { confirm } = useConfirm();

/** 弹窗位置选项顺序，与全局设置里的下拉一致。 */
const POSITIONS: readonly PopupPosition[] = ['bottomRight', 'bottomLeft', 'topRight', 'topLeft', 'center'];

/** 全局默认弹窗位置；设置视图未加载时按右下角显示。 */
const globalPosition = computed<PopupPosition>(() => settings.state?.config.position ?? 'bottomRight');

/** 写全局默认弹窗位置。 */
function setGlobalPosition(value: string): void {
  void settings.dispatch('value', { key: 'position', value });
}

/** 背景音乐视图；编辑器只用到声源列表与默认 id。 */
const noiseView = computed(() => noise.state);
/** 背景音乐变更事件的取消订阅函数。 */
let unsubNoise: Unsubscribe | null = null;

/** 提醒管理视图；未加载时为 `null`。 */
const view = computed(() => reminders.state);
/** 当前选中的提醒。 */
const selected = computed(
  () => view.value?.reminders.find((item) => item.id === view.value?.selectedId) ?? null,
);

/**
 * 执行一个提醒命令。
 *
 * @param name 命令 id
 * @param args 命令入参
 */
function run(name: string, args: Record<string, unknown> = {}): void {
  void reminders.dispatch(name, args);
}

/** 切换选中的提醒。 */
function select(id: string): void {
  run('rem-select', { id });
}

/** 切换启用开关。 */
function toggle(): void {
  if (selected.value) run('rem-on', { id: selected.value.id });
}

/** 新增一条指定类型的提醒。 */
function add(kind: ReminderKind): void {
  run('rem-add', { kind });
}

/** 删除当前提醒：仅剩一条时由命令给出提示，不会真的删除。 */
async function remove(): Promise<void> {
  const reminder = selected.value;
  if (!reminder) return;
  if (view.value?.canDeleteSelected !== true) {
    run('rem-del', { id: reminder.id });
    return;
  }
  const ok = await confirm({
    title: '删除提醒',
    body: `“${reminder.name}” 将不再触发，操作不可撤销。`,
    okLabel: '删除',
    danger: true,
  });
  if (ok) run('rem-del', { id: reminder.id });
}

/** 改一个字段。 */
function writeField(field: string, value: unknown): void {
  if (selected.value) run('rem-field', { id: selected.value.id, field, value });
}

/** 切换提醒方式。 */
function setMode(mode: ReminderMode): void {
  if (selected.value) run('rem-seg', { id: selected.value.id, value: mode });
}

/** 加一组时间点。 */
function addTime(): void {
  if (selected.value) run('rem-time-add', { id: selected.value.id });
}

/** 删一组时间点。 */
function removeTime(index: number): void {
  if (selected.value) run('rem-time-del', { id: selected.value.id, index });
}

/** 改一组时间点。 */
function writeTime(index: number, value: string): void {
  if (selected.value) run('rem-time', { id: selected.value.id, index, value });
}

/** 预览当前提醒对应的页面。 */
function preview(): void {
  if (selected.value) run('rem-preview', { id: selected.value.id });
}

/** 进入 60 秒锁屏预览。 */
function previewLock(): void {
  if (selected.value) run('rem-lock-preview', { id: selected.value.id });
}

onMounted(async () => {
  if (!noise.state) await noise.load();
  unsubNoise = await noise.onEvent();
});

onBeforeUnmount(() => {
  unsubNoise?.();
  unsubNoise = null;
});
</script>

<template>
  <div v-if="view">
    <section class="panel panel-reminders">
      <h2 class="panel-title">默认位置</h2>
      <div class="set-row">
        <div class="set-label"><span>默认弹窗位置</span><p>每条弹窗提醒可以自己选位置；没单独选时用这里的默认值</p></div>
        <div class="set-control">
          <el-select
            :model-value="globalPosition"
            data-act="value"
            data-key="position"
            aria-label="默认弹窗位置"
            @change="(value: string) => setGlobalPosition(value)"
          >
            <el-option v-for="pos in POSITIONS" :key="pos" :value="pos" :label="POSITION_LABELS[pos]" />
          </el-select>
        </div>
      </div>
      <div class="rem">
        <div class="rem-left">
          <div class="rem-add-row">
            <button type="button" class="btn btn-ghost btn-sm" data-act="rem-add" data-kind="popup" @click="add('popup')">
              + 新增弹窗提醒
            </button>
            <button type="button" class="btn btn-ghost btn-sm" data-act="rem-add" data-kind="lock" @click="add('lock')">
              + 新增锁屏提醒
            </button>
          </div>
          <ReminderList :reminders="view.reminders" :selected-id="view.selectedId" @select="select" />
        </div>
        <ReminderEditor
          v-if="selected"
          :reminder="selected"
          :backgrounds="view.backgrounds"
          :noise-items="noiseView?.items ?? []"
          :noise-default-id="noiseView?.defaultId ?? ''"
          @field="writeField"
          @mode="setMode"
          @time-add="addTime"
          @time-del="removeTime"
          @time="writeTime"
          @preview="preview"
          @lock-preview="previewLock"
          @delete="remove"
          @toggle="toggle"
        />
      </div>
    </section>
  </div>
</template>
