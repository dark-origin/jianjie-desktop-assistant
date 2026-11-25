<script setup lang="ts">
/**
 * 内容详情区：预览图、可改标题、来源说明、试播、绑定与删除。
 *
 * 选中哪一条、按钮是否可点、说明文字都由 Mock 算好（`LibraryDetailState`）；
 * 本组件只负责把点击与标题改动转成命令，删除前先走应用级确认框。
 */
import { confirm } from '../../composables/useConfirm';
import { useLibraryStore } from '../../stores/useLibraryStore';
import AppIcon from '../../components/AppIcon.vue';
import type { LibraryDetailState } from './libraryTypes';

const props = defineProps<{
  /** 选中的内容详情；没有内容时为 `null`。 */
  item: LibraryDetailState | null;
}>();

const library = useLibraryStore();

/**
 * 发一条内容库命令。
 *
 * @param name 命令 id
 * @param args 命令入参
 */
function run(name: string, args: Record<string, unknown>): void {
  void library.dispatch(name, args);
}

/** 点垃圾桶：先确认再删除，正文按视频 / 背景图换说法。 */
async function removeItem(): Promise<void> {
  const item = props.item;
  if (!item) return;
  const target = item.type === 'video' ? '其他视频' : '其他背景图';
  const ok = await confirm({
    title: `删除${item.typeLabel}`,
    body: `“${item.title}” 会从内容管理中移除，锁屏与弹窗会自动改用${target}。`,
    okLabel: '删除',
    danger: true,
  });
  if (ok) run('lib-delete', { id: item.id });
}

/** 把这条视频设为默认锁屏视频。 */
function bind(): void {
  if (!props.item) return;
  run('lib-bind', { id: props.item.id });
}

/** 以预览模式进入健康锁屏。 */
function preview(): void {
  if (!props.item) return;
  run('lib-preview', { id: props.item.id });
}

/**
 * 标题改动：失焦或回车后即时生效，不进入设置的保存流程。
 *
 * @param event 变更事件
 */
function rename(event: Event): void {
  const item = props.item;
  if (!item) return;
  const value = (event.target as HTMLInputElement).value;
  if (value === item.title) return;
  run('lib-field', { id: item.id, field: 'title', value });
}
</script>

<template>
  <aside class="lib-detail" id="lib-detail">
    <template v-if="item">
      <div class="detail-head">
        <span class="type-badge">{{ item.typeLabel }}</span>
        <div class="grow" />
        <button
          type="button"
          class="icon-btn"
          data-act="lib-delete"
          :data-id="item.id"
          :aria-label="item.deleteLabel"
          @click="removeItem"
        >
          <AppIcon name="trash" :size="14" />
        </button>
      </div>
      <p class="detail-title">{{ item.title }}</p>
      <div class="detail-preview">
        <img :src="item.previewSrc" :alt="item.previewAlt" width="1280" height="853" />
      </div>
      <div class="detail-field">
        <label for="d-title">标题</label>
        <input
          class="input"
          id="d-title"
          data-act="lib-field"
          data-field="title"
          :value="item.title"
          @change="rename"
        />
      </div>
      <div class="detail-field">
        <label>{{ item.metaLabel }}</label>
        <p class="hint">{{ item.metaText }}</p>
      </div>
      <div class="detail-actions">
        <button type="button" class="btn btn-primary btn-sm" data-act="lib-preview" :data-id="item.id" @click="preview">
          <AppIcon name="play" :size="12" /> 试播
        </button>
        <template v-if="item.showBind">
          <button
            v-if="item.canBind"
            type="button"
            class="btn btn-ghost btn-sm"
            data-act="lib-bind"
            :data-id="item.id"
            @click="bind"
          >
            设为锁屏视频
          </button>
          <button v-else type="button" class="btn btn-ghost btn-sm" disabled>
            <AppIcon name="check" :size="12" /> 已用于锁屏
          </button>
        </template>
      </div>
    </template>
    <p v-else class="hint">从左侧选择一条内容查看详情。</p>
  </aside>
</template>
