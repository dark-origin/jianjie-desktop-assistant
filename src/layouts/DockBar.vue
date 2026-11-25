<script setup lang="ts">
/**
 * 桌面外壳：舞台上的三个主窗口 + 底部任务栏。
 *
 * 三个窗口用 `v-show` 叠放并保留各自内部状态（滚动位置、输入内容），
 * 与原型一致；哪个窗口可见完全由 `ShellView.win` 决定，界面不自行判断。
 * 任务栏右侧的暂停胶囊、时钟与托盘圆点也全部读外壳视图。
 */
import { computed } from 'vue';

import type { WindowName } from '../api/types';
import { useClock } from '../composables/useClock';
import { useShellStore } from '../stores/useShellStore';
import BoardWindow from '../views/board/BoardWindow.vue';
import SettingsWindow from '../views/settings/SettingsWindow.vue';
import TodayWindow from '../views/today/TodayWindow.vue';

const shell = useShellStore();
const clock = useClock();

/** 外壳视图；未加载时为 `null`，模板按「全部收起」显示。 */
const view = computed(() => shell.state);
/**
 * 当前打开的主窗口。
 *
 * 视图尚未拉取时先展示默认的设置中心，避免启动瞬间只剩空桌面；
 * 一旦外壳视图到位，显示完全由 `win` 决定（收起时为 `null`，三个入口都不高亮）。
 */
const currentWin = computed<WindowName | null>(() => {
  if (!view.value) return 'settings';
  return view.value.win;
});
/** 是否处于退出态：桌面与任务栏整体隐去，只留退出卡片。 */
const appQuit = computed(() => view.value?.appQuit ?? false);
/** 提醒是否暂停，决定胶囊是否出现。 */
const paused = computed(() => view.value?.paused ?? false);
/** 暂停胶囊文案。 */
const pillText = computed(() => view.value?.pillText ?? '');
/** 托盘圆点状态。 */
const dotState = computed(() => view.value?.dotState ?? 'normal');
/** 页面预览菜单是否展开。 */
const previewOpen = computed(() => view.value?.previewMenuOpen ?? false);
/** 看板是否最大化。 */
const boardMaxed = computed(() => view.value?.boardMaxed ?? false);

/**
 * 打开一个主窗口。
 *
 * @param win 目标窗口。
 */
function openWindow(win: WindowName): void {
  void shell.dispatch('open-window', { win });
}

/** 切换页面预览菜单。 */
function togglePreview(): void {
  void shell.dispatch('dock-preview');
}

/** 点暂停胶囊：恢复提醒调度。 */
function resumeReminders(): void {
  void shell.dispatch('resume-reminders');
}

/** 点托盘按钮：菜单已开先收起，否则打开设置中心。 */
function clickTray(): void {
  void shell.dispatch('tray-click');
}

/** 右键托盘按钮：打开托盘菜单（已开时收起）。 */
function openTrayMenu(): void {
  void shell.dispatch('tray-click', { menu: true });
}

/**
 * 托盘按钮上的键盘操作：Shift+F10 打开托盘菜单。
 *
 * @param event 键盘事件
 */
function trayKeydown(event: KeyboardEvent): void {
  if (event.key === 'F10' && event.shiftKey) {
    event.preventDefault();
    openTrayMenu();
  }
}
</script>

