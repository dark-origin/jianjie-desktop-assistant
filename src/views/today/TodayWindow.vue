<script setup lang="ts">
/**
 * 今日任务窗口。
 *
 * 结构与原型 `#win-tasks` 一致：日期与完成数、快速输入行、任务清单（卡片或
 * Markdown 两种写法）、底部说明与三个操作按钮。界面只渲染 store 里的
 * `TodayView` 并把操作交给 `today-*` 命令；任务计数、日期、层级提示等文案
 * 全部由 Mock 算好。
 */
import { computed, ref, watch } from 'vue';

import { MAX_QUICK_TASK_LEN } from '../../api/contract';
import type { TodayView } from '../../api/types';
import TaskDetailDialog from '../../components/TaskDetailDialog.vue';
import TaskList from '../../components/TaskList.vue';
import WinFrame from '../../components/WinFrame.vue';
import { confirm } from '../../composables/useConfirm';
import { useTaskDrag } from '../../composables/useTaskDrag';
import { useTodayStore } from '../../stores/useTodayStore';
import TemplateAppendDialog from './TemplateAppendDialog.vue';

const store = useTodayStore();

/** 今日视图；尚未加载时为 `null`，界面按空清单显示。 */
const view = computed<TodayView | null>(() => store.state);
/** 任务行，含子任务完成统计。 */
const items = computed(() => view.value?.items ?? []);

/** 清单内拖拽重排：落点计算由共享控制器完成，释放提交 `today-reorder`。 */
const taskDrag = useTaskDrag(
  () => items.value,
  async (taskId, hint) => {
    if (!hint || !hint.anchorId) return;
    const args = {
      taskId,
      anchorId: hint.anchorId,
      before: hint.side === 'before',
      level: hint.level,
    };
    const result = await store.dispatch<unknown>('today-reorder', args);
    // 命令失败时保留旧视图，但输出真实后端错误，避免重排再次静默失败。
    if (isFailure(result)) {
      console.warn(`今日任务重排失败（${result.message}）`, args);
    }
  },
);
/** 顶部日期文案。 */
const dateText = computed(() => view.value?.dateText ?? '');
/** 当前是否处于 Markdown 视图。 */
const markdownMode = computed(() => view.value?.markdownMode ?? false);
/** Markdown 视图的编辑缓冲：避免每次回写都重置光标。 */
const mdDraft = ref('');
/** 正在编辑的任务 id，`null` 表示详情弹窗关闭。 */
const editingId = ref<string | null>(null);
/** 追加模板弹窗是否打开。 */
const appendOpen = ref(false);
/** 快速输入框。 */
const inputRef = ref<HTMLInputElement | null>(null);

/** 详情弹窗里的任务；任务被删掉后弹窗自然关闭。 */
const editingTask = computed(() => items.value.find((item) => item.id === editingId.value) ?? null);

/** 进入 Markdown 视图时用 Mock 生成的文本填入编辑缓冲。 */
watch(markdownMode, (on) => {
  if (on) mdDraft.value = view.value?.markdownText ?? '';
});

/** 命令是否返回失败对象。 */
function isFailure(value: unknown): value is { ok: false; message: string } {
  return typeof value === 'object' && value !== null && (value as { ok?: unknown }).ok === false;
}

/** 添加一条一级任务，成功后清空并保持焦点。 */
async function addTask(): Promise<void> {
  const input = inputRef.value;
  if (!input) return;
  const title = input.value.trim();
  if (!title) {
    input.focus();
    return;
  }
  await store.dispatch('today-add', { title });
  input.value = '';
  input.focus();
}

/** 切到卡片视图或 Markdown 视图。 */
async function toggleMarkdown(): Promise<void> {
  await store.dispatch('today-md');
}

/** Markdown 文本变化：整体回写清单，保留当前编辑缓冲。 */
function onMarkdownInput(text: string): void {
  mdDraft.value = text;
  void store.dispatch('today-md', { text });
}

/** 勾选或取消一条任务。 */
function toggleTask(id: string): void {
  void store.dispatch('today-toggle', { id });
}

/** 打开任务详情弹窗。 */
async function openEdit(id: string): Promise<void> {
  const result = await store.dispatch('today-edit', { id });
  if (isFailure(result)) return;
  editingId.value = id;
}

/** 点任务行空白处打开详情；按钮与输入框不触发。 */
function onListClick(event: MouseEvent): void {
  const target = event.target as HTMLElement | null;
  if (!target || target.closest('button, input, textarea, a')) return;
  const row = target.closest<HTMLElement>('.task');
  const id = row?.dataset.task;
  if (id) void openEdit(id);
}

/** 键盘 Tab / Shift+Tab 调层级。 */
function changeLevel(id: string, delta: number): void {
  void store.dispatch('today-level', { id, delta });
}

