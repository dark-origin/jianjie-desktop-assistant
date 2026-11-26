/**
 * 基准数据：六个共享域的首次播种内容。
 *
 * Rust 侧首次启动时没有存档，由前端 `data_init` 把这份基准交给后端落盘
 * （见 `src/api/bootstrap.ts`）；浏览器 Mock 的初始状态也由这里的构造函数拼成，
 * 两边共用同一份数据，避免基准漂移。
 *
 * 文案与内容逐项照搬原型（REMINDER_SEED、BOARD、TODAY、LIB、TODAY_TEMPLATE_SEED），
 * 每次调用都返回全新对象。
 */
import {
  NO_VIDEO,
  RANDOM_CONTENT,
  type AppConfig,
  type Id,
  type LaneMode,
  type LibraryItem,
  type Reminder,
  type SharedData,
  type TaskItem,
  type TaskLevel,
} from './types';
import { DEFAULT_LANE_WIDTH, LANE_COLORS } from './contract';

/** 应用版本号，界面「当前版本」与更新提示共用。 */
export const APP_VERSION = '1.4.2';

/** 内容文件夹路径（系统能力接入前只读展示）。 */
export const LIBRARY_DIR = 'C:\\Users\\你\\Documents\\简颉\\library';

/** 默认锁屏视频 id，种子数据里绑定 v1。 */
export const DEFAULT_VIDEO_ID = 'v1';

/** 种子任务。在 `TaskItem` 基础上保留原型里的优先级、截止日期与标签，界面暂不展示。 */
export interface SeedTask extends TaskItem {
  /** 优先级，原型展示用，当前仅存储。 */
  pri?: 'high' | 'mid' | 'low';
  /** 截止日期，`YYYY-MM-DD`，空串表示无。 */
  due?: string;
  /** 标签。 */
  tags?: string[];
}

/** 种子看板分组。任务为存储结构，子任务进度由视图层计算。 */
export interface SeedLane {
  id: Id;
  name: string;
  color: string;
  row: number;
  folded: boolean;
  mode: LaneMode;
  tasks: SeedTask[];
}

/** 种子模板，条目一律带 id（计划 3.7.1「05:262」）。 */
export interface SeedTemplate {
  id: Id;
  name: string;
  items: SeedTask[];
}

/**
 * 创建设置默认值。
 *
 * 取值来源为原型 1361–1367 行的 `S.flags` / `S.vals`；`exitMethod` 按测试用例 02:108
 * 取「点击退出」，`duration` 由字符串转成分钟数。
 *
 * @returns 全新的默认设置对象
 */
export function createInitialConfig(): AppConfig {
  return {
    autoStart: true,
    trayOnly: true,
    pauseWindow: false,
    cueStart: true,
    cueEnd: true,
    lang: 'zh-CN',
    themeMode: 'light',
    trayStyle: 'color',
    position: 'bottomRight',
    lockHotkey: ['Ctrl', 'Alt', 'L'],
    pauseHotkey: ['Ctrl', 'Alt', 'P'],
    boardHotkey: ['Ctrl', 'Alt', 'B'],
    taskHotkey: ['Ctrl', 'Alt', 'T'],
    pauseFrom: '12:00',
    pauseTo: '13:30',
    videoId: DEFAULT_VIDEO_ID,
    contentDir: '',
    duration: 20,
    exitMethod: 'button',
    volume: 60,
    cueVolume: 60,
    snooze: [1, 3, 5, 10, 15],
    boardLines: 2,
  };
}

/**
 * 创建提醒种子 r1–r5。
 *
 * 原型里空串表示「未指定内容」，这里映射为 `RANDOM_CONTENT`：视频回落到默认锁屏视频、
 * 背景图随机挑选（计划 3.3.4 第 8 条）。数字型字段从原型的字符串转成 number。
 *
 * @returns 五条提醒
 */
