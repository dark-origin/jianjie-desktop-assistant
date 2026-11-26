<script setup lang="ts">
/**
 * 白噪音管理页签：内置三条合成噪音 + 用户导入的音频文件。
 *
 * 列表、默认项与来源都来自 `noise_get`；导入、删除、设默认转发成 `noise_*` 命令，
 * 试听是纯界面行为，直接驱动 `audio/media` 的 WebAudio 实现，音量取设置中心当前的默认音量。
 */
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';

import type { Unsubscribe } from '../../api/events';
import type { NoiseItem } from '../../api/types';
import { playNoiseItem, stopNoisePlayer } from '../../audio/media';
import AppIcon from '../../components/AppIcon.vue';
import { useConfirm } from '../../composables/useConfirm';
import { useNoiseStore } from '../../stores/useNoiseStore';
import { useSettingsStore } from '../../stores/useSettingsStore';
import { useToastStore } from '../../stores/useToastStore';

const noise = useNoiseStore();
const settings = useSettingsStore();
const toast = useToastStore();
const { confirm } = useConfirm();

/** 白噪音视图；首次加载前为 `null`。 */
const view = computed(() => noise.state);
/** 声源列表，内置三条固定在前。 */
const items = computed<NoiseItem[]>(() => view.value?.items ?? []);
/** 默认声源 id。 */
const defaultId = computed(() => view.value?.defaultId ?? '');
/** 当前正在试听的声源 id；空串表示没有试听。 */
const previewId = ref('');
/**
 * 试听音量，取设置里的草稿音量；设置中心尚未保存时，它与已生效音量可能不同。
 */
const previewVolume = computed(() => settings.state?.config.volume ?? 60);
/** 是否已有导入项，决定空状态提示。 */
const hasImported = computed(() => items.value.some((item) => item.builtin === null));
/** 导入流程是否在途：系统文件对话框未关闭前禁用按钮，避免重复弹窗。 */
const importing = ref(false);
/** 白噪音变更事件的取消订阅函数。 */
let unsubNoise: Unsubscribe | null = null;

/**
 * 发一条白噪音命令。
 *
 * @param name 命令 id
 * @param args 命令入参
 * @returns 命令原始返回值，失败时形如 `{ ok: false, code, message }`
 */
async function run<T = unknown>(name: string, args: Record<string, unknown> = {}): Promise<T> {
  return noise.dispatch<T>(name, args);
}

/**
 * 命令返回失败对象时弹一条警告提示；成功或返回视图时不打扰用户。
 *
 * @param result 命令原始返回值
 */
async function reportFailure(result: unknown): Promise<void> {
  if (!result || typeof result !== 'object' || !('ok' in result) || result.ok !== false) return;
  const message = 'message' in result && typeof result.message === 'string' ? result.message : '';
  await toast.dispatch('toast_push', {
    cfg: { kind: 'warn', title: '操作失败', body: message },
  });
}

/** 打开导入流程；系统文件对话框可能停留很久，在途期间按钮禁用。 */
async function importAudio(): Promise<void> {
  if (importing.value) return;
  importing.value = true;
  try {
    await reportFailure(await run('noise_import'));
  } finally {
    importing.value = false;
  }
}

/**
 * 试听或停止当前声源。
 *
 * @param item 被点中的声源
 */
function togglePreview(item: NoiseItem): void {
  if (previewId.value === item.id) {
    stopNoisePlayer();
    previewId.value = '';
    return;
  }
  playNoiseItem(item, previewVolume.value);
  previewId.value = item.id;
}

/**
 * 把某个声源设为默认。
 *
 * @param id 声源 id
 */
async function setDefault(id: string): Promise<void> {
  await reportFailure(await run('noise_default', { id }));
}

/**
 * 删除导入的声源；内置项的按钮已禁用，这里只承担确认与转发。
 *
 * @param item 待删除的声源
 */
async function remove(item: NoiseItem): Promise<void> {
  const ok = await confirm({
    title: '删除声源',
    body: `确定删除「${item.name}」吗？已经使用它的提醒会退回默认声源。`,
    okLabel: '删除',
    danger: true,
  });
  if (!ok) return;
  if (previewId.value === item.id) {
    stopNoisePlayer();
    previewId.value = '';
  }
  await reportFailure(await run('noise_delete', { id: item.id }));
}

/**
 * 文件大小文案：内置项没有文件，显示横线。
 *
 * @param size 字节数
 * @returns `KB` / `MB` 文案或 `—`
 */
function sizeText(size: number): string {
  if (size <= 0) return '—';
  if (size >= 1024 * 1024) return `${(size / (1024 * 1024)).toFixed(1)} MB`;
  return `${Math.max(1, Math.round(size / 1024))} KB`;
}

onMounted(async () => {
  if (!noise.state) await noise.load();
  // 导入、删除、设默认后由 noise://changed 立即刷新列表。
  unsubNoise = await noise.onEvent();
});

// 离开页签就退订并停掉试听，避免在设置中心里留下后台声音。
onBeforeUnmount(() => {
  unsubNoise?.();
  unsubNoise = null;
  stopNoisePlayer();
  previewId.value = '';
});
</script>

<template>
  <section class="panel noise-panel">
    <h2 class="panel-title">白噪音管理</h2>
    <p class="hint panel-lead">
      白噪音在锁屏和提醒弹窗里按提醒配置自动播放。内置三条合成声源随时可用；也可以导入自己的音频，导入后会出现在列表里，供提醒选择和设为默认。
    </p>
    <div class="noise-bar">
      <button
        type="button"
        class="btn btn-ghost btn-sm"
        data-act="noise-import"
        :disabled="importing"
        @click="importAudio"
      >
        <AppIcon name="plus" :size="12" /> {{ importing ? '导入中…' : '导入音频' }}
      </button>
      <div class="grow"></div>
      <span class="hint" id="noise-count">{{ items.length }} 个声源</span>
    </div>
    <div class="noise-list" id="noise-list">
      <p v-if="!hasImported" class="hint noise-empty">
        还没有导入音频。内置三条随时可用，导入后会出现在这里。
      </p>
      <div v-for="item in items" :key="item.id" class="noise-row" :data-id="item.id">
        <span class="noise-name">
          {{ item.name }}
          <span v-if="item.id === defaultId" class="noise-badge">默认</span>
        </span>
        <span class="noise-meta">{{ item.builtin === null ? '导入' : '内置' }}</span>
        <span class="noise-size">{{ sizeText(item.size) }}</span>
        <div class="noise-acts">
          <button
            type="button"
            class="btn btn-quiet btn-sm"
            data-act="noise-preview"
            :data-id="item.id"
            :aria-pressed="previewId === item.id"
            :aria-label="`试听${item.name}`"
            @click="togglePreview(item)"
          >
            {{ previewId === item.id ? '停止' : '试听' }}
          </button>
          <button
            type="button"
            class="btn btn-quiet btn-sm"
            data-act="noise-default"
            :data-id="item.id"
            :disabled="item.id === defaultId"
            :aria-label="`把${item.name}设为默认声源`"
            @click="setDefault(item.id)"
          >
            设为默认
          </button>
          <button
            type="button"
            class="btn btn-quiet btn-sm"
            data-act="noise-delete"
            :data-id="item.id"
            :disabled="item.builtin !== null"
            :title="item.builtin !== null ? '内置声源不可删除' : `删除${item.name}`"
            :aria-label="`删除${item.name}`"
            @click="remove(item)"
          >
            删除
          </button>
        </div>
      </div>
    </div>
  </section>
</template>

<style src="../../styles/modules/04-noise.css"></style>
