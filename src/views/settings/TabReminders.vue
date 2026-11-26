<script setup lang="ts">
/**
 * 提醒管理页签：左侧提醒清单 + 右侧选中项的编辑器 + 底部两个新增按钮。
 *
 * 页面只做四件事：渲染 `RemindersView`、把用户动作转成 `reminders` 命令、删除前按
 *  `canDeleteSelected` 弹确认框、把白噪音声源列表交给编辑器。
 * 所有文案、默认值、上下限与脏标记都由 Mock 负责。
 */
import { computed, onBeforeUnmount, onMounted } from 'vue';

import type { Unsubscribe } from '../../api/events';
import type { ReminderKind, ReminderMode } from '../../api/types';
import { useConfirm } from '../../composables/useConfirm';
import { useNoiseStore } from '../../stores/useNoiseStore';
import { useRemindersStore } from '../../stores/useRemindersStore';
import ReminderEditor from './ReminderEditor.vue';
import ReminderList from './ReminderList.vue';

const reminders = useRemindersStore();
const noise = useNoiseStore();
const { confirm } = useConfirm();

/** 白噪音视图；编辑器只用到声源列表与默认 id。 */
const noiseView = computed(() => noise.state);
/** 白噪音变更事件的取消订阅函数。 */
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

/** 在光标处插入剩余时间。 */
function insertVariable(caret: number): void {
  if (selected.value) run('rem-var', { id: selected.value.id, caret });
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
      <h2 class="panel-title">提醒项目</h2>
      <p class="hint panel-lead">
        弹窗与锁屏共用这一套配置：间隔提醒（含生效时段）、定时提醒、提醒内容与弹出内容都从这里管理。锁屏会同时显示背景图和视频，选定「不显示视频」则只用背景图；弹出内容默认在内容库里随机轮换。
      </p>
      <div class="rem">
        <ReminderList :reminders="view.reminders" :selected-id="view.selectedId" @select="select" />
        <ReminderEditor
          v-if="selected"
          :reminder="selected"
          :videos="view.videos"
          :backgrounds="view.backgrounds"
          :noise-items="noiseView?.items ?? []"
          :noise-default-id="noiseView?.defaultId ?? ''"
          @field="writeField"
          @mode="setMode"
          @time-add="addTime"
          @time-del="removeTime"
          @time="writeTime"
          @variable="insertVariable"
          @preview="preview"
          @lock-preview="previewLock"
          @delete="remove"
          @toggle="toggle"
        />
      </div>
      <div class="panel-foot">
        <button type="button" class="btn btn-ghost btn-sm" data-act="rem-add" data-kind="popup" @click="add('popup')">
          + 新增弹窗提醒
        </button>
        <button type="button" class="btn btn-ghost btn-sm" data-act="rem-add" data-kind="lock" @click="add('lock')">
          + 新增锁屏提醒
        </button>
      </div>
    </section>
  </div>
</template>
