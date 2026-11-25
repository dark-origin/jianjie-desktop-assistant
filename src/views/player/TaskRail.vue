<script setup lang="ts">
/**
 * 锁屏里的今日任务面板：与今日任务窗口共用同一份清单。
 *
 * 勾选连带子任务并重排、删除先确认（均与今日窗口一致），添加为空不处理。
 */
import { computed, ref } from 'vue';

import AppIcon from '../../components/AppIcon.vue';
import { useConfirm } from '../../composables/useConfirm';
import { usePlayerStore } from '../../stores/usePlayerStore';
import { useTodayStore } from '../../stores/useTodayStore';

const player = usePlayerStore();
const today = useTodayStore();
const { confirm } = useConfirm();

/** 播放器视图。 */
const view = computed(() => player.state);

/** 今日清单视图。 */
const list = computed(() => today.state);

/** 新任务输入框内容。 */
const draft = ref('');

/** 面板完成数文案。 */
const countText = computed(() => `${list.value?.done ?? 0} / ${list.value?.total ?? 0}`);

/** 发一条播放器命令，失败由通道统一提示。 */
function run(name: string, args?: Record<string, unknown>): void {
  void player.dispatch(name, args);
}

/** 勾选或取消一条任务。 */
function toggleTask(id: string): void {
  run('p-task-toggle', { id });
}

/** 打开添加框时把焦点放进去。 */
const inputEl = ref<HTMLInputElement | null>(null);

/** 添加一条一级任务，空内容只把焦点放回输入框。 */
function addTask(): void {
  const title = draft.value.trim();
  if (!title) {
    inputEl.value?.focus();
    return;
  }
  run('p-task-add', { title });
  draft.value = '';
  inputEl.value?.focus();
}

/** 删除一条任务（连带子任务），先弹确认框。 */
async function removeTask(id: string, title: string): Promise<void> {
  const ok = await confirm({
    title: '删除待办',
    body: `删除「${title}」？它的子任务会一起删除。`,
    okLabel: '删除',
    danger: true,
  });
  if (ok) run('p-task-del', { id });
}
</script>

<template>
  <aside v-if="view" class="pl-tasks" id="p-tasks" :data-open="String(view.tasksOpen)" aria-label="锁屏中的今日任务">
    <div class="pl-tasks-head">
      <strong>今日任务</strong>
      <span class="pl-tasks-count" id="p-tasks-count">{{ countText }}</span>
      <button
        class="p-btn p-icon"
        data-act="p-tasks-toggle"
        id="p-tasks-btn"
        aria-label="展开或收起今日任务"
        :aria-pressed="view.tasksOpen"
        @click="run('p-tasks-toggle')"
      >
        <AppIcon name="down" :size="13" :stroke-width="1.9" />
      </button>
    </div>
    <div class="pl-tasks-body">
      <ul class="pl-tasks-list" id="p-tasks-list">
        <li
          v-for="item in list?.items ?? []"
          :key="item.id"
          class="pl-task"
          :data-level="item.level"
        >
          <button
            class="check"
            data-act="p-task-toggle"
            :data-id="item.id"
            :aria-pressed="item.done"
            :aria-label="`${item.done ? '取消完成' : '标记完成'}：${item.title}`"
            @click="toggleTask(item.id)"
          >
            <AppIcon name="check" :size="10" />
          </button>
          <span :class="{ 'is-done': item.done }">{{ item.title }}</span>
          <button
            class="pl-del"
            data-act="p-task-del"
            :data-id="item.id"
            :aria-label="`移除${item.title}`"
            @click="removeTask(item.id, item.title)"
          >
            <AppIcon name="close" :size="11" />
          </button>
        </li>
        <li v-if="!(list?.items ?? []).length" class="pl-task-empty">还没有任务。加一件今天最想完成的事。</li>
      </ul>
      <div class="pl-task-add">
        <input
          ref="inputEl"
          class="input"
          id="p-task-input"
          v-model="draft"
          type="text"
          placeholder="加一件事…"
          aria-label="在锁屏中添加今日任务"
          maxlength="80"
          @keydown.enter.prevent="addTask"
        >
        <button class="p-btn" data-act="p-task-add" @click="addTask">添加</button>
      </div>
    </div>
  </aside>
</template>