export function createSeedReminders(): Reminder[] {
  return [
    {
      id: 'r1',
      name: '午间健康锁屏',
      kind: 'lock',
      enabled: true,
      mode: 'fixed',
      gap: 50,
      from: '09:00',
      to: '18:00',
      times: ['12:30'],
      advance: 300,
      title: '该起来活动一下了',
      preBody: '还有 {remaining}就要休息了，先把手上的事收个尾。',
      body: '离开屏幕，站起来走一走，让眼睛和肩颈都松下来。',
      showVideo: true,
      contentVideo: RANDOM_CONTENT,
      contentBg: RANDOM_CONTENT,
      popupHold: 0,
      noiseEnabled: false,
      noiseId: 'default',
    },
    {
      id: 'r2',
      name: '喝水提醒',
      kind: 'popup',
      enabled: true,
      mode: 'interval',
      gap: 45,
      from: '09:30',
      to: '18:00',
      times: ['10:30', '15:30'],
      advance: 0,
      title: '喝口水吧',
      preBody: '',
      body: '已经专注 45 分钟，起身接杯水。',
      showVideo: true,
      contentVideo: RANDOM_CONTENT,
      contentBg: RANDOM_CONTENT,
      popupHold: 30,
      noiseEnabled: false,
      noiseId: 'default',
    },
    {
      id: 'r3',
      name: '坐姿自查',
      kind: 'popup',
      enabled: false,
      mode: 'interval',
      gap: 60,
      from: '10:00',
      to: '17:30',
      times: ['11:00'],
      advance: 0,
      title: '把肩膀放下来',
      preBody: '',
      body: '肩沉、脚实、屏幕与视线齐平。',
      showVideo: true,
      contentVideo: RANDOM_CONTENT,
      contentBg: RANDOM_CONTENT,
      popupHold: 30,
      noiseEnabled: false,
      noiseId: 'default',
    },
    {
      id: 'r4',
      name: '20-20-20 护眼',
      kind: 'popup',
      enabled: true,
      mode: 'interval',
      gap: 20,
      from: '09:00',
      to: '19:00',
      times: ['10:00'],
      advance: 0,
      title: '看向 6 米外',
      preBody: '',
      body: '20 秒后再回到屏幕，眼睛会舒服很多。',
      showVideo: false,
      contentVideo: NO_VIDEO,
      contentBg: 'b1',
      popupHold: 10,
      noiseEnabled: false,
      noiseId: 'default',
    },
    {
      id: 'r5',
      name: '今日任务',
      kind: 'popup',
      enabled: true,
      mode: 'fixed',
      gap: 60,
      from: '09:00',
      to: '18:00',
      times: ['09:30'],
      advance: 0,
      title: '今天想完成什么',
      preBody: '',
      body: '用两分钟写下今天最重要的三件事。',
      showVideo: true,
      contentVideo: 'v3',
      contentBg: RANDOM_CONTENT,
      popupHold: 0,
      noiseEnabled: false,
      noiseId: 'default',
    },
  ];
}

/**
 * 创建内容库条目 v1–v5、b1–b5。
 *
 * 只有 v1 带真实视频文件，其余视频按封面与时长模拟（计划 3.7.2「08:383」）。
 * 素材路径改为 Vite `public` 根下的 `/assets/...`。
 *
 * @returns 视频在前、背景图在后的十条内容
 */
