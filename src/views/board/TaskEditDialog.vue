<script setup lang="ts">
/**
 * 任务编辑弹窗：渲染原型的 `#dlg-task`，只负责标题输入、连续创建选项与三个按钮。
 *
 * 标题校验、任务增删由看板命令完成；标题为空时父组件保持弹窗打开并让输入框重新聚焦。
 * 标题里含换行符或 Markdown 标记时，后端给出红色提示与清洗后的文本，本组件只负责展示
 * 与把清洗结果写回输入框（`task-title-check`）。
 */
import { computed, nextTick, ref, watch } from 'vue';

import { callCommand } from '../../api/commands';
import { useBackdropClose } from '../../composables/useBackdropClose';

/** `task-title-check` 的返回结构。 */
interface TitleCheckResult {
  /** 是否含有会破坏 Markdown 解析的内容。 */
  hasIssue?: boolean;
  /** 清洗后的标题。 */
  cleaned?: string;
  /** 给用户看的提示文案。 */
  message?: string;
}

const props = defineProps<{
  /** 是否打开。 */
  open: boolean;
  /** 初始标题。 */
  title: string;
  /** 是否显示「删除任务」（新增时不显示）。 */
  canDelete: boolean;
}>();

const emit = defineEmits<{
  /** 请求关闭弹窗。 */
  close: [];
  /** 提交标题；`continuous` 为真表示保存后继续新建同层级任务。 */
  save: [title: string, continuous: boolean];
  /** 请求删除当前任务。 */
  delete: [];
}>();

/** 是否为新增模式：只有新增时提供「连续创建」。 */
const creating = computed(() => !props.canDelete);

/** 是否勾选了「连续创建」。 */
const continuous = ref(false);

/** 标题里的问题提示；空串表示没有发现问题。 */
const titleIssue = ref('');

/** 提交当前草稿；`continuous` 为真表示本次保存后继续新建同级任务。 */
function submit(continuousNow: boolean): void {
  const keep = creating.value && (continuousNow || continuous.value);
  emit('save', draft.value, keep);
}

/** Ctrl+Enter 是保存并连续新建的快捷方式；普通 Enter 保留为多行输入。 */
function onTitleKeydown(event: KeyboardEvent): void {
  if (event.ctrlKey && event.key === 'Enter') {
    event.preventDefault();
    submit(true);
  }
}

/** 原生 dialog 元素。 */
const dialogRef = ref<HTMLDialogElement | null>(null);
/** 标题输入框。 */
const titleRef = ref<HTMLTextAreaElement | null>(null);
/** 编辑中的标题。 */
const draft = ref('');

/** 点击遮罩（dialog 元素本身）即请求关闭，与叉、取消、Esc 一致。 */
useBackdropClose(dialogRef, () => emit('close'));

/**
 * 让后端检查标题并刷新红色提示。
 *
 * 检查失败只写控制台：界面保持上一次的提示，不影响继续编辑。
 */
async function refreshCheck(): Promise<void> {
  const result = await callCommand<TitleCheckResult | null>('task-title-check', {
    title: draft.value,
  });
  if (!result || result.hasIssue === undefined) return;
  titleIssue.value = result.hasIssue ? (result.message ?? '标题里有需要清理的字符。') : '';
}

/** 清掉标题里会破坏 Markdown 解析的字符，并把光标放到末尾。 */
async function cleanTitle(): Promise<void> {
  const result = await callCommand<TitleCheckResult | null>('task-title-check', {
    title: draft.value,
  });
  if (!result || typeof result.cleaned !== 'string') return;
  draft.value = result.cleaned;
  titleIssue.value = '';
  await nextTick();
  titleRef.value?.focus();
  titleRef.value?.setSelectionRange(draft.value.length, draft.value.length);
}

watch(
  () => props.open,
  async (open) => {
    const dialog = dialogRef.value;
    if (!dialog) return;
    if (open) {
      draft.value = props.title;
      continuous.value = false;
      titleIssue.value = '';
      if (!dialog.open) dialog.showModal();
      await nextTick();
      titleRef.value?.select();
    } else if (dialog.open) {
      dialog.close();
    }
  },
  { flush: 'post' },
);

/** 标题变化后重新检查，输入过程中的提示只在本地显示。 */
watch(draft, () => {
  void refreshCheck();
});

/** 在编辑框末尾追加当前本地时间戳。 */
function appendCurrentTime(): void {
  const now = new Date();
  const pad = (value: number): string => String(value).padStart(2, '0');
  const stamp = `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())} ${pad(now.getHours())}:${pad(now.getMinutes())}:${pad(now.getSeconds())}`;
  draft.value = `${draft.value}${stamp}`;
  titleRef.value?.focus();
  titleRef.value?.setSelectionRange(draft.value.length, draft.value.length);
}

/** 把焦点放回标题输入框，供父组件在保存失败时调用。 */
function focusTitle(): void {
  titleRef.value?.focus();
}

/** 清空标题并重新聚焦，供「连续创建」保存成功后调用。 */
async function resetForNext(): Promise<void> {
  draft.value = '';
  await nextTick();
  titleRef.value?.focus();
}

defineExpose({ focusTitle, resetForNext });
</script>

<template>
  <dialog
    ref="dialogRef"
    class="dialog"
    id="dlg-task"
    aria-labelledby="dlg-task-title"
    @cancel.prevent="emit('close')"
  >
    <div class="dlg-head">
      <h2 id="dlg-task-title">{{ canDelete ? '编辑任务' : '新增任务' }}</h2>
      <button type="button" class="icon-btn" data-act="dlg-close" aria-label="关闭" @click="emit('close')">
        <svg class="od-icon" style="--od-icon-size: 12px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>
      </button>
    </div>
    <div class="dlg-body">
      <div class="field">
        <label for="te-title">任务标题</label>
        <textarea
          ref="titleRef"
          id="te-title"
          v-model="draft"
          class="textarea"
          @keydown="onTitleKeydown"
          rows="4"
          placeholder="输入任务内容，建议单行"
        />
        <div class="task-title-tools">
          <button
            type="button"
            class="btn btn-quiet btn-sm"
            data-act="task-clean-title"
            :disabled="!titleIssue"
            @click="cleanTitle"
          >
            清理标题
          </button>
          <button type="button" class="task-time-label" data-act="task-insert-current-time" @click="appendCurrentTime">当前时间</button>
        </div>
        <p v-if="titleIssue" id="te-title-issue" class="task-title-issue" role="alert">{{ titleIssue }}</p>
      </div>
      <p class="hint">拖动任务卡片可调整顺序和层级，最多三级</p>
      <label v-if="creating" class="task-continuous">
        <el-checkbox v-model="continuous" data-act="task-continuous">连续创建</el-checkbox>
        <span class="hint">保存后继续在当前层级新建；Ctrl + 回车同效</span>
      </label>
    </div>
    <div class="dlg-foot">
      <button v-if="canDelete" type="button" class="btn btn-danger btn-sm" data-act="task-delete" id="te-delete" @click="emit('delete')">
        删除任务
      </button>
      <div class="grow"></div>
      <button type="button" class="btn btn-quiet" data-act="dlg-close" @click="emit('close')">取消</button>
      <button type="button" class="btn btn-primary" data-act="task-save" @click="submit(false)">保存</button>
    </div>
  </dialog>
</template>
