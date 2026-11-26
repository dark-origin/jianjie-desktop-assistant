/**
 * @file 预览拼装：挑内容与拼卡片、锁屏视图的纯函数集合。
 *
 * 从旧的 `scheduler.ts` 与 `handlers/player.ts` 抽出，供浏览器替身
 * （`src/mock/native.ts`）与提醒管理的预览入口共用。这里不读写任何全局状态：
 * 上一个随机背景由调用方以参数传入并回写，时钟与倒计时也由调用方提供，
 * 因此同一份输入永远得到同一份输出。
 */
import { POSITION_LABELS, PREVIEW_IMAGE_SEC, PREVIEW_LOCK_SEC } from '../../api/contract';
import { NO_VIDEO, RANDOM_CONTENT } from '../../api/types';
import type {
  AppConfig,
  LibraryItem,
  LockSessionView,
  Reminder,
  ReminderCardView,
} from '../../api/types';
import { scheduleText } from './shared-views';

/** 没有可用背景图时的兜底封面。 */
const FALLBACK_COVER = '/assets/stock/stretch.jpg';

/** 锁屏背景图缺失时的兜底底图。 */
const FALLBACK_LOCK_IMG = '/assets/stock/plant.jpg';

/** 正文里出现该占位符时改用兜底文案，避免把未替换的模板直接显示出来。 */
const REMAINING_TOKEN = '{remaining}';

/** 预览态固定提示：不参与休息计时。 */
const PREVIEW_EXIT_HINT = '预览态可随时按 ESC 退出，不计入休息时长';

/**
 * 提醒与内容库都为空时用于拼锁屏视图的兜底提醒。
 *
 * 只保证字段类型齐全，不参与任何调度；让「没有任何提醒」这一边界仍然能
 * 拼出一份可渲染的锁屏，而不是抛出异常。
 */
const DEFAULT_REMINDER: Reminder = {
  id: '',
  name: '',
  kind: 'lock',
  enabled: true,
  mode: 'interval',
  gap: 45,
  from: '',
  to: '',
  times: [],
  advance: 0,
  title: '',
  preBody: '',
  body: '',
  showVideo: false,
  contentVideo: NO_VIDEO,
  contentBg: '',
  popupHold: 0,
  noiseEnabled: false,
  noiseId: 'default',
};

/** 内容挑选结果：展示形态与选中的视频、背景图。 */
export interface PickResult {
  /** 展示形态：有视频走视频，否则走背景图。 */
  mode: 'video' | 'image';
  /** 选中的视频，背景图模式下为 `null`。 */
  video: LibraryItem | null;
  /** 选中的背景图，内容库里没有图片时为 `null`。 */
  bg: LibraryItem | null;
}

/** 挑选结果附带更新后的随机背景 id，供调用方回写。 */
export interface PickContentResult extends PickResult {
  /** 本次随机挑中的背景 id，未走随机时原样返回入参。 */
  lastRandomBg: string | null;
}

/** 把秒数格式化成 `mm:ss`，与原型 `fmt()` 一致。 */
export function fmtClock(totalSeconds: number): string {
  const seconds = Math.max(0, Math.round(totalSeconds));
  const minutes = Math.floor(seconds / 60);
  return `${String(minutes).padStart(2, '0')}:${String(seconds % 60).padStart(2, '0')}`;
}

/** 把秒数格式化成「3 分 20 秒」，与原型 `fmtSpan()` 一致。 */
export function fmtSpan(totalSeconds: number): string {
  const seconds = Math.max(0, Math.round(totalSeconds));
  const minutes = Math.floor(seconds / 60);
  const rest = seconds % 60;
  if (!minutes) {
    return `${rest} 秒`;
  }
  return `${minutes} 分${rest ? ` ${rest} 秒` : '钟'}`;
}

/**
 * 在图片里随机挑一张，并尽量避开上一次的结果。
 *
 * @param images 内容库里的背景图
 * @param lastRandomBg 上一次随机挑中的背景 id
 * @returns 选中的图片与更新后的随机背景 id
 */
