<script setup lang="ts">
/**
 * 内容库页签主体：顶部说明、搜索、导入与全宽卡片列表。
 *
 * 视频页签与图片页签共用本组件。列表占据整个窗口，没有右侧详情区；
 * 双击视频弹窗播放、双击图片放大预览；右键卡片弹出重命名 / 详情 / 删除菜单。
 * 标题即文件名，重命名会同步重命名物理文件（Rust `lib_rename`）。
 */
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';

import type { LibraryItem } from '../../api/types';
import type { Unsubscribe } from '../../api/events';
import { useLibraryStore } from '../../stores/useLibraryStore';
import { confirm } from '../../composables/useConfirm';
import AppIcon from '../../components/AppIcon.vue';
import LibraryContextMenu from './LibraryContextMenu.vue';
import LibraryItemDialog from './LibraryItemDialog.vue';
import LibraryRenameDialog from './LibraryRenameDialog.vue';
import type { LibraryKind } from '../../api/types';
import type { LibraryResult } from './libraryTypes';

const props = defineProps<{
  /** 当前页签：视频或图片。 */
  kind: LibraryKind;
}>();

const library = useLibraryStore();

/** 当前页签的视图；首次加载前为 `null`。视图按页签分桶，互不串页。 */
const view = computed<LibraryResult | null>(() => {
  const own = library.viewOf(props.kind);
  return own ? (own as LibraryResult) : null;
});

/** 常驻的导入要求说明：格式、建议尺寸与封面说明，按页签区分，置于窗口顶部。 */
const importHint = computed(() =>
  props.kind === 'video'
    ? '支持导入 MP4、WebM 视频，建议 1920×1080（16:9）横屏；导入后自动生成封面。'
    : '支持导入 JPG、PNG 图片，建议 1920×1080（16:9）横屏；导入后自动生成封面。',
);

/** 导入流程是否在途：系统文件对话框未关闭前禁用按钮，避免重复弹窗。 */
const importing = ref(false);

/** 右键菜单的定位与目标条目。 */
const menu = ref<{ x: number; y: number; item: LibraryItem } | null>(null);

/** 正在重命名的条目；`null` 表示重命名弹窗未打开。 */
const renamingItem = ref<LibraryItem | null>(null);

/** 弹窗（视频播放 / 图片预览）当前条目。 */
const dialogItem = ref<LibraryItem | null>(null);

/**
 * 发一条内容库命令。
 *
 * @param name 命令 id
 * @param args 命令入参
 */
function run(name: string, args: Record<string, unknown>): void {
  void library.dispatch(name, args);
}

/** 订阅库变更事件；重扫、导入、删除后由 `library://changed` 刷新列表。 */
let unsubLibrary: Unsubscribe | null = null;

onMounted(async () => {
  run('lib-search', { kind: props.kind, query: '', reset: true });
  // 打开页签时先拉一次本页签最新视图，再触发目录重扫并订阅变更事件，
  // 重扫完成后由 `library://changed` 把目录内最新文件载入列表。
  if (!library.viewOf(props.kind)) await library.load(props.kind);
  library.rescan();
  unsubLibrary = await library.onEvent();
});

onBeforeUnmount(() => {
  unsubLibrary?.();
  unsubLibrary = null;
  closeMenu();
});

/** 关闭右键菜单。 */
function closeMenu(): void {
  menu.value = null;
  window.removeEventListener('click', closeMenu);
}

/**
 * 打开导入流程：多选导入，真实复制进内容目录后自动重扫。
 */
async function startImport(): Promise<void> {
  if (importing.value) return;
  importing.value = true;
  try {
    await library.dispatch('lib-import', { kind: props.kind });
  } finally {
    importing.value = false;
  }
}

/** 在系统文件管理器里打开当前页签的内容目录。 */
function openDir(): void {
  void library.dispatch('lib-open-dir', { kind: props.kind });
}

/** 重新读取内容目录：扫描全部文件，符合规范的直接显示到列表。 */
function refresh(): void {
  library.rescan();
}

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
 * 单击卡片：只更新选中态。
 *
 * @param item 被点中的条目
 */
function select(item: LibraryItem): void {
  run('lib-select', { id: item.id, kind: props.kind });
}

/**
 * 双击卡片：视频弹窗播放，图片放大预览。
 *
 * @param item 被双击的条目
 */
function activate(item: LibraryItem): void {
  dialogItem.value = item;
}

/**
 * 右键卡片：弹出操作菜单。
 *
 * @param item 目标条目
 * @param event 右键事件
 */
function openMenu(item: LibraryItem, event: MouseEvent): void {
  event.preventDefault();
  menu.value = { x: event.clientX, y: event.clientY, item };
  // 点其它位置就收起菜单。
  window.addEventListener('click', closeMenu, { once: true });
}

/** 菜单里点「重命名」：关掉菜单，打开独立的改名弹窗。 */
function onRename(): void {
  const target = menu.value?.item;
  closeMenu();
  if (!target) return;
  renamingItem.value = target;
}

/**
 * 提交重命名：标题与文件名一起改，随后重扫目录刷新列表。
 *
 * @param value 用户确认后的新名字
 */
