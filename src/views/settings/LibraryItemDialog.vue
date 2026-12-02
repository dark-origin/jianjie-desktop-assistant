<script setup lang="ts">
/**
 * 内容条目弹窗：视频用弹窗播放器直接播放，图片放大缩小预览。
 *
 * 视频：`<video>` 原生控件播内容库里的文件；图片：滚轮缩放 + 拖动平移，
 * 双击背景或关闭按钮退出。
 */
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';

import type { LibraryItem } from '../../api/types';
import { ESCAPE_PRIORITIES, registerEscape } from '../../composables/useEscapeStack';

const props = defineProps<{
  /** 要播放或预览的条目。 */
  item: LibraryItem;
}>();

const emit = defineEmits<{
  /** 关闭弹窗。 */
  close: [];
}>();

/** 图片缩放倍率，1 为原始大小。 */
const zoom = ref(1);
/** 图片平移偏移，像素。 */
const offset = ref({ x: 0, y: 0 });
/** 是否正在拖动。 */
const dragging = ref(false);
/** 拖动起点。 */
const dragStart = ref({ x: 0, y: 0 });

const isVideo = computed(() => props.item.type === 'video');
/** 播放或预览的媒体地址：视频用文件本身，图片用原图。 */
const mediaSrc = computed(() => (isVideo.value ? props.item.src : props.item.src || props.item.cover));

/** 关闭弹窗。 */
function close(): void {
  emit('close');
}

/**
 * 滚轮缩放图片。
 *
 * @param event 滚轮事件
 */
function onWheel(event: WheelEvent): void {
  if (isVideo.value) return;
  event.preventDefault();
  const delta = event.deltaY > 0 ? 0.9 : 1.1;
  zoom.value = Math.min(5, Math.max(0.2, zoom.value * delta));
}

/**
 * 开始拖动图片。
 *
 * @param event 指针事件
 */
function onPointerDown(event: PointerEvent): void {
  if (isVideo.value) return;
  dragging.value = true;
  dragStart.value = { x: event.clientX - offset.value.x, y: event.clientY - offset.value.y };
  (event.target as HTMLElement).setPointerCapture(event.pointerId);
}

/**
 * 拖动中平移图片。
 *
 * @param event 指针事件
 */
function onPointerMove(event: PointerEvent): void {
  if (!dragging.value) return;
  offset.value = {
    x: event.clientX - dragStart.value.x,
    y: event.clientY - dragStart.value.y,
  };
}

/** 结束拖动。 */
function onPointerUp(): void {
  dragging.value = false;
}

/** 重置缩放与平移。 */
function resetView(): void {
  zoom.value = 1;
  offset.value = { x: 0, y: 0 };
}

let stopEscape: (() => void) | null = null;

onMounted(() => {
  stopEscape = registerEscape(ESCAPE_PRIORITIES.videoModal, () => {
    close();
    return true;
  });
});

onBeforeUnmount(() => {
  stopEscape?.();
});
</script>

<template>
  <div class="lib-preview" role="dialog" aria-modal="true" :aria-label="item.title" @click.self="close" @dblclick.self="close">
    <div class="lib-preview-card">
      <header class="lib-preview-head">
        <strong class="lib-preview-title">{{ item.title }}</strong>
        <div class="grow" />
        <span v-if="!isVideo" class="hint">{{ Math.round(zoom * 100) }}%</span>
        <button v-if="!isVideo" type="button" class="btn btn-quiet btn-sm" @click="resetView">重置</button>
        <button type="button" class="btn btn-quiet btn-sm" aria-label="关闭" @click="close">✕</button>
      </header>
      <div v-if="isVideo" class="lib-preview-stage">
        <video :src="mediaSrc" :poster="item.cover" controls autoplay :aria-label="item.title" />
      </div>
      <div
        v-else
        class="lib-preview-stage"
        @wheel="onWheel"
        @pointerdown="onPointerDown"
        @pointermove="onPointerMove"
        @pointerup="onPointerUp"
        @pointercancel="onPointerUp"
      >
        <img
          :src="mediaSrc"
          :alt="item.alt || item.title"
          draggable="false"
          :style="{
            transform: `translate(${offset.x}px, ${offset.y}px) scale(${zoom})`,
            cursor: dragging ? 'grabbing' : 'grab',
          }"
        />
      </div>
    </div>
  </div>
</template>

<style>
.lib-preview {
  position: fixed;
  inset: 0;
  z-index: 950;
  background: rgb(0 0 0 / 62%);
  display: flex;
  align-items: center;
  justify-content: center;
}

.lib-preview-card {
  width: min(920px, calc(100vw - 48px));
  height: min(640px, calc(100vh - 48px));
  background: var(--panel, #141414);
  border: 1px solid var(--border, #333);
  border-radius: 12px;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.lib-preview-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 10px 14px;
  border-bottom: 1px solid var(--border, #333);
}

.lib-preview-title {
  font-size: 14px;
  overflow-wrap: anywhere;
}

.lib-preview-stage {
  flex: 1;
  min-height: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
  background: #0e100f;
}

.lib-preview-stage video {
  width: 100%;
  height: 100%;
  object-fit: contain;
  outline: none;
}

.lib-preview-stage img {
  max-width: 100%;
  max-height: 100%;
  object-fit: contain;
  user-select: none;
  transition: transform 60ms linear;
  transform-origin: center center;
}
</style>
