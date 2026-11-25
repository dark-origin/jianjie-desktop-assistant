<script setup lang="ts">
/**
 * 提醒内容三段：提醒标题、预提醒信息（含插入剩余时间）、提醒信息。
 *
 * 计数与标题上限来自契约，插入位置由这里读光标后交给命令；命令负责拼接
 * `{remaining}` 并在视图里回传新文本。
 */
import { computed, nextTick, ref, watch } from 'vue';

import { MAX_TITLE_LEN } from '../../api/contract';
import type { ReminderView } from '../../api/types';
import AppIcon from '../../components/AppIcon.vue';

const props = defineProps<{
  /** 当前编辑的提醒。 */
  reminder: ReminderView;
}>();

const emit = defineEmits<{
  /** 改一个文本字段。 */
  field: [field: string, value: unknown];
  /** 在光标处插入 `{remaining}`。 */
  variable: [caret: number];
}>();

/** 预提醒信息正文的文本域，插入变量后要把光标放回原处。 */
const preBodyEl = ref<HTMLTextAreaElement | null>(null);

/** 插入变量后待恢复的光标位置；`null` 表示没有待处理的插入。 */
let pendingCaret: number | null = null;

/** 是否为锁屏型提醒。 */
const isLock = computed(() => props.reminder.kind === 'lock');
/** 标题字数文案。 */
const titleCount = computed(() => `${props.reminder.title.length}/${MAX_TITLE_LEN}`);

/** 读取受控输入框的文本并交给命令。 */
function onText(field: string, event: Event): void {
  emit('field', field, (event.target as HTMLInputElement | HTMLTextAreaElement).value);
}

/** 记下预提醒文本域里的光标后请求插入，成功后把光标放到变量之后。 */
function insertVariable(): void {
  const el = preBodyEl.value;
  const caret = el?.selectionStart ?? props.reminder.preBody.length;
  pendingCaret = caret + '{remaining}'.length;
  emit('variable', caret);
}

watch(
  () => props.reminder.preBody,
  async () => {
    if (pendingCaret === null) return;
    const caret = pendingCaret;
    pendingCaret = null;
    await nextTick();
    const el = preBodyEl.value;
    if (!el) return;
    el.focus();
    el.setSelectionRange(caret, caret);
  },
);
</script>

<template>
  <div class="rem-content">
    <p class="sec-title">提醒内容</p>
    <div class="md-field">
      <div class="md-edit-head">
        <span class="md-tag">提醒标题</span>
        <div class="grow" />
        <span id="rem-title-count" class="md-count">{{ titleCount }}</span>
      </div>
      <input
        class="input"
        type="text"
        :value="reminder.title"
        :maxlength="MAX_TITLE_LEN"
        data-act="rem-field"
        :data-id="reminder.id"
        data-field="title"
        aria-label="提醒标题，显示在弹窗和锁屏最上方"
        placeholder="一句话标题"
        @input="onText('title', $event)"
      >
    </div>
    <div v-if="isLock" class="md-field">
      <div class="md-edit-head">
        <span class="md-tag">预提醒信息</span>
        <div class="grow" />
        <span id="rem-preBody-count" class="md-count">{{ reminder.preBody.length }} 字</span>
        <button
          type="button"
          class="btn btn-quiet btn-sm"
          data-act="rem-var"
          :data-id="reminder.id"
          data-var="{remaining}"
          data-target="rem-preBody"
          aria-label="在预提醒信息里插入剩余时间"
          @click="insertVariable"
        >
          <AppIcon name="clock" :size="12" /> 插入剩余时间
        </button>
      </div>
      <textarea
        id="rem-preBody"
        ref="preBodyEl"
        class="textarea"
        rows="3"
        spellcheck="false"
        :value="reminder.preBody"
        data-act="rem-field"
        :data-id="reminder.id"
        data-field="preBody"
        aria-label="锁屏预提醒信息"
        placeholder="锁屏前先弹一条，例如：还有 {remaining}就要休息了。"
        @input="onText('preBody', $event)"
      />
      <p class="hint">{remaining} 会自动替换成距离锁屏的剩余时间。</p>
    </div>
    <div class="md-field">
      <div class="md-edit-head">
        <span class="md-tag">提醒信息</span>
        <div class="grow" />
        <span id="rem-body-count" class="md-count">{{ reminder.body.length }} 字</span>
      </div>
      <textarea
        id="rem-body"
        class="textarea"
        rows="5"
        spellcheck="false"
        :value="reminder.body"
        data-act="rem-field"
        :data-id="reminder.id"
        data-field="body"
        aria-label="提醒信息"
        :placeholder="isLock ? '锁屏画面上显示的正文' : '例如：起来走两步，看看远处，回来再继续。'"
        @input="onText('body', $event)"
      />
    </div>
    <p class="hint md-foot-hint">标题显示在弹窗和锁屏最上方，提醒信息紧随标题下方。</p>
  </div>
</template>
