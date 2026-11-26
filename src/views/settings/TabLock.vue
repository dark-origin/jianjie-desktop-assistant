<script setup lang="ts">
/**
 * 锁屏页签：进入锁屏方式、休息时长与音量、提示音面板、稍后提醒选项。
 *
 * 所有取值都走 `settings` 命令；「预览锁屏」把控制权交给播放器命令，
 * 本页签不判断锁屏如何打开、如何计时。
 */
import { computed } from 'vue';

import type { ValueKey } from '../../api/types';
import { useSessionStore } from '../../stores/useSessionStore';
import { useSettingsStore } from '../../stores/useSettingsStore';

const settings = useSettingsStore();
const session = useSessionStore();

/** 当前设置视图；未加载时为 `null`。 */
const view = computed(() => settings.state);
/** 设置取值，模板只在加载后渲染。 */
const config = computed(() => view.value?.config ?? null);

/** 退出方式选项，取值与契约一致。 */
const EXIT_METHODS: readonly { value: string; label: string }[] = [
  { value: 'button', label: '点击「退出」' },
  { value: 'esc', label: '按 ESC' },
  { value: 'click', label: '单击画面' },
  { value: 'doubleClick', label: '双击画面' },
  { value: 'hotkey', label: '按热键' },
];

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
 * 写入一个设置取值。
 *
 * @param key 设置键
 * @param value 新值
 */
function writeValue(key: ValueKey, value: unknown): void {
  run('value', { key, value });
}

/**
 * 拖动滑杆时实时写入取值。
 *
 * @param key 设置键
 * @param value 新值
 */
function slideValue(key: ValueKey, value: unknown): void {
  run('value-live', { key, value });
}

/**
 * 切换提示音开关。
 *
 * @param key `cueStart` 或 `cueEnd`
 */
function toggleCue(key: 'cueStart' | 'cueEnd', value: boolean): void {
  run('value-flag', { key, value });
}

/**
 * 修改某个稍后选项的分钟数。
 *
 * @param index 选项下标
 * @param value 新分钟数
 */
function setSnooze(index: number, value: number | undefined): void {
  if (typeof value !== 'number') return;
  run('snooze-set', { index, value });
}

/** 进入一次 60 秒的锁屏预览。 */
function previewLock(): void {
  void session.dispatch('session_open_preview', { request: { kind: 'lock' } });
}
</script>

