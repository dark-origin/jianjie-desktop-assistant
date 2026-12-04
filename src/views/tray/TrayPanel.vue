<script setup lang="ts">
/**
 * 托盘面板：替代系统原生右键菜单的自绘小窗，参考 WPS 的托盘右键面板。
 *
 * 顶栏是品牌与状态，下面是主功能入口、暂停开关与退出；点任意项把动作交给
 * `debug_tray_item`（与真实托盘菜单点击走同一个处理函数），然后收起面板。
 * 点面板外任意位置、按 Esc 或再次右键托盘都会收起。
 */
import { computed, onBeforeUnmount, onMounted } from 'vue';

import { callCommand } from '../../api/commands';
import type { SchedulerView } from '../../api/types';
import { ESCAPE_PRIORITIES, registerEscape } from '../../composables/useEscapeStack';
import { useSchedulerStore } from '../../stores/useSchedulerStore';
import AppIcon from '../../components/AppIcon.vue';

const scheduler = useSchedulerStore();

/** 调度视图，用来显示当前状态与暂停动词。 */
const view = computed<SchedulerView | null>(() => scheduler.state);
/** 是否暂停中。 */
const paused = computed(() => view.value?.paused === true);
/** 状态文字。 */
const statusText = computed(() => view.value?.menuPauseText ?? '运行中');

/** 主功能入口。 */
const ACTIONS = [
  { id: 'settings', icon: 'sliders', label: '打开设置中心' },
  { id: 'board', icon: 'columns', label: '打开任务看板' },
  { id: 'today', icon: 'list', label: '打开今日任务' },
  { id: 'lock', icon: 'lock', label: '开始健康锁屏' },
] as const;

/** 收起面板。 */
function close(): void {
  void callCommand('window_close');
}

/**
 * 触发一个托盘动作并收起面板。
 *
 * @param id 托盘项 id，与后端 `handle_tray_item` 的分支一致。
 */
async function act(id: string): Promise<void> {
  await callCommand('debug_tray_item', { item: id });
  close();
}

/** 点面板外收起：面板窗口本身是透明的，点空白处即视为离开。 */
function onBackdrop(): void {
  close();
}

let stopEscape: (() => void) | null = null;

onMounted(() => {
  stopEscape = registerEscape(ESCAPE_PRIORITIES.trayMenu, () => {
    close();
    return true;
  });
});

onBeforeUnmount(() => {
  stopEscape?.();
  stopEscape = null;
});
</script>

<template>
  <div class="tray-panel-mask" role="presentation" @click.self="onBackdrop">
    <div class="tray-panel" role="menu" aria-label="托盘菜单">
      <header class="tray-head">
        <span class="tray-mark" aria-hidden="true">简</span>
        <div class="tray-title">
          <strong>简颉桌面助手</strong>
          <span class="tray-status" :data-paused="paused ? 'true' : 'false'">
            <i aria-hidden="true" />
            {{ statusText }}
          </span>
        </div>
      </header>

      <div class="tray-actions">
        <button
          v-for="action in ACTIONS"
          :key="action.id"
          type="button"
          class="tray-item"
          role="menuitem"
          :data-act="`tray-${action.id}`"
          @click="act(action.id)"
        >
          <AppIcon :name="action.icon" :size="14" />
          <span>{{ action.label }}</span>
        </button>
      </div>

      <div class="tray-divider" role="separator"></div>

      <button
        type="button"
        class="tray-item"
        role="menuitem"
        data-act="tray-pause"
        @click="act('pause')"
      >
        <AppIcon :name="paused ? 'play' : 'pause'" :size="14" />
        <span>{{ paused ? '恢复所有提醒' : '暂停所有提醒' }}</span>
      </button>

      <div class="tray-divider" role="separator"></div>

      <button type="button" class="tray-item tray-quit" role="menuitem" data-act="tray-quit" @click="act('quit')">
        <AppIcon name="close" :size="14" />
        <span>退出程序</span>
      </button>
    </div>
  </div>
</template>

<style src="../../styles/tray-panel.css"></style>