export function createSeedLibrary(): LibraryItem[] {
  return [
    {
      id: 'v1',
      type: 'video',
      title: '工位肩颈拉伸',
      cover: '/assets/stock/stretch.jpg',
      src: '/assets/video/stretch-6297106.mp4',
      duration: 11,
      tip: '做一组肩颈拉伸，让脖子松下来',
      alt: '在户外做肩颈拉伸练习',
    },
    {
      id: 'v2',
      type: 'video',
      title: '久坐信号自查',
      cover: '/assets/stock/posture.jpg',
      src: '',
      duration: 120,
      tip: '检查一下坐姿：肩沉、脚实、屏幕与视线齐平',
      alt: '伏案使用笔记本时身体前倾的姿态',
    },
    {
      id: 'v3',
      type: 'video',
      title: '远眺绿植 3 分钟',
      cover: '/assets/stock/plant.jpg',
      src: '',
      duration: 186,
      tip: '抬头看看远处，让眼睛休息一下',
      alt: '窗边的绿植与柔和光线',
    },
    {
      id: 'v4',
      type: 'video',
      title: '八段锦 · 起式',
      cover: '/assets/stock/water2.jpg',
      src: '',
      duration: 240,
      tip: '跟着节奏慢慢抬手，呼吸放长',
      alt: '水面与远处的留白',
    },
    {
      id: 'v5',
      type: 'video',
      title: '茶歇 · 呼吸练习',
      cover: '/assets/stock/tea.jpg',
      src: '',
      duration: 150,
      tip: '停下来，做几次深呼吸，再回到屏幕前',
      alt: '桌上的茶杯',
    },
    {
      id: 'b1',
      type: 'image',
      title: '绿意放空',
      cover: '/assets/stock/plant.jpg',
      src: '/assets/stock/plant.jpg',
      duration: 0,
      tip: '',
      alt: '窗边绿植',
    },
    {
      id: 'b2',
      type: 'image',
      title: '桌面茶歇',
      cover: '/assets/stock/tea.jpg',
      src: '/assets/stock/tea.jpg',
      duration: 0,
      tip: '',
      alt: '桌上的茶杯',
    },
    {
      id: 'b3',
      type: 'image',
      title: '水边留白',
      cover: '/assets/stock/water2.jpg',
      src: '/assets/stock/water2.jpg',
      duration: 0,
      tip: '',
      alt: '水边远景',
    },
    {
      id: 'b4',
      type: 'image',
      title: '肩颈拉伸',
      cover: '/assets/stock/stretch.jpg',
      src: '/assets/stock/stretch.jpg',
      duration: 0,
      tip: '',
      alt: '肩颈拉伸练习',
    },
    {
      id: 'b5',
      type: 'image',
      title: '坐姿自查',
      cover: '/assets/stock/posture.jpg',
      src: '/assets/stock/posture.jpg',
      duration: 0,
      tip: '',
      alt: '伏案坐姿',
    },
  ];
}

/**
 * 创建看板分组 l1–l4 与任务 t1–t10。
 *
 * 颜色沿用原型六色中的前四色；l4「想法收集」默认折叠，行号按原型分配。
 *
 * @returns 四个分组
 */
export function createSeedLanes(): SeedLane[] {
  return [
    {
      id: 'l1',
      name: '今日重点',
      color: LANE_COLORS[0],
      row: 0,
      folded: false,
      mode: 'card',
      tasks: [
        task('t1', '完成看板拖拽交互', 1, false, 'high', '2026-11-20', ['交互']),
        task('t2', '跨组移动与落点提示', 2, true, 'mid', '2026-11-20', []),
        task('t3', '组内排序', 2, true, 'mid', '2026-11-20', []),
        task('t4', '把提醒管理里的文案、视频与背景图串成一条真正能用的配置链路', 2, false, 'high', '2026-11-21', []),
        task('t5', '整理 M3 需求清单', 1, false, 'mid', '2026-11-22', ['需求']),
      ],
    },
    {
      id: 'l2',
      name: '本周交付',
      color: LANE_COLORS[1],
      row: 0,
      folded: false,
      mode: 'card',
      tasks: [
        task('t6', '锁屏播放器白噪音', 1, false, 'high', '2026-11-23', ['播放器']),
        task('t7', '音量与静音联动', 2, true, 'mid', '2026-11-23', []),
        task('t8', '休息完成三种策略', 2, false, 'low', '2026-11-24', []),
      ],
    },
    {
      id: 'l3',
      name: '例行维护',
      color: LANE_COLORS[2],
      row: 1,
      folded: false,
      mode: 'card',
      tasks: [task('t9', '清理旧配置迁移脚本', 1, true, 'low', '2026-11-25', ['技术债'])],
    },
    {
      id: 'l4',
      name: '想法收集',
      color: LANE_COLORS[3],
      row: 1,
      folded: true,
      mode: 'card',
      tasks: [task('t10', '语音提醒文案库', 1, false, 'low', '', ['灵感'])],
    },
  ];
}

/**
 * 创建今日清单 n1–n4。
 *
 * @returns 四条今日任务
 */