<template>
  <div v-if="config">
    <section class="panel">
      <h2 class="panel-title">进入锁屏</h2>
      <div class="set-row">
        <div class="set-label"><span>退出方式</span><p>休息结束后回到工作现场的方式</p></div>
        <div class="set-control">
          <el-select
            :model-value="config.exitMethod"
            data-act="value"
            data-key="exitMethod"
            aria-label="退出方式"
            @change="(value: string) => writeValue('exitMethod', value)"
          >
            <el-option v-for="item in EXIT_METHODS" :key="item.value" :value="item.value" :label="item.label" />
          </el-select>
        </div>
      </div>
      <div class="set-row">
        <div class="set-label"><span>锁屏预览</span><p>立刻进入一次 60 秒的锁屏，随时可以退出</p></div>
        <div class="set-control">
          <button type="button" class="btn btn-ghost" data-act="lock-preview" @click="previewLock">预览锁屏</button>
        </div>
      </div>
    </section>

    <section class="panel">
      <h2 class="panel-title">时长与声音</h2>
      <div class="set-row">
        <div class="set-label"><span>休息时长</span><p>到点自动结束并回到工作现场（1–180 分钟）</p></div>
        <div class="set-control">
          <el-input-number
            :model-value="config.duration"
            :min="1"
            :max="180"
            :step="1"
            step-strictly
            :controls="false"
            style="width: 88px; text-align: center"
            data-act="value"
            data-key="duration"
            aria-label="休息时长（分钟）"
            @change="(value: number | undefined) => writeValue('duration', value)"
          />
          <span class="hint">分钟</span>
        </div>
      </div>
      <div class="set-row">
        <div class="set-label"><span>默认音量</span><p>每次休息开始时的音量，播放中还能单独调整本次音量</p></div>
        <div class="set-control">
          <div class="range-wrap">
            <el-slider
              :model-value="config.volume"
              :min="0"
              :max="100"
              :step="5"
              style="width: 160px"
              data-act="value-live"
              data-key="volume"
              aria-label="默认音量"
              @input="(value: number) => slideValue('volume', value)"
            />
            <output class="range-val">{{ config.volume }}%</output>
          </div>
        </div>
      </div>
    </section>

    <section class="panel">
      <h2 class="panel-title">提示音与音量</h2>
      <p class="hint" style="padding: 2px 0 11px">
        锁屏开始与结束各播一次提示音，音量同时作用于锁屏和弹窗的提示音；0 为静音。
      </p>
      <div class="set-row">
        <div class="set-label"><span>锁屏开始提示音</span><p>进入锁屏时播放的提示音</p></div>
        <div class="set-control">
          <div class="ctl-inline">
            <el-switch
              :model-value="config.cueStart"
              data-act="value-flag"
              data-key="cueStart"
              aria-label="锁屏开始提示音"
              @change="(value: boolean) => toggleCue('cueStart', value)"
            />
            <button type="button" class="btn btn-quiet btn-sm" data-act="cue-play" data-kind="start" @click="run('cue-play', { kind: 'start' })">
              试听
            </button>
          </div>
        </div>
      </div>
      <div class="set-row">
        <div class="set-label"><span>锁屏结束提示音</span><p>退出锁屏时播放的提示音</p></div>
        <div class="set-control">
          <div class="ctl-inline">
            <el-switch
              :model-value="config.cueEnd"
              data-act="value-flag"
              data-key="cueEnd"
              aria-label="锁屏结束提示音"
              @change="(value: boolean) => toggleCue('cueEnd', value)"
            />
            <button type="button" class="btn btn-quiet btn-sm" data-act="cue-play" data-kind="end" @click="run('cue-play', { kind: 'end' })">
              试听
            </button>
          </div>
        </div>
      </div>
      <div class="set-row">
        <div class="set-label"><span>提醒音量</span><p>调整提示音大小</p></div>
        <div class="set-control">
          <div class="range-wrap">
            <el-slider
              :model-value="config.cueVolume"
              :min="0"
              :max="100"
              :step="5"
              style="width: 160px"
              data-act="value-live"
              data-key="cueVolume"
              aria-label="提醒音量"
              @input="(value: number) => slideValue('cueVolume', value)"
            />
            <output class="range-val">{{ config.cueVolume }}%</output>
          </div>
        </div>
      </div>
    </section>

    <section class="panel">
      <h2 class="panel-title">稍后提醒</h2>
      <p class="hint" style="padding: 2px 0 11px">
        锁屏与预提醒里会出现这些选项，点一下即可把这次休息往后推（1–120 分钟，最多 6 个）。
      </p>
      <div class="snooze-rows">
        <div v-for="(minutes, index) in config.snooze" :key="index" class="snooze-cell">
          <el-input-number
            :model-value="minutes"
            :min="1"
            :max="120"
            :step="1"
            step-strictly
            :controls="false"
            style="width: 76px"
            data-act="snooze-set"
            :data-index="index"
            :aria-label="`第 ${index + 1} 个稍后选项，单位分钟`"
            @change="(value: number | undefined) => setSnooze(index, value)"
          />
          <button
            type="button"
            class="icon-btn snooze-x"
            data-act="snooze-del"
            :data-index="index"
            :aria-label="`删除 ${minutes} 分钟`"
            @click="run('snooze-del', { index })"
          >
            <svg class="od-icon" style="--od-icon-size: 11px" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" aria-hidden="true">
              <path d="M6 6l12 12M18 6L6 18" />
            </svg>
          </button>
        </div>
      </div>
      <div class="panel-foot" style="padding: 11px 0 0">
        <button type="button" class="btn btn-ghost btn-sm" data-act="snooze-add" @click="run('snooze-add')">添加选项</button>
        <button type="button" class="btn btn-quiet btn-sm" data-act="snooze-reset" @click="run('snooze-reset')">恢复默认</button>
      </div>
    </section>
  </div>
</template>
