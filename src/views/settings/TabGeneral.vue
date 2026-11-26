<script setup lang="ts">
/**
 * 常规页签：启动、外观、全局热键、暂停全部提醒、语言与版本五个分区。
 *
 * 控件一律把改动交给 `settings` 命令，页面上看到的文字与开关状态都来自设置视图；
 * 热键录入只做「收键 → 交给 hotkey-set」，合法性判断在 Mock 里。
 */
import { computed, ref } from 'vue';

import { POSITION_LABELS } from '../../api/contract';
import type { FlagKey, HotkeyKey, PopupPosition, ValueKey } from '../../api/types';
import { useHotkeyCapture } from '../../composables/useHotkeyCapture';
import { useSettingsStore } from '../../stores/useSettingsStore';

const settings = useSettingsStore();

/** 当前设置视图；未加载时为 `null`。 */
const view = computed(() => settings.state);
/** 设置取值，模板只在加载后渲染。 */
const config = computed(() => view.value?.config ?? null);

/** 配色分段的实际取值与文案。 */
const THEME_OPTIONS: readonly { value: string; label: string }[] = [
  { value: 'light', label: '浅色' },
  { value: 'dark', label: '深色' },
  { value: 'system', label: '跟随系统' },
];
/** 弹窗位置的选项顺序，与原型下拉一致。 */
const POSITIONS: readonly PopupPosition[] = ['bottomRight', 'bottomLeft', 'topRight', 'topLeft', 'center'];
/** 界面语言选项。 */
const LANGS: readonly { value: string; label: string }[] = [
  { value: 'zh-CN', label: '简体中文' },
  { value: 'ja-JP', label: '日本語' },
  { value: 'en-US', label: 'English' },
];
/** 托盘图标风格。 */
const TRAY_STYLES: readonly { value: string; label: string }[] = [
  { value: 'color', label: '彩色' },
  { value: 'mono', label: '单色' },
];
/** 四个热键项与它们的说明。 */
const HOTKEYS: readonly { key: HotkeyKey; label: string; help: string }[] = [
  { key: 'lockHotkey', label: '立即开始锁屏', help: '任意界面按下即进入健康锁屏' },
  { key: 'pauseHotkey', label: '暂停全部提醒', help: '按一次暂停所有弹窗、锁屏与提醒，再按一次恢复' },
  { key: 'boardHotkey', label: '打开计划看板', help: '在任意界面唤出四列看板，窗口已打开时置顶' },
  { key: 'taskHotkey', label: '打开今日任务', help: '从任意界面直达今日待办与已完成清单' },
];

/** 正在录入的热键项；录入态只属于本窗口，切换页签后丢弃。 */
const recording = ref<HotkeyKey | null>(null);

/**
 * 执行一个设置命令。
 *
 * @param name 命令 id
 * @param args 命令入参
 */
function run(name: string, args: Record<string, unknown> = {}): void {
  void settings.dispatch(name, args);
}

/**
 * 切换布尔开关。
 *
 * @param key 开关键
 */
function toggleFlag(key: FlagKey): void {
  run('flag', { key });
}

/**
 * 写入一个设置取值。
 *
 * @param key 设置键
 * @param value 新值
 */
function writeValue(key: ValueKey, value: unknown): void {
  run('value', { key, value });
}

/**
 * 写入选中的分段值（配色）。
 *
 * @param value 配色模式
 */
function pickTheme(value: string): void {
  run('value-press', { key: 'themeMode', value });
}

/**
 * 开始录入某组热键。
 *
 * @param key 热键键
 */
function startHotkey(key: HotkeyKey): void {
  recording.value = key;
  run('hotkey', { key });
}

/** 录入状态：Esc 取消，其余组合键交给 hotkey-set。 */
useHotkeyCapture({
  recording,
  onSet: (key, parts) => {
    recording.value = null;
    run('hotkey-set', { key, parts });
  },
  onCancel: () => {
    recording.value = null;
    run('hotkey-cancel');
  },
});
</script>