<template>
  <div id="desktop" v-show="!appQuit">
    <div class="stage" id="stage">
      <SettingsWindow v-show="currentWin === 'settings'" />
      <BoardWindow v-show="currentWin === 'board'" :data-max="boardMaxed" />
      <TodayWindow v-show="currentWin === 'today'" />
    </div>

    <div class="dock" id="dock">
      <div class="dock-brand"><span class="app-mark" aria-hidden="true">简</span><span>简颉</span></div>
      <div class="dock-sep" aria-hidden="true" />

      <button
        type="button"
        class="dock-app"
        data-act="open-window"
        data-win="settings"
        id="dock-settings"
        :aria-current="currentWin === 'settings' ? 'true' : 'false'"
        @click="openWindow('settings')"
      >
        <svg
          class="od-icon"
          style="--od-icon-size: 16px"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.75"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="M4 7h8M16 7h4M4 12h3M11 12h9M4 17h10M18 17h2" />
          <circle cx="14" cy="7" r="2" />
          <circle cx="9" cy="12" r="2" />
          <circle cx="16" cy="17" r="2" />
        </svg>
        <span>设置中心</span>
      </button>

      <button
        type="button"
        class="dock-app"
        data-act="open-window"
        data-win="board"
        id="dock-board"
        :aria-current="currentWin === 'board' ? 'true' : 'false'"
        @click="openWindow('board')"
      >
        <svg
          class="od-icon"
          style="--od-icon-size: 16px"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.75"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <rect x="3.5" y="4" width="4.6" height="16" rx="1.4" />
          <rect x="9.7" y="4" width="4.6" height="11" rx="1.4" />
          <rect x="15.9" y="4" width="4.6" height="14" rx="1.4" />
        </svg>
        <span>计划看板</span>
      </button>

      <button
        type="button"
        class="dock-app"
        data-act="open-window"
        data-win="tasks"
        id="dock-tasks"
        :aria-current="currentWin === 'today' ? 'true' : 'false'"
        @click="openWindow('today')"
      >
        <svg
          class="od-icon"
          style="--od-icon-size: 16px"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.75"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="M9 6.5h11M9 12h11M9 17.5h11" />
          <circle cx="4.5" cy="6.5" r="1.1" />
          <circle cx="4.5" cy="12" r="1.1" />
          <circle cx="4.5" cy="17.5" r="1.1" />
        </svg>
        <span>今日任务</span>
      </button>

      <div class="dock-slot">
        <button
          type="button"
          class="dock-app"
          data-act="dock-preview"
          id="dock-preview"
          aria-haspopup="menu"
          :aria-expanded="previewOpen ? 'true' : 'false'"
          aria-controls="dock-preview-menu"
          @click="togglePreview"
        >
          <svg
            class="od-icon"
            style="--od-icon-size: 16px"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.75"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <rect x="3" y="4.5" width="18" height="12" rx="2" />
            <path d="M10.2 8.4l4 2.6-4 2.6z" />
            <path d="M9 20h6" />
          </svg>
          <span>页面预览</span>
        </button>
      </div>

      <div class="dock-right">
        <button
          v-show="paused"
          type="button"
          class="dock-pill"
          id="pause-pill"
          data-act="resume-reminders"
          @click="resumeReminders"
        >
          <svg
            class="od-icon"
            style="--od-icon-size: 12px"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            aria-hidden="true"
          >
            <path d="M9 5v14M15 5v14" />
          </svg>
          <span id="pause-pill-text">{{ pillText }}</span>
        </button>
        <span class="dock-clock" id="dock-clock">{{ clock }}</span>
        <button
          type="button"
          class="tray-btn"
          id="tray-btn"
          :data-state="dotState"
          data-act="tray-click"
          aria-haspopup="menu"
          aria-label="简颉托盘图标，回车打开设置中心，Shift+F10 打开菜单"
          @click="clickTray"
          @contextmenu.prevent="openTrayMenu"
          @keydown="trayKeydown"
        >
          <svg
            class="od-icon"
            style="--od-icon-size: 19px"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.75"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <path
              d="M12 4.5c2.4-2 6.5-1 7.2 2.5.6 3-2.1 5-4.6 6.6l-1.4 1c-1.3.9-2.4 2-2.4 3.4 0 1.8 1.5 2.9 3.2 2.6"
            />
            <path d="M8 6.2C6 5.6 4.2 6.8 4 8.6c-.2 2.3 2.3 3.6 4.6 3.6" />
          </svg>
          <span class="tray-dot" aria-hidden="true" />
        </button>
      </div>
    </div>
  </div>
</template>
