/**
 * 提示音与白噪音的 WebAudio 实现。
 *
 * 原型用合成音而非素材文件（原型 3151–3178 行），这里保持同样的做法：休息开始与结束时
 * 各播放一段三音提示；白噪音用循环噪声缓冲真播放（补 5.4「08:384 白噪音无声」）。
 * 音量与开关一律取已生效设置 `configApplied`，草稿里的改动不影响发声。
 *
 * 本模块只在浏览器环境调用；`AudioContext` 不可用时静默返回，不抛错打断界面。
 */
import { state } from './state';

/** 休息开始提示音：C5–E5–G5，上行。 */
const CUE_START = [523.25, 659.25, 783.99];

/** 休息结束提示音：G5–E5–C5，下行。 */
const CUE_END = [783.99, 659.25, 523.25];

/** 单个音符的持续时长（秒）。 */
const NOTE_LENGTH = 0.7;

/** 相邻音符的间隔（秒）。 */
const NOTE_STEP = 0.13;

/** 音符峰值增益，再乘以用户音量比例。 */
const NOTE_PEAK = 0.2;

/** 白噪音在满音量时的增益，避免噪声过响。 */
const NOISE_PEAK = 0.35;

/** 白噪音缓冲时长（秒）。 */
const NOISE_SECONDS = 2;

/** 提示音共用的音频上下文，按需创建。 */
let cueContext: AudioContext | null = null;

/** 白噪音共用的音频上下文，按需创建。 */
let noiseContext: AudioContext | null = null;

/** 当前正在循环的白噪音源。 */
let noiseSource: AudioBufferSourceNode | null = null;

/** 白噪音的增益节点，用于调节音量。 */
let noiseGain: GainNode | null = null;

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
    return null;
  }
  return new Ctor();
}

/**
 * 取提示音上下文，必要时创建并尝试恢复挂起状态。
 *
 * @returns 可用上下文，不支持时为 `null`
 */
function ensureCueContext(): AudioContext | null {
  if (!cueContext || cueContext.state === 'closed') {
    cueContext = createContext();
  }
  if (!cueContext) {
    return null;
  }
  if (cueContext.state === 'suspended') {
    void cueContext.resume().catch((error: unknown) => {
      console.warn('提示音上下文恢复失败', error);
    });
  }
  return cueContext;
}

/**
 * 播放休息开始或结束的提示音。
 *
 * 开关关闭或音量为 0 时直接返回；音符按顺序排入同一时间轴，互不等待。
 *
 * @param kind `start` 为休息开始（上行三音），`end` 为休息结束（下行三音）
 */
export function playCue(kind: 'start' | 'end'): void {
  const config = state.configApplied;
  if (kind === 'start' && !config.cueStart) {
    return;
  }
  if (kind === 'end' && !config.cueEnd) {
    return;
  }
  const volume = clampUnit(config.cueVolume / 100);
  if (volume === 0) {
    return;
  }
  const context = ensureCueContext();
  if (!context) {
    return;
  }

  const notes = kind === 'start' ? CUE_START : CUE_END;
  const startAt = context.currentTime + 0.03;
  notes.forEach((frequency, index) => {
    const oscillator = context.createOscillator();
    const gain = context.createGain();
    const at = startAt + index * NOTE_STEP;
    oscillator.type = 'sine';
    oscillator.frequency.value = frequency;
    gain.gain.setValueAtTime(0.0001, at);
    gain.gain.exponentialRampToValueAtTime(NOTE_PEAK * volume, at + 0.025);
    gain.gain.exponentialRampToValueAtTime(0.0001, at + NOTE_LENGTH - 0.05);
    oscillator.connect(gain);
    gain.connect(context.destination);
    oscillator.start(at);
    oscillator.stop(at + NOTE_LENGTH);
  });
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
      console.warn('白噪音上下文恢复失败', error);
    });
  }
  return noiseContext;
}

/**
 * 生成一段白噪声缓冲。
 *
 * @param context 目标上下文，决定采样率
 * @returns 双声道随机噪声缓冲
 */
function createNoiseBuffer(context: AudioContext): AudioBuffer {
  const length = Math.floor(context.sampleRate * NOISE_SECONDS);
  const buffer = context.createBuffer(1, length, context.sampleRate);
  const channel = buffer.getChannelData(0);
  for (let index = 0; index < length; index += 1) {
    channel[index] = Math.random() * 2 - 1;
  }
  return buffer;
}

/**
 * 开始循环播放白噪音，音量取当前视频音量。
 *
 * 已在播放时先停掉旧的再重新开始，重复调用不会叠加声源。
 */
export function startWhiteNoise(): void {
  const context = ensureNoiseContext();
  if (!context) {
    return;
  }
  stopWhiteNoise();

  const source = context.createBufferSource();
  const gain = context.createGain();
  source.buffer = createNoiseBuffer(context);
  source.loop = true;
  gain.gain.value = NOISE_PEAK * clampUnit(state.configApplied.volume / 100);
  source.connect(gain);
  gain.connect(context.destination);
  source.start();

  noiseSource = source;
  noiseGain = gain;
}

/** 停止白噪音；未在播放时无副作用。 */
export function stopWhiteNoise(): void {
  if (noiseSource) {
    try {
      noiseSource.stop();
    } catch (error) {
      console.warn('白噪音停止失败', error);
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
 * 调整白噪音音量，未在播放时只记录到下次开始。
 *
 * @param volume 0–100 的音量百分比
 */
export function setNoiseVolume(volume: number): void {
  if (!noiseGain) {
    return;
  }
  noiseGain.gain.value = NOISE_PEAK * clampUnit(volume / 100);
}