/** 行内删除：确认后连同子任务一起移除。 */
async function deleteRow(id: string): Promise<void> {
  const task = items.value.find((item) => item.id === id);
  if (!task) return;
  const ok = await confirm({
    title: '删除待办',
    body: `「${task.title}」及其子任务会一起删除，操作不可撤销。`,
    okLabel: '删除',
    danger: true,
  });
  if (!ok) return;
  await store.dispatch('today-delete', { id });
}

/** 保存详情弹窗里的标题；空标题时保持弹窗打开。 */
async function saveDetail(title: string): Promise<void> {
  const id = editingId.value;
  if (!id) return;
  const result = await store.dispatch('today-task-save', { id, title });
  if (isFailure(result)) return;
  editingId.value = null;
}

/** 从详情弹窗添加子任务并关闭弹窗。 */
async function addChild(): Promise<void> {
  const id = editingId.value;
  if (!id) return;
  const result = await store.dispatch('today-child', { id });
  if (isFailure(result)) return;
  editingId.value = null;
}

/** 从详情弹窗删除任务：先关弹窗再走确认框。 */
async function deleteFromDetail(): Promise<void> {
  const id = editingId.value;
  const task = editingTask.value;
  if (!id || !task) return;
  editingId.value = null;
  const ok = await confirm({
    title: '删除任务',
    body: `「${task.title}」及其子任务会一起移除，操作不可撤销。`,
    okLabel: '删除',
    danger: true,
  });
  if (!ok) return;
  await store.dispatch('today-task-delete', { id });
}

/** 清空已完成，不弹确认。 */
function clearDone(): void {
  void store.dispatch('today-clear');
}

/** 追加模板成功：重新拉取今日视图并关闭弹窗。 */
async function onAppended(): Promise<void> {
  appendOpen.value = false;
  await store.load();
}
</script>

<template>
  <WinFrame
    label="今日任务"
    title="今日任务"
    sub="写下来，锁屏时也会陪着你"
    window-name="today"
    dom-id="win-tasks"
  >
    <div class="today">
      <div class="today-top">
        <div class="grow">
          <span class="today-date" id="today-date">{{ dateText }}</span>
          <h2 class="today-title">今天想完成什么</h2>
        </div>
        <span class="progress-badge" id="today-progress">
          <i></i>完成 {{ view?.done ?? 0 }} / {{ view?.total ?? 0 }}
        </span>
      </div>

      <div v-show="!markdownMode" class="today-add" id="today-add-form">
        <input
          ref="inputRef"
          class="input"
          id="today-input"
          type="text"
          placeholder="加一件事，回车即可"
          aria-label="新增今日任务"
          :maxlength="MAX_QUICK_TASK_LEN"
          @keydown.enter.prevent="addTask"
        />
        <button type="button" class="btn btn-primary" data-act="today-add" @click="addTask">添加</button>
      </div>

      <div
        class="today-list"
        id="today-list"
        data-task-list="today"
        :data-md="markdownMode ? '1' : '0'"
        aria-label="今日任务清单"
        @click="onListClick"
      >
        <TaskList
          :tasks="items"
          :markdown="markdownMode"
          :md-text="mdDraft"
          :md-attrs="{ 'data-today-md': '1' }"
          md-label="今日任务的 Markdown 清单"
          md-wrap-class="today-md"
          empty-text="今天还没有任务，从上面输入一件最重要的事开始。"
          empty-class="today-empty"
          :drag-controller="markdownMode ? undefined : taskDrag"
          @md-input="onMarkdownInput"
          @toggle="toggleTask"
          @edit="openEdit"
          @delete="deleteRow"
          @level="(delta, id) => changeLevel(id, delta)"
        />
      </div>

      <div class="today-foot">
        <span>Tab 调层级，最多三级；点击任务可编辑，右侧 × 可删除；也可直接切换 Markdown 编辑</span>
        <div class="grow"></div>
        <button
          type="button"
          class="btn btn-quiet btn-sm"
          data-act="tpl-append-open"
          @click="appendOpen = true"
        >
          追加模板
        </button>
        <button
          type="button"
          class="btn btn-quiet btn-sm"
          data-act="today-md"
          id="today-md-btn"
          :aria-pressed="markdownMode ? 'true' : 'false'"
          @click="toggleMarkdown"
        >
          {{ markdownMode ? '卡片视图' : 'Markdown' }}
        </button>
        <button type="button" class="btn btn-quiet btn-sm" data-act="today-clear" @click="clearDone">
          清空已完成
        </button>
      </div>
    </div>

    <TaskDetailDialog
      :open="editingTask !== null"
      :title="editingTask?.title ?? ''"
      @save="saveDetail"
      @child="addChild"
      @delete="deleteFromDetail"
      @close="editingId = null"
    />

    <TemplateAppendDialog v-model:open="appendOpen" @appended="onAppended" />
  </WinFrame>
</template>