<template>
  <div v-if="config">
    <section class="panel">
      <h2 class="panel-title">启动</h2>
      <div class="set-row">
        <div class="set-label"><span>开机自启</span><p>开机后自动启动简颉</p></div>
        <div class="set-control">
          <el-switch :model-value="config.autoStart" data-act="flag" data-key="autoStart" @change="toggleFlag('autoStart')" />
        </div>
      </div>
      <div class="set-row">
        <div class="set-label"><span>启动后仅在托盘运行</span><p>关掉开机自启时不可用</p></div>
        <div class="set-control">
          <el-switch
            :model-value="config.trayOnly"
            data-act="flag"
            data-key="trayOnly"
            :disabled="!config.autoStart"
            @change="toggleFlag('trayOnly')"
          />
        </div>
      </div>
    </section>

    <section class="panel">
      <h2 class="panel-title">外观</h2>
      <div class="set-row">
        <div class="set-label"><span>配色</span><p>影响所有原生窗口</p></div>
        <div class="set-control">
          <div class="seg" role="group" aria-label="主题">
            <button
              v-for="item in THEME_OPTIONS"
              :key="item.value"
              type="button"
              data-act="value-press"
              data-key="themeMode"
              :data-value="item.value"
              :aria-pressed="config.themeMode === item.value ? 'true' : 'false'"
              @click="pickTheme(item.value)"
            >
              {{ item.label }}
            </button>
          </div>
        </div>
      </div>
      <div class="set-row">
        <div class="set-label"><span>弹窗位置</span><p>预提醒与提示条共用这个位置</p></div>
        <div class="set-control">
          <el-select
            :model-value="config.position"
            data-act="value"
            data-key="position"
            aria-label="弹窗位置"
            @change="(value: string) => writeValue('position', value)"
          >
            <el-option v-for="pos in POSITIONS" :key="pos" :value="pos" :label="POSITION_LABELS[pos]" />
          </el-select>
        </div>
      </div>
      <div class="set-row">
        <div class="set-label"><span>托盘图标</span><p>单色图标跟随系统深色任务栏</p></div>
        <div class="set-control">
          <el-select
            :model-value="config.trayStyle"
            data-act="value"
            data-key="trayStyle"
            aria-label="托盘图标"
            @change="(value: string) => writeValue('trayStyle', value)"
          >
            <el-option v-for="item in TRAY_STYLES" :key="item.value" :value="item.value" :label="item.label" />
          </el-select>
        </div>
      </div>
    </section>

    <section class="panel">
      <h2 class="panel-title">全局热键</h2>
      <div v-for="item in HOTKEYS" :key="item.key" class="set-row">
        <div class="set-label"><span>{{ item.label }}</span><p>{{ item.help }}</p></div>
        <div class="set-control">
          <button
            type="button"
            class="hotkey"
            data-act="hotkey"
            :data-key="item.key"
            :data-capturing="recording === item.key ? 'true' : 'false'"
            :aria-label="item.label + '热键，点击重新录入'"
            @click="startHotkey(item.key)"
          >
            <template v-for="(part, index) in config[item.key]" :key="part + index">
              <kbd v-if="index > 0" aria-hidden="true">+</kbd>
              <kbd>{{ part }}</kbd>
            </template>
          </button>
        </div>
      </div>
      <p class="hint" style="padding: 8px 0 12px">点击热键区域后直接按下组合键，Esc 取消录入。与其他应用冲突时会提示重新设置。</p>
    </section>

    <section class="panel">
      <h2 class="panel-title">暂停全部提醒</h2>
      <p class="hint" style="padding: 2px 0 6px">
        暂停期间所有弹窗、锁屏与提醒都不会触发。手动按热键或托盘可以随时暂停与恢复；全屏播放时会自动暂停，退出全屏后恢复。
      </p>
      <div class="set-row">
        <div class="set-label"><span>当前状态</span><p>随时可以手动暂停或恢复</p></div>
        <div class="set-control">
          <span class="hint" id="pause-status">{{ view?.pauseStatusText ?? '运行中' }}</span>
          <button type="button" class="btn btn-ghost btn-sm" data-act="pause-toggle" @click="run('pause-toggle')">暂停 / 恢复</button>
        </div>
      </div>
      <div class="set-row">
        <div class="set-label"><span>按时段自动暂停</span><p>到点自动暂停，时段结束后自动恢复，支持跨夜</p></div>
        <div class="set-control">
          <el-switch :model-value="config.pauseWindow" data-act="flag" data-key="pauseWindow" @change="toggleFlag('pauseWindow')" />
        </div>
      </div>
      <div v-if="config.pauseWindow" class="set-row" data-row="pause-window">
        <div class="set-label"><span>暂停时段</span><p>例如 22:00 至 08:00，只在这段时间内静音</p></div>
        <div class="set-control">
          <div style="display: flex; align-items: center; gap: 8px">
            <el-time-select
              :model-value="config.pauseFrom"
              style="width: 112px"
              data-act="value"
              data-key="pauseFrom"
              aria-label="暂停开始时间"
              start="00:00"
              step="00:30"
              end="23:30"
              @change="(value: string) => writeValue('pauseFrom', value)"
            />
            <span class="hint">至</span>
            <el-time-select
              :model-value="config.pauseTo"
              style="width: 112px"
              data-act="value"
              data-key="pauseTo"
              aria-label="暂停结束时间"
              start="00:00"
              step="00:30"
              end="23:30"
              @change="(value: string) => writeValue('pauseTo', value)"
            />
          </div>
        </div>
      </div>
    </section>

    <section class="panel">
      <h2 class="panel-title">语言与版本</h2>
      <div class="set-row">
        <div class="set-label"><span>界面语言</span><p>多语言界面将在后续版本逐步覆盖，当前先保存你的选择</p></div>
        <div class="set-control">
          <el-select
            :model-value="config.lang"
            data-act="value"
            data-key="lang"
            aria-label="界面语言"
            @change="(value: string) => writeValue('lang', value)"
          >
            <el-option v-for="item in LANGS" :key="item.value" :value="item.value" :label="item.label" />
          </el-select>
        </div>
      </div>
      <div class="set-row">
        <div class="set-label"><span>当前版本</span><p>简颉 {{ view?.version }} · 上次检查：今天 09:12</p></div>
        <div class="set-control">
          <button type="button" class="btn btn-ghost" data-act="check-update" @click="run('check-update')">检查更新</button>
        </div>
      </div>
    </section>
  </div>
</template>
