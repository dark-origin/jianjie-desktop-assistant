<script setup lang="ts">
/**
 * 模板编辑区：名称行、工具栏、条目区、添加行与条目编辑弹窗。
 *
 * 卡片与 Markdown 是同一份内容；所有改动都交给 `tpl-*` 命令，界面只保存
 * 输入框缓冲、弹窗开关与 Markdown 编辑缓冲这些纯界面状态。
 */
import { computed, ref, watch } from 'vue';

import { MAX_QUICK_TASK_LEN } from '../../api/contract';
import type { TaskView, Template } from '../../api/types';
import AppIcon from '../../components/AppIcon.vue';
import TaskDetailDialog from '../../components/TaskDetailDialog.vue';
import TaskTree from '../../components/TaskTree.vue';
import { confirm } from '../../composables/useConfirm';
import { useTaskDrag } from '../../composables/useTaskDrag';
import { useTemplatesStore } from '../../stores/useTemplatesStore';

const props = defineProps<{
  /** 当前选中的模板。 */
  template: Template;
  /** 编辑区是否处于 Markdown 写法。 */
  markdownMode: boolean;
  /** 当前模板的 Markdown 文本，切换写法或换模板时填入编辑缓冲。 */
  markdownText: string;
}>();

const emit = defineEmits<{
  /** 请求删除当前模板，由外层弹确认框。 */
  delete: [id: string];
}>();

const store = useTemplatesStore();

/** Markdown 编辑缓冲：避免每次回写都重置光标。 */
const mdDraft = ref('');
/** 正在编辑的条目 id，`null` 表示弹窗关闭。 */
const editingId = ref<string | null>(null);
/** 添加行的输入框。 */
const inputRef = ref<HTMLInputElement | null>(null);

/** 条目区要渲染的行，子任务进度由 Mock 算好。 */
const items = computed<TaskView[]>(() => props.template.items);

/** 条目内拖拽重排：落点计算由共享控制器完成，释放提交 `tpl-item-reorder`。 */
const taskDrag = useTaskDrag(
  () => items.value,
  (taskId, hint) => {
    if (!hint || !hint.anchorId) return;
    void run('tpl-item-reorder', {
      taskId,
      anchorId: hint.anchorId,
      before: hint.side === 'before',
      level: hint.level,
    });
  },
);
/** 弹窗里的条目；条目被删掉后弹窗自然关闭。 */
const editingItem = computed(() => items.value.find((item) => item.id === editingId.value) ?? null);

/** 换模板或切换写法时用 Mock 生成的文本刷新缓冲。 */
watch(
  () => [props.template.id, props.markdownMode] as const,
  () => {
    mdDraft.value = props.markdownText;
  },
  { immediate: true },
);

/** 命令是否返回失败对象。 */
function isFailure(value: unknown): value is { ok: false; message: string } {
  return typeof value === 'object' && value !== null && (value as { ok?: unknown }).ok === false;
}

/**
 * 执行一个模板命令。
 *
 * @param name 命令 id
 * @param args 命令入参
 * @returns 命令原始返回值，便于调用方判断失败
 */
function run(name: string, args: Record<string, unknown> = {}): Promise<unknown> {
  return store.dispatch(name, args);
}

/** 改完名称离开输入框：清空交给 Mock 变成「未命名模板」。 */
function onNameChange(event: Event): void {
  const name = (event.target as HTMLInputElement).value;
  void run('tpl-name', { id: props.template.id, name });
}

/** 切换卡片与 Markdown 写法。 */
function toggleMarkdown(): void {
  void run('tpl-md');
}

/** Markdown 文本变化：整体回写条目，保留当前编辑缓冲。 */
function onMarkdownInput(event: Event): void {
  const text = (event.target as HTMLTextAreaElement).value;
  mdDraft.value = text;
  void run('tpl-md', { text });
}

/** 添加行：回车或点「添加」都追加一条一级条目，空输入得到「新任务」。 */
async function addItem(): Promise<void> {
  const input = inputRef.value;
  if (!input) return;
  const typed = input.value.trim();
  await run('tpl-item-new', { title: typed });
  input.value = '';
  input.focus();
}

/** 勾选或取消一条条目，整棵子树同步。 */
function toggleItem(id: string): void {
  void run('tpl-item-toggle', { id });
}

/** Tab / Shift+Tab 调层级。 */
function changeLevel(id: string, delta: number): void {
  void run('tpl-item-level', { id, delta });
}

/** 打开条目编辑弹窗。 */
function openEdit(id: string): void {
  editingId.value = id;
}

