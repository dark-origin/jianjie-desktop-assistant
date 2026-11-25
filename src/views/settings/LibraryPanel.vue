<script setup lang="ts">
/**
 * 内容库页签主体：搜索、导入、说明行、卡片列表与右侧详情。
 *
 * 视频页签与背景管理页签共用本组件，差异全部来自 Mock 视图（提示语、按钮文案、
 * 说明行、条数与详情）。本组件只保存输入框焦点这类界面状态，搜索词与选中项都在 Mock。
 */
import { computed, onMounted } from 'vue';

import type { LibraryKind } from '../../api/types';
import { useLibraryStore } from '../../stores/useLibraryStore';
import LibraryDetail from './LibraryDetail.vue';
import type { LibraryResult } from './libraryTypes';

const props = defineProps<{
  /** 当前页签：视频或背景图。 */
  kind: LibraryKind;
}>();

const library = useLibraryStore();

/** 当前页签的视图；首次加载前为 `null`。 */
const view = computed<LibraryResult | null>(() => library.state as LibraryResult | null);

/**
 * 发一条内容库命令。
 *
 * @param name 命令 id
 * @param args 命令入参
 */
function run(name: string, args: Record<string, unknown>): void {
  void library.dispatch(name, args);
}

onMounted(() => {
  run('lib-search', { kind: props.kind, query: '', reset: true });
});

/**
 * 搜索框输入：边输入边过滤，只比标题。
 *
 * @param event 输入事件
 */
function search(event: Event): void {
  const query = (event.target as HTMLInputElement).value;
  run('lib-search', { kind: props.kind, query });
}

/**
 * 选中一张卡片。
 *
 * @param id 内容 id
 */
function select(id: string): void {
  run('lib-select', { id });
}

/** 弹出演示导入提示条。 */
function startImport(): void {
  run('lib-import', { kind: props.kind });
}

/** 把秒数格式化成卡片右下角的 `mm:ss`。 */
function fmt(totalSeconds: number): string {
  const safe = Math.max(0, Math.round(totalSeconds));
  return `${String(Math.floor(safe / 60)).padStart(2, '0')}:${String(safe % 60).padStart(2, '0')}`;
}
</script>

<template>
  <div v-if="view" class="lib">
    <div class="lib-main">
      <div class="lib-bar">
        <div class="search-wrap">
          <svg
            class="od-icon"
            style="--od-icon-size: 14px"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.75"
            stroke-linecap="round"
            aria-hidden="true"
          >
            <circle cx="11" cy="11" r="6.5" />
            <path d="M16 16l4.5 4.5" />
          </svg>
          <input
            class="input"
            id="lib-search"
            type="search"
            data-act="lib-search"
            :placeholder="view.searchPlaceholder"
            :aria-label="view.searchPlaceholder"
            :value="view.query"
            @input="search"
          />
        </div>
        <div class="grow" />
        <button class="btn btn-ghost btn-sm" data-act="lib-import" @click="startImport">
          {{ view.importLabel }}
        </button>
      </div>
      <div class="lib-bar lib-bar-sub">
        <div class="chip-row" id="lib-groups">
          <span class="hint">{{ view.hintText }}</span>
        </div>
        <div class="grow" />
        <span class="hint" id="lib-count">{{ view.countText }}</span>
      </div>
      <div class="lib-grid" id="lib-grid" role="listbox" :aria-label="view.listLabel">
        <button
          v-for="item in view.items"
          :key="item.id"
          type="button"
          class="cc"
          role="option"
          data-act="lib-select"
          :data-id="item.id"
          :aria-selected="item.id === view.selectedId"
          @click="select(item.id)"
        >
          <span class="cc-media">
            <img
              class="od-media od-media-cover"
              :src="item.type === 'video' ? item.cover : item.src"
              :alt="item.alt || item.title"
              width="1280"
              height="853"
              loading="lazy"
            />
            <span v-if="item.type === 'video'" class="dur">{{ fmt(item.duration) }}</span>
          </span>
          <span v-if="item.id === view.defaultVideoId" class="cc-badge">锁屏</span>
          <span class="cc-body">
            <span class="cc-title od-clamp-2">{{ item.title }}</span>
            <span v-if="item.type === 'image'" class="cc-meta">背景图</span>
          </span>
        </button>
        <p v-if="view.items.length === 0" class="hint lib-empty">
          没有匹配的内容。<br />换个分类，或先导入视频 / 图片再回来。
        </p>
      </div>
    </div>
    <LibraryDetail :item="view.detail" :aria-label="view.detailLabel" />
  </div>
</template>

<style src="../../styles/modules/04-library.css"></style>
