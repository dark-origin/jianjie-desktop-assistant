/**
 * 音频试听的 WebAudio 实现：用户导入的音频解码后循环播放。
 *
 * 休息提示音与锁屏里的音频由 Rust 侧发声（`app/media.rs`），本模块只服务
 * 设置中心「音频管理」页签的试听。
 *
 * `AudioContext` 不可用时静默返回，不抛错打断界面。
 */
import { convertFileSrc, isTauri } from '@tauri-apps/api/core';
import type { NoiseItem } from '../api/types';

/** 噪声淡入时长（秒）：从几乎无声升到目标音量。 */
const NOISE_FADE_IN_SEC = 1.5;

/** 噪声共用的音频上下文，按需创建。 */
let noiseContext: AudioContext | null = null;

/** 当前正在循环的噪声源。 */
let noiseSource: AudioBufferSourceNode | null = null;

/** 噪声的增益节点，用于调节音量。 */
let noiseGain: GainNode | null = null;

/** 当前噪声音量，0–1；导入音频加载完成时用它计算淡入终点。 */
let noiseVolume = 0;

/** 播放代次：切换或停止时加一，异步加载返回时与当前值不一致就丢弃。 */
let noiseToken = 0;

/** 把取值夹到 0–1。 */
function clampUnit(value: number): number {
  if (!Number.isFinite(value) || value <= 0) {
    return 0;
  }
  return value > 1 ? 1 : value;
}

/**
 * 创建一个音频上下文，兼容旧版 `webkitAudioContext`。
 *
 * @returns 可用的上下文，浏览器不支持时为 `null`
 */
function createContext(): AudioContext | null {
  const compat = window as unknown as { webkitAudioContext?: typeof AudioContext };
  const Ctor = window.AudioContext ?? compat.webkitAudioContext;
  if (!Ctor) {
    console.error('[audio] 浏览器不支持 AudioContext，无法试听音频', {
      audioContext: typeof window.AudioContext,
      webkitAudioContext: typeof compat.webkitAudioContext,
    });
    return null;
  }
  return new Ctor();
}

/**
 * 取试听上下文，必要时创建并恢复。
 *
 * @returns 可用上下文，不支持时为 `null`
 */
function ensureNoiseContext(): AudioContext | null {
  if (!noiseContext || noiseContext.state === 'closed') {
    noiseContext = createContext();
  }
  if (!noiseContext) {
    return null;
  }
  if (noiseContext.state === 'suspended') {
    void noiseContext.resume().catch((error: unknown) => {
      console.error('[audio] 恢复试听 AudioContext 失败', {
        state: noiseContext?.state,
        error,
      });
    });
  }
  return noiseContext;
}

/**
 * 拉取并解码音频文件；非 Tauri 环境或解码失败返回 `null`。
 *
 * @param context 目标上下文
 * @param src 音频地址
 */
async function loadBuffer(context: AudioContext, src: string): Promise<AudioBuffer | null> {
  if (!src) {
    return null;
  }
  const url = isTauri() ? convertFileSrc(src) : src;
  const response = await fetch(url);
  if (!response.ok) {
    throw new Error(`HTTP ${response.status}`);
  }
  const data = await response.arrayBuffer();
  return context.decodeAudioData(data);
}

/**
 * 线性淡入到目标音量。
 *
 * @param gain 增益节点
 * @param at 开始时刻
 */
function fadeIn(gain: GainNode, at: number): void {
  const target = Math.max(0.0001, noiseVolume);
  gain.gain.setValueAtTime(0.0001, at);
  gain.gain.linearRampToValueAtTime(target, at + NOISE_FADE_IN_SEC);
}

/** 停掉当前噪声源并释放；未在播放时无副作用。 */
function stopSource(): void {
  if (noiseSource) {
    try {
      noiseSource.stop();
    } catch (error: unknown) {
      console.warn('[audio] 停止噪声源失败', error);
    }
    noiseSource.disconnect();
    noiseSource = null;
  }
  if (noiseGain) {
    noiseGain.disconnect();
    noiseGain = null;
  }
}

/**
 * 循环播放一条音频声源。
 *
 * @param item 被试听的声源
 * @param volume 试听音量，0–100
 */
export function playNoiseItem(item: NoiseItem, volume: number): void {
  const context = ensureNoiseContext();
  if (!context) {
    return;
  }
  stopNoisePlayer();
  const token = noiseToken;
  noiseVolume = clampUnit(volume / 100);

  const gain = context.createGain();
  gain.gain.value = 0.0001;
  gain.connect(context.destination);
  noiseGain = gain;

  void loadBuffer(context, item.src)
    .then((buffer) => {
      if (!buffer || token !== noiseToken || noiseGain !== gain) {
        return;
      }
      const source = context.createBufferSource();
      source.buffer = buffer;
      source.loop = true;
      source.connect(gain);
      const at = context.currentTime + 0.02;
      source.start(at);
      fadeIn(gain, at);
      noiseSource = source;
    })
    .catch((error: unknown) => {
      if (token !== noiseToken) {
        return;
      }
      console.error('[audio] 加载或解码音频失败', {
        itemId: item.id,
        source: item.src,
        error,
      });
      stopNoisePlayer();
    });
}

/** 停止噪声并释放节点；未在播放时无副作用。 */
export function stopNoisePlayer(): void {
  noiseToken += 1;
  stopSource();
}