function randomImage(images: LibraryItem[], lastRandomBg: string | null): PickContentResult {
  if (!images.length) {
    return { mode: 'image', video: null, bg: null, lastRandomBg };
  }
  const index = Math.floor(Math.random() * images.length);
  const pick = images[index];
  const repeated = images.length > 1 && pick.id === lastRandomBg;
  const chosen = repeated ? images[(index + 1) % images.length] : pick;
  return { mode: 'image', video: null, bg: chosen, lastRandomBg: chosen.id };
}

/**
 * 按提醒规则挑选内容。
 *
 * 指定了视频或背景就使用指定的；视频未指定回落到默认锁屏视频、再回落到第一条视频；
 * 背景未指定时随机挑选且与上一次不同。`showVideo` 为假、视频选择为 `none`
 * 或内容库里没有视频时走背景图模式。
 *
 * @param reminder 提醒
 * @param config 已生效的设置，提供默认锁屏视频
 * @param library 内容库条目与默认视频 id
 * @param lastRandomBg 上一次随机挑中的背景 id
 * @returns 展示形态、选中的内容与更新后的随机背景 id
 */
export function pickContent(
  reminder: Reminder,
  config: AppConfig,
  library: { items: LibraryItem[]; defaultVideoId: string | null },
  lastRandomBg: string | null,
): PickContentResult {
  const videos = library.items.filter((item) => item.type === 'video');
  const images = library.items.filter((item) => item.type === 'image');

  let video: LibraryItem | null = null;
  if (reminder.showVideo !== false && reminder.contentVideo !== NO_VIDEO) {
    if (reminder.contentVideo && reminder.contentVideo !== RANDOM_CONTENT) {
      video = videos.find((item) => item.id === reminder.contentVideo) ?? null;
    }
    if (!video && config.videoId) {
      video = videos.find((item) => item.id === config.videoId) ?? null;
    }
    video = video ?? videos[0] ?? null;
  }

  let bg: LibraryItem | null = null;
  if (reminder.contentBg && reminder.contentBg !== RANDOM_CONTENT && reminder.contentBg !== NO_VIDEO) {
    bg = images.find((item) => item.id === reminder.contentBg) ?? null;
  }
  if (bg) {
    return { mode: video ? 'video' : 'image', video, bg, lastRandomBg };
  }
  const picked = randomImage(images, lastRandomBg);
  return { mode: video ? 'video' : 'image', video, bg: picked.bg, lastRandomBg: picked.lastRandomBg };
}

/**
 * 拼一张锁屏型的预提醒卡。
 *
 * `preBody` 保留未替换的占位符，供页面按倒计时实时替换；`text` 是打开那一刻
 * 用 `fmtSpan` 替换好的成品。
 *
 * @param reminder 锁屏型提醒
 * @param picked 已挑好的内容
 * @param config 已生效的设置，提供落点与稍后选项
 * @param seconds 倒计时秒数
 * @returns 预提醒卡数据
 */
export function buildPrelockCard(
  reminder: Reminder,
  picked: PickResult,
  config: AppConfig,
  seconds: number,
): ReminderCardView {
  const countdown = Math.max(0, Math.round(seconds));
  const template = String(reminder.preBody || reminder.body || '');
  return {
    kind: 'lock',
    reminderId: reminder.id,
    flag: reminder.name,
    img: picked.video?.cover || picked.bg?.src || FALLBACK_COVER,
    alt: picked.bg?.alt || reminder.title,
    title: reminder.title,
    text: template.replace(/\{remaining\}/g, fmtSpan(countdown)),
    kicker: '锁屏预提醒',
    position: config.position,
    countdownSec: countdown,
    snooze: [...config.snooze],
    videos: [],
    preBody: template,
    positionLabel: POSITION_LABELS[config.position],
    holdSec: 0,
    titleCount: reminder.title.length,
    noiseEnabled: reminder.noiseEnabled,
    noiseId: reminder.noiseId,
  };
}