/** 点条目空白处打开弹窗；按钮与输入框不触发。 */
function onListClick(event: MouseEvent): void {
  const target = event.target as HTMLElement | null;
  if (!target || target.closest('button, input, textarea, a')) return;
  const row = target.closest<HTMLElement>('.task');
  const id = row?.dataset.task;
  if (id) openEdit(id);
}

/** 保存弹窗里的标题；空标题时 Mock 给出提示并保持弹窗打开。 */
async function saveEdit(title: string): Promise<void> {
  const id = editingId.value;
  if (!id) return;
  const result = await run('tpl-item-save', { id, title });
  if (isFailure(result)) return;
  editingId.value = null;
}

/** 弹窗里加一条新子任务并关闭。 */
async function addChild(): Promise<void> {
  const id = editingId.value;
  if (!id) return;
  const result = await run('tpl-item-child', { id });
  if (isFailure(result)) return;
  editingId.value = null;
}

/**
 * 确认后删除条目及其子树。
 *
 * @param id 条目 id
 * @param dialogTitle 确认框标题
 * @param body 确认框正文
 * @param silent 是否跳过「模板待办已删除」提示条（详情弹窗路径与原型一致地不提示）
 */
async function confirmDelete(id: string, dialogTitle: string, body: string, silent = false): Promise<void> {
  const ok = await confirm({ title: dialogTitle, body, okLabel: '删除', danger: true });
  if (!ok) return;
  await run('tpl-item-delete', { id, silent });
}

/** 行内叉：先确认再删除。 */
function deleteRow(id: string): void {
  const item = items.value.find((entry) => entry.id === id);
  if (!item) return;
  void confirmDelete(id, '删除待办', `「${item.title}」及其子任务会一起删除。`);
}

/** 弹窗里的删除：先关弹窗，再确认。 */
function deleteFromDialog(): void {
  const item = editingItem.value;
  if (!item) return;
  editingId.value = null;
  void confirmDelete(item.id, '删除模板任务', `“${item.title}” 及其子任务会一起移除。`, true);
}
</script>

<template>
  <div class="rem-edit" id="tpl-edit">
    <div class="rem-head">
      <span class="type-badge">模板</span>
      <input
        class="input"
        :value="template.name"
        data-act="tpl-name"
        :data-id="template.id"
        aria-label="模板名称"
        @change="onNameChange"
      />
      <button
        type="button"
        class="icon-btn"
        data-act="tpl-del"
        :data-id="template.id"
        :aria-label="`删除${template.name}`"
        @click="emit('delete', template.id)"
      >
        <AppIcon name="trash" :size="14" />
      </button>
    </div>

    <div class="tpl-toolbar">
      <span class="hint">{{ items.length }} 条任务 · Tab / Shift+Tab 调整层级</span>
      <div class="grow"></div>
      <button
        type="button"
        class="btn btn-quiet btn-sm"
        data-act="tpl-md"
        :aria-pressed="markdownMode ? 'true' : 'false'"
        @click="toggleMarkdown"
      >
        {{ markdownMode ? '卡片视图' : 'Markdown' }}
      </button>
    </div>

    <div v-if="markdownMode" class="md-wrap tpl-md">
      <p class="md-hint">- 内容 或 - [ ] 内容 都算未完成，- [x] 表示已完成；缩进两格为下一级</p>
      <textarea
        class="md-editor"
        :data-tpl-md="template.id"
        :aria-label="`${template.name}的 Markdown 清单`"
        spellcheck="false"
        :value="mdDraft"
        @input="onMarkdownInput"
      ></textarea>
    </div>
    <div
      v-else
      class="lane-body tpl-todo"
      id="tpl-todo"
      data-task-list="tpl"
      @click="onListClick"
    >
      <TaskTree
        :tasks="items"
        hide-edit
        empty-text="模板里还没有任务，先在下面加一条。"
        empty-class="hint"
        :drag-controller="markdownMode ? undefined : taskDrag"
        @toggle="toggleItem"
        @edit="openEdit"
        @delete="deleteRow"
        @level="(delta, id) => changeLevel(id, delta)"
      />
    </div>

    <div class="tpl-composer">
      <input
        ref="inputRef"
        class="input"
        id="tpl-input"
        type="text"
        :maxlength="MAX_QUICK_TASK_LEN"
        placeholder="加一条模板任务，回车即可"
        :aria-label="`在${template.name}新增任务`"
        @keydown.enter.prevent="addItem"
      />
      <button type="button" class="btn btn-primary btn-sm" data-act="tpl-item-new" :data-id="template.id" @click="addItem">
        添加
      </button>
    </div>

    <TaskDetailDialog
      :open="editingItem !== null"
      :title="editingItem?.title ?? ''"
      heading="编辑模板任务"
      @save="saveEdit"
      @child="addChild"
      @delete="deleteFromDialog"
      @close="editingId = null"
    />
  </div>
</template>
