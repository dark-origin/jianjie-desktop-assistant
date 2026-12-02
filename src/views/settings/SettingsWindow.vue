<script setup lang="ts">
/**
 * 设置中心窗口：左侧八个分类 + 底部今日任务入口，右侧页签内容与底部操作栏。
 *
 * 页签由 `ShellView.settingsTab` 决定，界面只负责转发 `settings-tab`；
 * 保存/应用/取消三按钮的可用性完全来自 `SettingsView.dirty`。
 * 配色在这里落到 DOM，因为设置是唯一能改配色的入口，切换后立即生效。
 */
import { computed, ref, watch } from 'vue';

import type { IconName, SettingsTab, ThemeMode } from '../../api/types';
import AppIcon from '../../components/AppIcon.vue';
import WinFrame from '../../components/WinFrame.vue';
import { applyTheme } from '../../composables/useTheme';
import { useSettingsStore } from '../../stores/useSettingsStore';
import { useShellStore } from '../../stores/useShellStore';
import TabBackground from './TabBackground.vue';
import TabData from './TabData.vue';
import TabGeneral from './TabGeneral.vue';
import TabLock from './TabLock.vue';
import TabNoise from './TabNoise.vue';
import TabReminders from './TabReminders.vue';
import TabTodayTpl from './TabTodayTpl.vue';
import TabVideo from './TabVideo.vue';

/** 左侧分类项：核心设置，顺序与原型一致。 */
const NAV: readonly { id: SettingsTab; label: string; icon: IconName }[] = [
  { id: 'general', label: '常规', icon: 'sliders' },
  { id: 'reminders', label: '提醒管理', icon: 'bell' },
  { id: 'lock', label: '锁屏设置', icon: 'lock' },
  { id: 'data', label: '数据', icon: 'data' },
];

/** 内容库三项：在导航底部、分割线与今日任务模板之后集中展示。 */
const NAV_CONTENT: readonly { id: SettingsTab; label: string; icon: IconName }[] = [
  { id: 'video', label: '视频管理', icon: 'video' },
  { id: 'image', label: '图片管理', icon: 'image' },
  { id: 'noise', label: '音频管理', icon: 'wave' },
];

const settings = useSettingsStore();
const shell = useShellStore();

/** 右侧滚动容器，切页签时回到顶部。 */
const scrollRef = ref<HTMLElement | null>(null);

/** 当前页签；外壳视图未加载时按默认「常规」显示。 */
const tab = computed<SettingsTab>(() => shell.state?.settingsTab ?? 'general');
/** 设置视图；未加载时为 `null`。 */
const view = computed(() => settings.state);
/** 是否存在未保存改动。 */
const dirty = computed(() => view.value?.dirty ?? false);

watch(tab, () => {
  if (scrollRef.value) scrollRef.value.scrollTop = 0;
});

watch(
  () => view.value?.config.themeMode,
  (mode) => {
    if (mode) applyTheme(mode as ThemeMode);
  },
  { immediate: true },
);

/**
 * 切换设置页签。
 *
 * @param next 目标页签
 */
function selectTab(next: SettingsTab): void {
  void shell.dispatch('settings-tab', { tab: next });
}

/** 底部「今日任务」入口：打开今日任务窗口（真实窗口与联调台都由原生通道处理）。 */
function openToday(): void {
  void shell.dispatch('window_open', { target: 'today' });
}

/** 底部「任务看板」入口：打开任务看板窗口。 */
function openBoard(): void {
  void shell.dispatch('window_open', { target: 'board' });
}

/** 取消全部未保存改动。 */
function cancel(): void {
  void settings.dispatch('settings-cancel');
}

/** 应用改动（保留未保存标记）。 */
function apply(): void {
  void settings.dispatch('settings-apply');
}

/** 保存改动，刷新保存基线。 */
function save(): void {
  void settings.dispatch('settings-save');
}
</script>

<template>
  <WinFrame label="设置中心" title="设置中心" sub="8 类配置集中管理" window-name="settings">
    <div class="set-layout">
      <nav class="set-nav" id="set-nav" aria-label="设置分类">
        <button
          v-for="item in NAV"
          :key="item.id"
          type="button"
          class="nav-item"
          data-act="settings-tab"
          :data-tab="item.id"
          :aria-current="tab === item.id ? 'true' : 'false'"
          @click="selectTab(item.id)"
        >
          <AppIcon :name="item.icon" :size="16" />
          <span>{{ item.label }}</span>
        </button>
        <div class="nav-note">任务</div>
        <button type="button" class="nav-item" data-act="open-window" data-win="board" aria-current="false" @click="openBoard">
          <AppIcon name="columns" :size="16" />
          <span>任务看板</span>
        </button>
        <button type="button" class="nav-item" data-act="open-window" data-win="tasks" aria-current="false" @click="openToday">
          <AppIcon name="list" :size="16" />
          <span>今日任务</span>
        </button>
        <button type="button" class="nav-item" data-act="settings-tab" data-tab="today" :aria-current="tab === 'today' ? 'true' : 'false'" @click="selectTab('today')">
          <AppIcon name="box" :size="16" />
          <span>今日任务模板</span>
        </button>
        <div class="nav-sep" role="separator" />
        <div class="nav-note">内容库</div>
        <button
          v-for="item in NAV_CONTENT"
          :key="item.id"
          type="button"
          class="nav-item"
          data-act="settings-tab"
          :data-tab="item.id"
          :aria-current="tab === item.id ? 'true' : 'false'"
          @click="selectTab(item.id)"
        >
          <AppIcon :name="item.icon" :size="16" />
          <span>{{ item.label }}</span>
        </button>
      </nav>
      <div class="set-main">
        <div class="set-scroll" id="set-scroll" ref="scrollRef">
          <TabGeneral v-if="tab === 'general'" />
          <TabReminders v-else-if="tab === 'reminders'" />
          <TabLock v-else-if="tab === 'lock'" />
          <TabVideo v-else-if="tab === 'video'" />
          <TabBackground v-else-if="tab === 'image'" />
          <TabNoise v-else-if="tab === 'noise'" />
          <TabTodayTpl v-else-if="tab === 'today'" />
          <TabData v-else-if="tab === 'data'" />
          <TabGeneral v-else />
        </div>
        <div class="set-actions">
          <span class="dirty" :class="{ 'is-hidden': !dirty }" id="dirty"><i />有未保存的修改</span>
          <button type="button" class="btn btn-quiet" data-act="settings-cancel" @click="cancel">取消</button>
          <button type="button" class="btn btn-ghost" data-act="settings-apply" :disabled="!dirty" @click="apply">应用</button>
          <button type="button" class="btn btn-primary" data-act="settings-save" :disabled="!dirty" @click="save">保存</button>
        </div>
      </div>
    </div>
  </WinFrame>
</template>