export function createSeedToday(): SeedTask[] {
  return [
    task('n1', '把提醒管理的信息架构收尾', 1, false, 'high', '2026-11-19', ['设计']),
    task('n2', '整理本周内容管理素材', 2, true, 'mid', '2026-11-19', ['内容']),
    task('n3', '给锁屏补上今日任务浮层', 2, false, 'high', '2026-11-20', ['锁屏']),
    task('n4', '晚上跑步 40 分钟', 1, false, 'low', '', ['健康']),
  ];
}

/**
 * 创建今日任务模板 tp1–tp3。
 *
 * 每个模板三条条目，均带稳定 id，保证勾选、编辑、删除三键可用。
 *
 * @returns 三个模板
 */
export function createSeedTemplates(): SeedTemplate[] {
  return [
    template('tp1', '专注三件事', [
      '列出今天最重要的三件事',
      '先做最难的 90 分钟',
      '留出一段不看屏幕的休息',
    ], [1, 2, 1]),
    template('tp2', '例会日', [
      '会前整理要同步的三点',
      '会中记录待办与负责人',
      '会后发出会议结论',
    ], [1, 1, 1]),
    template('tp3', '身体照顾', [
      '每小时起身活动两分钟',
      '午间做一组肩颈拉伸',
      '晚上散步 30 分钟',
    ], [1, 1, 1]),
  ];
}

/**
 * 组装首次播种用的六个共享域。
 *
 * 设置三份副本内容一致但互不共享数组；提醒的保存快照是独立深拷贝，
 * 基准数据写入后端后进入正常提交链路。
 *
 * @returns 六个共享域
 */
export function buildSharedSeed(): SharedData {
  const configSaved = createInitialConfig();
  const reminders = createSeedReminders();
  return {
    configSaved,
    configApplied: cloneConfig(configSaved),
    remindersSaved: cloneReminders(reminders),
    // 内容库不落盘：生产播种给空库，随后由 Rust 扫描内容目录填充；
    // 浏览器 Mock 仍用 createSeedLibrary() 走静态种子。
    library: { items: [], defaultVideoId: null },
    templates: createSeedTemplates(),
    board: { lanes: createSeedLanes(), lines: 2, laneWidth: DEFAULT_LANE_WIDTH },
    today: { items: createSeedToday() },
  };
}

/**
 * 复制设置对象，避免多份副本共享热键与稍后数组。
 *
 * @param config 源设置
 * @returns 深拷贝
 */
export function cloneConfig(config: AppConfig): AppConfig {
  return {
    ...config,
    lockHotkey: [...config.lockHotkey],
    pauseHotkey: [...config.pauseHotkey],
    boardHotkey: [...config.boardHotkey],
    taskHotkey: [...config.taskHotkey],
    snooze: [...config.snooze],
  };
}

/**
 * 复制提醒列表。
 *
 * @param reminders 源列表
 * @returns 深拷贝
 */
export function cloneReminders(reminders: Reminder[]): Reminder[] {
  return reminders.map((reminder) => ({ ...reminder, times: [...reminder.times] }));
}

/**
 * 组装一条种子任务。
 *
 * @param id 任务 id
 * @param title 标题
 * @param level 层级
 * @param done 是否完成
 * @param pri 优先级
 * @param due 截止日期
 * @param tags 标签
 * @returns 任务对象
 */
function task(
  id: Id,
  title: string,
  level: TaskLevel,
  done: boolean,
  pri: SeedTask['pri'],
  due: string,
  tags: string[],
): SeedTask {
  return { id, title, level, done, pri, due, tags };
}

/**
 * 组装一个种子模板。
 *
 * @param id 模板 id
 * @param name 模板名称
 * @param titles 条目标题，顺序即展示顺序
 * @param levels 条目层级，与标题一一对应
 * @returns 模板对象
 */
function template(id: Id, name: string, titles: string[], levels: TaskLevel[]): SeedTemplate {
  return {
    id,
    name,
    items: titles.map((title, index) => ({
      id: `${id}-i${index + 1}`,
      title,
      level: levels[index] ?? 1,
      done: false,
    })),
  };
}