/**
 * 拼一张弹窗型的提醒卡。
 *
 * @param reminder 弹窗型提醒
 * @param picked 已挑好的内容
 * @param config 已生效的设置，提供落点与稍后选项
 * @param videos 缩略条里要展示的视频
 * @returns 弹窗卡数据，倒计时取「弹出时长」
 */
export function buildPopupCard(
  reminder: Reminder,
  picked: PickResult,
  config: AppConfig,
  videos: LibraryItem[],
): ReminderCardView {
  const hold = Math.max(0, Math.round(reminder.popupHold));
  return {
    kind: 'popup',
    reminderId: reminder.id,
    flag: reminder.name,
    img: picked.bg?.src || picked.video?.cover || FALLBACK_COVER,
    alt: picked.bg?.alt || reminder.title,
    title: reminder.title,
    text: reminder.body,
    kicker: scheduleText(reminder),
    position: config.position,
    countdownSec: hold,
    snooze: [...config.snooze],
    videos,
    preBody: reminder.preBody,
    positionLabel: POSITION_LABELS[config.position],
    holdSec: hold,
    titleCount: reminder.title.length,
    noiseEnabled: reminder.noiseEnabled,
    noiseId: reminder.noiseId,
  };
}

/**
 * 按退出方式生成底部提示文案，与原型 `openPlayer()` 一致。
 *
 * @param config 已生效的设置
 * @returns 五种退出方式各自对应的提示
 */
function exitHintText(config: AppConfig): string {
  const hints: Record<AppConfig['exitMethod'], string> = {
    button: '点击右上角「退出」返回工作现场',
    esc: '按 ESC 退出',
    click: '单击空白处退出',
    doubleClick: '双击空白处退出',
    hotkey: `按 ${config.lockHotkey.join(' + ')} 退出`,
  };
  return hints[config.exitMethod];
}

/** 视频列表把当前视频放到首位，与原型轮播顺序一致。 */
function orderVideos(videos: LibraryItem[], featured: LibraryItem | null): LibraryItem[] {
  if (!featured) {
    return [...videos];
  }
  return [featured, ...videos.filter((item) => item.id !== featured.id)];
}

/**
 * 拼锁屏的公共字段：计时起点、退出提示、提示音与音量。
 *
 * @param preview 是否预览
 * @param config 已生效的设置
 * @returns 锁屏视图里与内容无关的字段
 */
function lockBase(preview: boolean, config: AppConfig): Omit<
  LockSessionView,
  | 'mode'
  | 'kicker'
  | 'when'
  | 'title'
  | 'body'
  | 'img'
  | 'bg'
  | 'alt'
  | 'mediaTitle'
  | 'durationSec'
  | 'videos'
  | 'videoDuration'
  | 'videoHasFile'
> {
  return {
    preview,
    elapsedSec: 0,
    playing: true,
    complete: false,
    completeTitle: '',
    completeText: '',
    autoCloseLeft: 0,
    exitHint: preview ? PREVIEW_EXIT_HINT : exitHintText(config),
    exitButtonText: preview ? '退出预览' : '退出',
    stageFullscreen: false,
    exitMethod: config.exitMethod,
    cueStart: config.cueStart,
    cueEnd: config.cueEnd,
    volume: config.volume,
    cueVolume: config.cueVolume,
    noiseEnabled: false,
    noiseId: 'default',
  };
}

/**
 * 用内容库条目拼试播用的锁屏视图。
 *
 * @param item 内容库条目
 * @param preview 是否预览
 * @param config 已生效的设置
 * @param allVideos 内容库里的全部视频
 * @returns 锁屏视图
 */