async function submitRename(value: string): Promise<void> {
  const target = renamingItem.value;
  renamingItem.value = null;
  if (!target || value === target.title) return;
  await library.dispatch('lib-rename', { id: target.id, value });
  // 条目 id 随文件名变化，重扫后新 id 才能出现在列表里。
  library.rescan();
}

/** 菜单里点「详情信息」：打开弹窗展示。 */
function onDetail(): void {
  const target = menu.value?.item;
  closeMenu();
  if (!target) return;
  dialogItem.value = target;
}

/** 菜单里点「删除」。 */
async function onDelete(): Promise<void> {
  const target = menu.value?.item;
  closeMenu();
  if (!target) return;
  const ok = await confirm({
    title: `删除${target.type === 'video' ? '视频' : '图片'}`,
    body: `“${target.title}” 会连同文件一起从内容目录删除。`,
    okLabel: '删除',
    danger: true,
  });
  if (ok) run('lib-delete', { id: target.id, kind: props.kind });
}

/** 把秒数格式化成卡片上的 `mm:ss`。 */
function fmt(totalSeconds: number): string {
  const safe = Math.max(0, Math.round(totalSeconds));
  return `${String(Math.floor(safe / 60)).padStart(2, '0')}:${String(safe % 60).padStart(2, '0')}`;
}

/** 关闭条目弹窗。 */
function closeDialog(): void {
  dialogItem.value = null;
}

/** 已探测到的图片尺寸（宽×高），按条目 id 记录，来自图片自然尺寸。 */
const imageSizes = ref<Record<string, string>>({});

/**
 * 图片封面加载完成后记下自然尺寸，右上角 label 显示 `W×H`。
 *
 * @param item 目标条目
 * @param event 加载事件
 */
function recordSize(item: LibraryItem, event: Event): void {
  if (item.type !== 'image') return;
  const img = event.target as HTMLImageElement | null;
  if (!img || !img.naturalWidth || !img.naturalHeight) return;
  imageSizes.value[item.id] = `${img.naturalWidth}×${img.naturalHeight}`;
}
</script>

<template>
  <div v-if="view" class="lib lib-full">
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
            placeholder="搜索"
            aria-label="搜索"
            :value="view.query"
            @input="search"
          />
        </div>
        <div class="grow" />
        <button
          class="btn btn-quiet btn-sm"
          data-act="lib-refresh"
          aria-label="刷新列表"
          @click="refresh"
        >
          刷新
        </button>
        <button class="btn btn-quiet btn-sm" data-act="lib-open-dir" @click="openDir">打开目录</button>
        <button
          class="btn btn-ghost btn-sm"
          data-act="lib-import"
          :disabled="importing"
          @click="startImport"
        >
          <AppIcon name="plus" :size="12" />
          {{ importing ? '导入中…' : props.kind === 'video' ? '导入视频' : '导入图片' }}
        </button>
      </div>
      <p class="hint lib-import-hint" id="lib-hint">{{ importHint }}</p>
      <div class="lib-grid" id="lib-grid" role="listbox" :aria-label="props.kind === 'video' ? '视频列表' : '图片列表'">
        <button
          v-for="item in view.items"
          :key="item.id"
          type="button"
          class="cc"
          role="option"
          data-act="lib-select"
          :data-id="item.id"
          :aria-selected="item.id === view.selectedId"
          @click="select(item)"
          @dblclick="activate(item)"
          @contextmenu="openMenu(item, $event)"
        >
          <span class="cc-media">
            <img
              class="od-media od-media-cover"
              :src="item.cover || item.src"
              :alt="item.alt || item.title"
              width="1280"
              height="853"
              loading="lazy"
              @load="recordSize(item, $event)"
            />
            <span v-if="item.type === 'video' && item.duration > 0" class="dur">{{ fmt(item.duration) }}</span>
            <span v-if="item.type === 'image' && imageSizes[item.id]" class="dur">{{ imageSizes[item.id] }}</span>
          </span>
          <span v-if="item.id === view.defaultVideoId" class="cc-badge">锁屏</span>
          <span class="cc-body">
            <span v-if="item.type === 'video' && item.duration > 0" class="cc-dur">{{ fmt(item.duration) }}</span>
            <span class="cc-title od-clamp-2">{{ item.title }}</span>
          </span>
        </button>
        <p v-if="view.items.length === 0" class="hint lib-empty">
          {{ props.kind === 'video' ? '还没有视频。' : '还没有图片。' }}<br />点右上角按钮导入文件。
        </p>
      </div>
    </div>
    <Teleport to="body">
      <LibraryContextMenu
        v-if="menu"
        :x="menu.x"
        :y="menu.y"
        @rename="onRename"
        @detail="onDetail"
        @delete="onDelete"
      />
    </Teleport>
    <Teleport to="body">
      <LibraryRenameDialog
        v-if="renamingItem"
        :current="renamingItem.title"
        :title="renamingItem.title"
        @close="renamingItem = null"
        @submit="submitRename"
      />
    </Teleport>
    <Teleport to="body">
      <LibraryItemDialog v-if="dialogItem" :item="dialogItem" @close="closeDialog" />
    </Teleport>
  </div>
</template>

<style src="../../styles/modules/04-library.css"></style>
