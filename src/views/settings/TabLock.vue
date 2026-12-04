<script setup lang="ts">
/**
 * 锁屏页签：进入锁屏方式、休息时长与音量、提示音面板、稍后提醒选项。
 *
 * 所有取值都走 `settings` 命令；「预览锁屏」把控制权交给播放器命令，
 * 本页签不判断锁屏如何打开、如何计时。
 */
import { computed, ref, watch } from 'vue';

import { callCommand } from '../../api/commands';
import type { ValueKey } from '../../api/types';
import { useSessionStore } from '../../stores/useSessionStore';
import { useSettingsStore } from '../../stores/useSettingsStore';

const settings = useSettingsStore();
const session = useSessionStore();

/** 当前设置视图；未加载时为 `null`。 */
const view = computed(() => settings.state);
/** 设置取值，模板只在加载后渲染。 */
const config = computed(() => view.value?.config ?? null);

/** 预提醒正文文本域，插入变量后把光标放到变量之后。 */
const preBodyRef = ref<HTMLTextAreaElement | null>(null);

/** 插入变量后的待恢复光标位置。 */
let pendingCaret: number | null = null;

watch(
  () => config.value?.preBody,
  async (text) => {
    if (pendingCaret === null || text === undefined) return;
    const caret = pendingCaret;
    pendingCaret = null;
    preBodyRef.value?.focus();
    preBodyRef.value?.setSelectionRange(caret, caret);
  },
);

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

/**
 * 在预提醒正文的光标处插入 `{remaining}`。
 *
 * 该命令返回的是提醒视图，不能让设置 store 整体替换（会把 config 冲掉），
 * 所以直接发命令，完成后再重新拉一次设置视图。
 */
async function insertRemaining(): Promise<void> {
  const el = preBodyRef.value;
  const caret = el?.selectionStart ?? config.value?.preBody.length ?? 0;
  pendingCaret = caret + '{remaining}'.length;
  try {
    await callCommand('rem-var', { id: '', caret });
  } catch (error) {
    pendingCaret = null;
    console.error('[settings] 插入剩余时间失败', { operation: 'rem-var', caret, error });
    return;
  }
  await settings.load();
}

/** 预览预提醒卡：取一条锁屏提醒走同一套渲染。 */
function previewPrelock(): void {
  void session.dispatch('session_open_preview', { request: { kind: 'prelock' } });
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
        <div class="set-label"><span>锁屏预览</span><p>立刻进入一次 60 秒的锁屏，随时可以退出</p></div>
        <div class="set-control">
          <button type="button" class="btn btn-ghost" data-act="lock-preview" @click="previewLock">预览锁屏</button>
        </div>
      </div>
    </section>

    <section class="panel">
      <h2 class="panel-title">锁屏预提醒</h2>
      <p class="hint" style="padding: 2px 0 11px">
        锁屏开始前先弹一条角落提示：提前时间与文案在这里统一设置，对所有锁屏提醒生效。提前时间为 0 表示不预提醒。
      </p>
      <div class="set-row">
        <div class="set-label"><span>提前时间</span><p>锁屏前多久先弹出预提醒（0–3600 秒）</p></div>
        <div class="set-control">
          <el-input-number
            :model-value="config.advance"
            :min="0"
            :max="3600"
            :step="30"
            :controls="false"
            style="width: 96px"
            data-act="value"
            data-key="advance"
            aria-label="预提醒提前时间（秒）"
            @change="(value: number | undefined) => writeValue('advance', value)"
          />
          <span class="hint">秒</span>
        </div>
      </div>
      <div class="set-row set-row-stack" data-row="pre-body">
        <div class="set-label"><span>预提醒信息</span><p>`{remaining}` 会自动替换成距离锁屏的剩余时间</p></div>
        <div class="set-control set-control-full">
          <div class="md-edit-head">
            <div class="grow" />
            <span class="md-count">{{ config.preBody.length }} 字</span>
            <button
              type="button"
              class="btn btn-quiet btn-sm"
              data-act="rem-var"
              data-var="{remaining}"
              aria-label="在预提醒信息里插入剩余时间"
              @click="insertRemaining"
            >
              插入剩余时间
            </button>
          </div>
          <textarea
            ref="preBodyRef"
            class="textarea"
            rows="3"
            spellcheck="false"
            :value="config.preBody"
            data-act="value"
            data-key="preBody"
            aria-label="锁屏预提醒信息"
            placeholder="锁屏前先弹一条，例如：还有 {remaining}就要休息了。"
            @input="(event: Event) => writeValue('preBody', (event.target as HTMLTextAreaElement).value)"
          />
        </div>
      </div>
      <div class="set-row">
        <div class="set-label"><span>预览预提醒</span><p>用当前提前时间与文案弹一次预提醒卡</p></div>
        <div class="set-control">
          <button type="button" class="btn btn-ghost" data-act="lock-prelock-preview" @click="previewPrelock">预览预提醒</button>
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
