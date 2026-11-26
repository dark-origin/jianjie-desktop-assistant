/**
 * Mock 基准状态。
 *
 * 六个共享域的基准数据（设置、提醒、内容库、看板、今日清单、模板）在
 * `src/api/seed.ts`，与生产环境首次播种共用；本文件只补上 Mock 专有的外壳状态、
 * 调度镜像与播放器视图，拼成联调台使用的完整可变状态。每次调用 `createSeedState()`
 * 都返回全新对象，供重启与 `window.__jjMock.seed()` 回到基准状态。
 */

import type {
  AppConfig,
  LibraryItem,
  NoiseItem,
  PlayerView,
  Reminder,
  SchedulerView,
  SettingsTab,
  VideoModalView,
  WindowName,
} from '../api/types';
import {
  cloneConfig,
  cloneReminders,
  createInitialConfig,
  createSeedLanes,
  createSeedLibrary,
  createSeedReminders,
  createSeedTemplates,
  createSeedToday,
  DEFAULT_VIDEO_ID,
  type SeedLane,
  type SeedTask,
  type SeedTemplate,
} from '../api/seed';
import { DEFAULT_LANE_WIDTH } from '../api/contract';

export {
  APP_VERSION,
  DEFAULT_VIDEO_ID,
  LIBRARY_DIR,
  createInitialConfig,
  createSeedLanes,
  createSeedLibrary,
  createSeedReminders,
  createSeedTemplates,
  createSeedToday,
} from '../api/seed';

/** 种子任务，命名沿用 Mock 内部习惯。 */
export type MockTask = SeedTask;

/** 种子看板分组。 */
export type MockLane = SeedLane;

/** 种子模板。 */
export type MockTemplate = SeedTemplate;

/** 外壳状态（非视图）：联调台当前窗口、当前页签与热键录入项。 */
export interface MockShellState {
  win: WindowName | null;
  settingsTab: SettingsTab;
  hotkeyRecording: NullableHotkeyKey;
}

/** 外壳状态里 `hotkeyRecording` 的取值类型。 */
export type NullableHotkeyKey = 'lockHotkey' | 'pauseHotkey' | 'boardHotkey' | 'taskHotkey' | null;

/** 默认调度视图：未暂停、文字「运行中」。 */
export function createInitialSchedulerView(): SchedulerView {
  return {
    paused: false,
    pauseSource: null,
    pauseStatusText: '运行中',
    menuPauseText: '运行中',
    nextFireAt: {},
  };
}

/** Mock 的全部可变状态。字段名由计划与各模块 handler 共同约定。 */
export interface MockState {
  /** 上次保存的设置。 */
  configSaved: AppConfig;
  /** 编辑中的设置。 */
  configDraft: AppConfig;
  /** 已生效的设置。 */
  configApplied: AppConfig;
  /** 提醒草稿列表。 */
  reminders: Reminder[];
  /** 上次保存的提醒快照。 */
  remindersSaved: Reminder[];
  /** 内容库条目与默认锁屏视频。 */
  library: { items: LibraryItem[]; defaultVideoId: string | null };
  /** 白噪音列表与默认项；内置三条在前，导入项按导入顺序追加。 */
  noise: { items: NoiseItem[]; defaultId: string };
  /** 看板分组、行数与宽度；最大化状态由窗口决定，不在共享数据里。 */
  board: { lanes: MockLane[]; lines: 1 | 2 | 3; laneWidth: number };
  /** 今日任务清单与 Markdown 视图开关。 */
  today: { items: MockTask[]; markdownMode: boolean };
  /** 今日任务模板。 */
  templates: MockTemplate[];
  /** 外壳状态。 */
  shell: MockShellState;
  /** 调度视图的本地缓存，由 `scheduler://changed` 写入。 */
  schedulerView: SchedulerView;
  /** 视频弹窗状态，只在弹窗窗口内使用。 */
  videoModal: VideoModalView;
}

/** 内置白噪音条目：三条内置项在前，导入项由 `noise-import` 追加。 */
export function createBuiltinNoiseItems(): NoiseItem[] {
  return [
    { id: 'builtin-white', name: '白噪音', src: '', builtin: 'white', size: 0 },
    { id: 'builtin-pink', name: '粉红噪音', src: '', builtin: 'pink', size: 0 },
    { id: 'builtin-rain', name: '雨声', src: '', builtin: 'rain', size: 0 },
  ];
}

/**
 * 创建关闭状态的健康锁屏视图。
 *
 * @param volume 初始音量，取设置里的 `volume`
 * @returns 未打开的播放器状态
 */
export function createInitialPlayer(volume = 60): PlayerView {
  return {
    open: false,
    preview: false,
    mode: 'video',
    kicker: '',
    when: '',
    title: '',
    body: '',
    img: '',
    bg: '',
    alt: '',
    mediaTitle: '',
    durationSec: 0,
    elapsedSec: 0,
    playing: false,
    muted: false,
    volume,
    whiteNoise: false,
    noiseItems: createBuiltinNoiseItems(),
    noiseDefaultId: 'builtin-white',
    noiseId: '',
    stageFullscreen: false,
    tasksOpen: true,
    complete: false,
    completeTitle: '',
    completeText: '',
    autoCloseLeft: 0,
    exitHint: '',
    exitButtonText: '',
    videos: [],
    videoIndex: 0,
    videoPlaying: false,
    videoDuration: 0,
    videoElapsed: 0,
    videoHasFile: false,
    exitMethod: 'button',
    cueStart: true,
    cueEnd: true,
    cueVolume: 60,
  };
}

/**
 * 创建关闭状态的视频弹窗视图。
 *
 * @param volume 初始音量，取设置里的 `volume`
 * @returns 未打开的弹窗状态
 */
export function createInitialVideoModal(volume = 60): VideoModalView {
  return {
    open: false,
    itemId: '',
    title: '',
    cover: '',
    alt: '',
    badge: '',
    durationSec: 0,
    elapsedSec: 0,
    playing: false,
    muted: false,
    volume,
    maxed: false,
  };
}

/**
 * 创建完整的 Mock 初始状态。
 *
 * 设置三份副本（saved/draft/applied）内容一致；提醒草稿与保存快照各自独立，避免互相引用。
 *
 * @returns 全新的基准状态
 */
export function createSeedState(): MockState {
  const configSaved = createInitialConfig();
  const reminders = createSeedReminders();
  return {
    configSaved,
    configDraft: cloneConfig(configSaved),
    configApplied: cloneConfig(configSaved),
    reminders,
    remindersSaved: cloneReminders(reminders),
    library: { items: createSeedLibrary(), defaultVideoId: DEFAULT_VIDEO_ID },
    noise: { items: createBuiltinNoiseItems(), defaultId: 'builtin-white' },
    board: { lanes: createSeedLanes(), lines: 2, laneWidth: DEFAULT_LANE_WIDTH },
    today: { items: createSeedToday(), markdownMode: false },
    templates: createSeedTemplates(),
    shell: {
      win: 'settings',
      settingsTab: 'general',
      hotkeyRecording: null,
    },
    schedulerView: createInitialSchedulerView(),
    videoModal: createInitialVideoModal(configSaved.volume),
  };
}