function buildItemLockView(
  item: LibraryItem,
  preview: boolean,
  config: AppConfig,
  allVideos: LibraryItem[],
): LockSessionView {
  const isVideo = item.type === 'video';
  const featured = isVideo ? allVideos.find((video) => video.id === item.id) ?? item : null;
  return {
    ...lockBase(preview, config),
    mode: isVideo ? 'video' : 'image',
    kicker: isVideo ? '内容管理试播' : '背景图试播',
    when: isVideo ? `视频 · ${fmtClock(item.duration)}` : '背景图',
    title: item.title,
    body: isVideo ? item.tip : '这张图会作为锁屏背后的整屏底图。',
    img: isVideo ? item.cover : item.src,
    bg: isVideo ? '' : item.src,
    alt: item.alt,
    mediaTitle: item.title,
    durationSec: preview ? (isVideo ? PREVIEW_LOCK_SEC : PREVIEW_IMAGE_SEC) : Math.max(1, config.duration) * 60,
    videos: featured ? orderVideos(allVideos, featured) : [],
    videoDuration: featured?.duration ?? 0,
    videoHasFile: Boolean(featured?.src),
  };
}

/**
 * 用提醒拼正式锁屏的视图。
 *
 * @param reminder 触发本次锁屏的提醒
 * @param preview 是否预览
 * @param config 已生效的设置
 * @param library 内容库条目
 * @returns 锁屏视图
 */
function buildReminderLockView(
  reminder: Reminder,
  preview: boolean,
  config: AppConfig,
  library: { items: LibraryItem[] },
): LockSessionView {
  const picked = pickContent(reminder, config, { items: library.items, defaultVideoId: null }, null);
  const video = picked.video;
  const writing = String(reminder.body || '');
  const fallbackBody = picked.mode === 'image'
    ? '把视线从屏幕移开，慢慢呼吸。'
    : (video?.tip || '跟着视频慢慢活动，把呼吸放慢。');
  const body = writing.includes(REMAINING_TOKEN) ? fallbackBody : writing || fallbackBody;
  const allVideos = library.items.filter((item) => item.type === 'video');
  return {
    ...lockBase(preview, config),
    mode: picked.mode,
    kicker: reminder.name,
    when: picked.mode === 'image' ? '背景图 · 整屏铺满' : `视频 · ${fmtClock(video?.duration ?? 0)}`,
    title: reminder.title,
    body,
    img: picked.mode === 'image' ? (picked.bg?.src ?? FALLBACK_LOCK_IMG) : (video?.cover || picked.bg?.src || ''),
    bg: picked.bg?.src ?? '',
    alt: picked.mode === 'image' ? (picked.bg?.alt ?? '') : (video?.alt ?? ''),
    mediaTitle: picked.mode === 'image' ? (picked.bg?.title ?? '') : (video?.title ?? ''),
    durationSec: preview
      ? (picked.mode === 'image' ? PREVIEW_IMAGE_SEC : PREVIEW_LOCK_SEC)
      : Math.max(1, config.duration) * 60,
    videos: picked.mode === 'video' ? orderVideos(allVideos, video) : [],
    videoDuration: video?.duration ?? 0,
    videoHasFile: Boolean(video?.src),
    noiseEnabled: reminder.noiseEnabled,
    noiseId: reminder.noiseId,
  };
}

/**
 * 拼一份健康锁屏的会话视图。
 *
 * 给了内容库条目就按条目试播（忽略提醒）；否则按提醒与内容库挑选内容。
 * 预览态时长固定为视频 60 秒、背景 45 秒；正式态取 `max(1, 休息时长) × 60`。
 *
 * @param reminder 触发本次锁屏的提醒，可为 `null`
 * @param item 指定试播的内容库条目，可为 `null`
 * @param preview 是否预览
 * @param config 已生效的设置
 * @param library 内容库条目
 * @returns 锁屏会话视图
 */
export function buildLockView(
  reminder: Reminder | null,
  item: LibraryItem | null,
  preview: boolean,
  config: AppConfig,
  library: { items: LibraryItem[] },
): LockSessionView {
  if (item) {
    const allVideos = library.items.filter((entry) => entry.type === 'video');
    return buildItemLockView(item, preview, config, allVideos);
  }
  return buildReminderLockView(reminder ?? DEFAULT_REMINDER, preview, config, library);
}
