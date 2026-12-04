<script setup lang="ts">
/**
 * 内置图标组件。
 *
 * 结构与交互原型 `ic()` 生成的 `<svg class="od-icon">` 一致：24×24 视框、
 * 描边取 `currentColor`，尺寸由 `--od-icon-size` 变量控制。图标路径只来自
 * `icons.ts` 的常量表，避免把调用方字符串直接注入 SVG。
 */
import { computed } from 'vue';

import type { IconName } from '../api/types';
import { ICONS } from './icons';

const props = withDefaults(
  defineProps<{
    /** 图标名，取值见 `IconName`。 */
    name: IconName;
    /** 显示边长，像素。 */
    size?: number;
    /** 描边宽度，原型默认 1.75。 */
    strokeWidth?: number;
  }>(),
  { size: 16, strokeWidth: 1.75 },
);

/** 图标内部的 SVG 标记，仅取自常量表；未知名称由类型约束排除。 */
const path = computed(() => ICONS[props.name] ?? '');

/** 尺寸经过 `--od-icon-size` 传给 CSS，缺省 16px。 */
const iconStyle = computed(() => ({ '--od-icon-size': `${props.size}px` }));
</script>

<template>
  <svg
    class="od-icon"
    :style="iconStyle"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    :stroke-width="strokeWidth"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    v-html="path"
  />
</template>
