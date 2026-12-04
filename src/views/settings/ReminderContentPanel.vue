<script setup lang="ts">
/**
 * 提醒内容：提醒标题与提醒信息。
 *
 * 预提醒的提前时间与文案已统一放到「锁屏设置」，这里不再逐条配置。
 */
import { computed } from 'vue';

import { MAX_TITLE_LEN } from '../../api/contract';
import type { ReminderView } from '../../api/types';

const props = defineProps<{
  /** 当前编辑的提醒。 */
  reminder: ReminderView;
}>();

const emit = defineEmits<{
  /** 改一个文本字段。 */
  field: [field: string, value: unknown];
}>();

/** 标题字数文案。 */
const titleCount = computed(() => `${props.reminder.title.length}/${MAX_TITLE_LEN}`);

/** 读取受控输入框的文本并交给命令。 */
function onText(field: string, event: Event): void {
  emit('field', field, (event.target as HTMLInputElement | HTMLTextAreaElement).value);
}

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
        placeholder="例如：起来走两步，看看远处，回来再继续。"
        @input="onText('body', $event)"
      />
    </div>
    <p class="hint md-foot-hint">标题显示在弹窗和锁屏最上方，提醒信息紧随标题下方。</p>
  </div>
</template>
