/**
 * 白噪音试听的 WebAudio 实现。
 *
 * 白噪音内置三条（白噪 / 粉红 / 雨声）实时合成，用户导入的音频解码后循环播放
 * （补 5.4「08:384 白噪音无声」）。休息提示音与锁屏里的白噪音由 Rust 侧发声
 * （`app/media.rs`），本模块只服务设置中心「白噪音管理」页签的试听。
 *
 * `AudioContext` 不可用时静默返回，不抛错打断界面。
 */
import { convertFileSrc, isTauri } from '@tauri-apps/api/core';
import type { NoiseBuiltin, NoiseItem } from '../api/types';

/** 噪声在满音量时的增益，避免噪声过响。 */
const NOISE_PEAK = 0.35;

/** 循环噪声缓冲时长（秒）。 */
const NOISE_SECONDS = 2;

/** 雨声幅度起伏频率（Hz）：取缓冲时长的整数周期，循环接缝才连续。 */
const RAIN_SWELL_HZ = 0.5;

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
    console.error('[audio] 浏览器不支持 AudioContext，无法试听白噪音', {
      audioContext: typeof window.AudioContext,
      webkitAudioContext: typeof compat.webkitAudioContext,
    });
    return null;
  }
  return new Ctor();
}

/**
 * 取白噪音上下文，必要时创建并恢复。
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
      console.error('[audio] 恢复白噪音 AudioContext 失败', {
        state: noiseContext?.state,
        error,
      });
    });
  }
  return noiseContext;
}

/**
 * 生成一段白噪声缓冲。
 *
 * @param context 目标上下文，决定采样率
 * @returns 单声道随机噪声缓冲
 */
function createWhiteBuffer(context: AudioContext): AudioBuffer {
  const length = Math.floor(context.sampleRate * NOISE_SECONDS);
  const buffer = context.createBuffer(1, length, context.sampleRate);
  const channel = buffer.getChannelData(0);
  for (let index = 0; index < length; index += 1) {
    channel[index] = Math.random() * 2 - 1;
  }
  return buffer;
}

/**
 * 生成一段粉红噪声缓冲：Paul Kellet 滤波把白噪按 -3dB/倍频程压低高频。
 *
 * @param context 目标上下文，决定采样率
 * @returns 单声道粉红噪声缓冲
 */
function createPinkBuffer(context: AudioContext): AudioBuffer {
  const length = Math.floor(context.sampleRate * NOISE_SECONDS);
  const buffer = context.createBuffer(1, length, context.sampleRate);
  const channel = buffer.getChannelData(0);
  let b0 = 0;
  let b1 = 0;
  let b2 = 0;
  let b3 = 0;
  let b4 = 0;
  let b5 = 0;
  let b6 = 0;
  for (let index = 0; index < length; index += 1) {
    const white = Math.random() * 2 - 1;
    b0 = 0.99886 * b0 + white * 0.0555179;
    b1 = 0.99332 * b1 + white * 0.0750759;
    b2 = 0.969 * b2 + white * 0.153852;
    b3 = 0.8665 * b3 + white * 0.3104856;
    b4 = 0.55 * b4 + white * 0.5329522;
    b5 = -0.7616 * b5 - white * 0.016898;
    channel[index] = (b0 + b1 + b2 + b3 + b4 + b5 + b6 + white * 0.5362) * 0.11;
    b6 = white * 0.115926;
  }
  return buffer;
}

/**
 * 生成一段雨声缓冲：白噪声经 1kHz 低通，再叠一层慢速幅度起伏。
 *
 * 起伏频率取 0.5Hz，正好是 2 秒缓冲长度上的一个完整周期，循环接缝处幅度连续，
 * 不会有「每到接缝突然跳一下」的爆音。
 *
 * @param context 目标上下文，决定采样率
 * @returns 单声道雨声缓冲
 */
function createRainBuffer(context: AudioContext): AudioBuffer {
  const rate = context.sampleRate;
  const length = Math.floor(rate * NOISE_SECONDS);
  const buffer = context.createBuffer(1, length, rate);
  const channel = buffer.getChannelData(0);
  const alpha = 1 - Math.exp((-2 * Math.PI * 1000) / rate);
  let low = 0;
  for (let index = 0; index < length; index += 1) {
    const white = Math.random() * 2 - 1;
    low += alpha * (white - low);
    const swell = 0.62 + 0.38 * Math.sin((2 * Math.PI * RAIN_SWELL_HZ * index) / rate);
    channel[index] = Math.max(-1, Math.min(1, low * 3)) * swell;
  }
  return buffer;
}

/**
 * 按内置种类取合成缓冲。
 *
 * @param context 目标上下文
 * @param kind 内置噪声种类
 * @returns 对应种类的循环缓冲
 */
function createBuiltinBuffer(context: AudioContext, kind: NoiseBuiltin): AudioBuffer {
  if (kind === 'pink') {
    return createPinkBuffer(context);
  }
  if (kind === 'rain') {
    return createRainBuffer(context);
  }
  return createWhiteBuffer(context);
}

/**
 * 从几乎无声线性淡入到目标增益。
 *
 * @param gain 噪声增益节点
 * @param at 淡入开始时刻（上下文时间）
 */
function fadeIn(gain: GainNode, at: number): void {
  const target = Math.max(0.0001, NOISE_PEAK * noiseVolume);
  gain.gain.setValueAtTime(0.0001, at);
  gain.gain.linearRampToValueAtTime(target, at + NOISE_FADE_IN_SEC);
}

/** 停掉当前噪声并释放节点，不推进代次。 */
function stopSource(): void {
  if (noiseSource) {
    try {
      noiseSource.stop();
    } catch (error) {
      console.error('[audio] 停止白噪音节点失败', {
        operation: 'AudioBufferSourceNode.stop',
        error,
      });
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
 * 读取导入的音频文件并解码。
 *
 * Tauri 下文件路径需要经 `convertFileSrc` 换成可请求的地址；浏览器里直接用 blob URL。
 *
 * @param context 音频上下文
 * @param src 音频地址
 * @returns 解码后的音频缓冲
 * @throws 请求失败或格式无法解码时抛出
 */
async function loadBuffer(context: AudioContext, src: string): Promise<AudioBuffer> {
  const url = isTauri() ? convertFileSrc(src) : src;
  const response = await fetch(url);
  if (!response.ok) {
    throw new Error(`音频加载失败：HTTP ${response.status}`);
  }
  return context.decodeAudioData(await response.arrayBuffer());
}

/**
 * 播放一条噪声，音量按 0–100 百分比。
 *
 * 内置项直接合成循环缓冲；导入项异步加载解码，解码完成后才开始淡入。切换或停止
 * 会推进代次，旧结果直接丢弃，避免两条音频叠在一起。
 *
 * @param item 噪声条目
 * @param volume 音量百分比，0–100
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

  if (item.builtin) {
    const source = context.createBufferSource();
    source.buffer = createBuiltinBuffer(context, item.builtin);
    source.loop = true;
    source.connect(gain);
    const at = context.currentTime + 0.02;
    source.start(at);
    fadeIn(gain, at);
    noiseSource = source;
    return;
  }

  void loadBuffer(context, item.src)
    .then((buffer) => {
      if (token !== noiseToken || noiseGain !== gain) {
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
      console.error('[audio] 加载或解码白噪音失败', {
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
