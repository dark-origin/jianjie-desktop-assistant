/**
 * 命令表与界面常量。
 *
 * 命令 id 即原型 `data-act` 的取值；没有对应动作名的用「模块.动词」。
 * 今日任务窗口一律用 `today-*` 前缀，看板沿用 `todo-*`，避免两处任务操作撞名。
 * 视图、store 与 Mock 都从这里取上限与文案，禁止各处写死数字。
 */
import type { PopupPosition } from './types';

/** 任务层级上限：一级追加，最多三层。 */
export const MAX_TASK_DEPTH = 3;

/** 任务标题最大长度（字符数），今日、看板、模板共用。 */
export const MAX_TITLE_LEN = 48;

/** 今日清单快速输入框的最大长度。 */
export const MAX_QUICK_TASK_LEN = 80;

/** 看板分组名最大长度。 */
export const MAX_LANE_NAME_LEN = 24;

/** 提醒间隔下限（分钟）。 */
export const MIN_GAP_MINUTES = 5;

/** 提醒间隔上限（分钟）。 */
export const MAX_GAP_MINUTES = 180;

/** 锁屏提醒的提前时间上限（秒）。 */
export const MAX_ADVANCE_SEC = 3600;

/** 正式锁屏休息时长的下限（分钟）。 */
export const MIN_REST_MINUTES = 1;

/** 正式锁屏休息时长的上限（分钟）。 */
export const MAX_REST_MINUTES = 180;

/** 「稍后」选项最多条数。 */
export const MAX_SNOOZE = 6;

/** 「稍后」选项最小值（分钟）。 */
export const MIN_SNOOZE_MINUTES = 1;

/** 「稍后」选项最大值（分钟）。 */
export const MAX_SNOOZE_MINUTES = 120;

/** 看板分组宽度下限（像素）。 */
export const MIN_LANE_WIDTH = 240;

/** 看板分组宽度上限（像素）。 */
export const MAX_LANE_WIDTH = 600;

/** 看板分组默认宽度（像素）。 */
export const DEFAULT_LANE_WIDTH = 360;

/** 普通提示条的驻留时长（毫秒）。 */
export const TOAST_MS = 5200;

/** 重要提示条的驻留时长（毫秒）。 */
export const TOAST_STICKY_MS = 9000;

/** 正式锁屏完成层的自动关闭倒计时（秒）。 */
export const COMPLETE_AUTO_CLOSE_SEC = 15;

/** 预览锁屏的固定时长（秒）。 */
export const PREVIEW_LOCK_SEC = 60;

/** 背景图试播的固定时长（秒）。 */
export const PREVIEW_IMAGE_SEC = 45;

/** 弹窗型提醒的「弹出时长」可选值（秒），0 表示不自动收起。 */
export const POPUP_HOLD_OPTIONS = [10, 20, 30, 0] as const;

/** 分组与模板可选的六种配色，顺序即弹窗里的色板顺序。 */
export const LANE_COLORS = ['#07C160', '#576B95', '#A56A00', '#6B6B6B', '#7B5EA7', '#C0392B'] as const;

/** 弹窗位置的中文名，用于页面标签、角落卡与设置项回显。 */
export const POSITION_LABELS: Record<PopupPosition, string> = {
  bottomRight: '桌面右下角',
  bottomLeft: '桌面左下角',
  topRight: '桌面右上角',
  topLeft: '桌面左上角',
  center: '屏幕中央',
};

/** 单次命令调用的超时时间（毫秒）。 */
export const COMMAND_TIMEOUT_MS = 10000;

/**
 * 命令分组表。
 *
 * 键是前端 store 的归属域，值是该域的命令 id 全集；
 * `mock/handlers/index.ts` 用它做键覆盖校验，缺命令在类型检查阶段即报错。
 */
export const COMMAND_GROUPS = {
  shell: ['shell.get', 'open-window', 'close-window', 'minimize', 'settings-tab'],
  settings: [
    'settings.get',
    'flag',
    'value',
    'value-live',
    'value-press',
    'value-flag',
    'hotkey',
    'hotkey-set',
    'hotkey-cancel',
    'check-update',
    'cue-play',
    'pause-toggle',
    'snooze-add',
    'snooze-del',
    'snooze-set',
    'snooze-reset',
    'lib-path',
    'cfg-export',
    'cfg-import',
    'cfg-reset',
    'settings-save',
    'settings-apply',
    'settings-cancel',
    'export-copy',
  ],
  reminders: [
    'reminders.get',
    'rem-select',
    'rem-on',
    'rem-add',
    'rem-del',
    'rem-seg',
    'rem-time-add',
    'rem-time-del',
    'rem-time',
    'rem-field',
    'rem-var',
    'rem-preview',
    'rem-lock-preview',
  ],
  library: [
    'library.get',
    'lib-search',
    'lib-import',
    'lib-import-done',
    'lib-select',
    'lib-preview',
    'lib-bind',
    'lib-delete',
    'lib-field',
  ],
  templates: [
    'templates.get',
    'tpl-select',
    'tpl-add',
    'tpl-capture',
    'tpl-del',
    'tpl-name',
    'tpl-md',
    'tpl-item-new',
    'tpl-item-save',
    'tpl-item-delete',
    'tpl-item-toggle',
    'tpl-item-level',
    'tpl-item-child',
    'tpl-append-open',
    'tpl-append-tpl',
    'tpl-append-toggle',
    'tpl-append-all',
    'tpl-append-none',
    'tpl-append-ok',
  ],
  board: [
    'board.get',
    'board-lines',
    'board-add-lane',
    'lane-create',
    'lane-del',
    'lane-fold',
    'lane-mode',
    'lane-resize',
    'lane-move',
    'lane-task-add',
    'todo-toggle',
    'todo-edit',
    'todo-delete',
    'todo-level',
    'task-save',
    'task-delete',
    'group-open',
    'group-add',
    'group-del',
    'group-up',
    'group-down',
    'group-color',
    'group-name',
    'group-save',
    'board-import',
    'md-mode',
    'md-import-run',
    'board-export',
  ],
  today: [
    'today.get',
    'today-add',
    'today-md',
    'today-clear',
    'today-toggle',
    'today-edit',
    'today-delete',
    'today-level',
    'today-task-save',
    'today-child',
    'today-task-delete',
  ],
  player: [
    'player.get',
    'p-tasks-toggle',
    'p-task-toggle',
    'p-task-add',
    'p-task-del',
    'carousel-go',
    'p-toggle',
    'video-list',
    'video-picker-close',
    'video-picker-random',
    'video-picker-pick',
    'player-toggle',
    'player-mute',
    'player-volume',
    'player-seek',
    'p-seek',
    'player-sound',
    'player-noise-pick',
  ],
  pages: ['pages.get', 'toast.get', 'video-open', 'vm-close', 'vm-toggle', 'vm-mute', 'vm-max'],
} as const;

/**
 * 原生命令：直接打到 Rust，不经过 Mock。
 *
 * 这些命令的入参与返回值由 `src-tauri/src/app/commands/` 定义，浏览器环境由
 * `src/mock/native.ts` 的替身实现，所以界面与 store 只认命令名，不关心跑在哪。
 */
export const NATIVE_COMMANDS = [
  'data_pull',
  'data_init',
  'data_commit',
  'scheduler_get',
  'scheduler_pause',
  'scheduler_resume',
  'session_get',
  'session_open_preview',
  'session_dismiss',
  'session_snooze',
  'session_cancel_lock',
  'session_lock_now',
  'session_lock_toggle',
  'session_lock_seek',
  'session_lock_complete',
  'session_lock_exit',
  'session_stage_fullscreen',
  'session_card_fit',
  'window_open',
  'window_close',
  'window_toggle_maximize',
  'window_get_state',
  'toast_push',
  'toast_dismiss',
  'toast_list',
  'toast_fit',
  'tray_get_state',
  'app_quit',
  'debug_tray_item',
  'debug_hotkey',
  'debug_resume',
  'noise_get',
  'noise_import',
  'noise_delete',
  'noise_default',
] as const;

/** 原生命令 id 的联合类型。 */
export type NativeCommand = (typeof NATIVE_COMMANDS)[number];

/**
 * 原生命令的运行时集合。
 *
 * Tauri 环境里全部命令都直接走 Rust；这份表只剩一个用途：浏览器 Mock 据此
 * 判断哪些命令交给 `src/mock/native.ts` 的替身、哪些交给 Mock handler。
 */
export const NATIVE_COMMAND_SET: ReadonlySet<string> = new Set(NATIVE_COMMANDS);

/** 命令分组名，即 `COMMAND_GROUPS` 的键。 */
export type CommandGroup = keyof typeof COMMAND_GROUPS;

/** 按模块顺序展开的 Mock 命令，同一个 id 只出现一次。 */
const FLAT_COMMANDS = [
  ...COMMAND_GROUPS.shell,
  ...COMMAND_GROUPS.settings,
  ...COMMAND_GROUPS.reminders,
  ...COMMAND_GROUPS.library,
  ...COMMAND_GROUPS.templates,
  ...COMMAND_GROUPS.board,
  ...COMMAND_GROUPS.today,
  ...COMMAND_GROUPS.player,
  ...COMMAND_GROUPS.pages,
];

/** 扁平命令表：Mock 命令在前、原生命令在后，重复 id 被去掉。 */
export const ALL_COMMANDS: readonly (typeof FLAT_COMMANDS)[number][] = [...new Set(FLAT_COMMANDS)];

/** 全部可调用的命令 id：Mock 命令与原生命令的并集。 */
export const EVERY_COMMAND: readonly string[] = [...ALL_COMMANDS, ...NATIVE_COMMANDS];

/** 任一 Mock 命令 id 的字面量联合。 */
export type CommandName = (typeof ALL_COMMANDS)[number];

/** 命令 id → 所属分组；同一个 id 只属于一个分组（见下方校验）。 */
const GROUP_OF_COMMAND: ReadonlyMap<string, CommandGroup> = new Map(
  (Object.keys(COMMAND_GROUPS) as CommandGroup[]).flatMap((group) =>
    COMMAND_GROUPS[group].map((id) => [id, group] as const),
  ),
);

/**
 * 以原命令 id 注册到 Rust 的分组。
 *
 * 这三组的命令函数带 `#[tauri::command(rename = "...")]`，注册名与前端 id 逐字相同；
 * 其余分组用函数名注册。
 */
const ORIGINAL_ID_GROUPS: Partial<Record<CommandGroup, true>> = {
  shell: true,
  player: true,
  pages: true,
};

/**
 * 把前端命令 id 映射成 Rust 侧注册名。
 *
 * 约定：`reminders`/`library`/`templates`/`board`/`today` 五组把 `.`/`-` 换成 `_`
 * 即函数名；设置组除 `settings*` 以外的 id 函数名统一补 `settings_` 前缀；
 * `shell`/`player`/`pages` 三组按原 id 注册；原生命令本来就是下划线命名，原样返回。
 *
 * @param id 前端命令 id，取值见 `COMMAND_GROUPS` 或 `NATIVE_COMMANDS`。
 * @returns `invoke()` 使用的命令名。
 */
export function toRustCommandName(id: string): string {
  const group = GROUP_OF_COMMAND.get(id);
  if (group === undefined || ORIGINAL_ID_GROUPS[group] === true) return id;
  const name = id.replace(/[.-]/g, '_');
  return group === 'settings' && !name.startsWith('settings_') ? `settings_${name}` : name;
}

/**
 * 校验命令表：去重前后相等说明没有任何命令 id 在两个分组里重复。
 *
 * 不写死总条数——增量开发时每个模块都会加命令，硬编码数字只会反复失效；
 * 真正要守住的不变量是「同一个 id 只出现一次」。
 */
if (ALL_COMMANDS.length !== FLAT_COMMANDS.length) {
  throw new Error(
    `命令表有重复 id：展开后 ${FLAT_COMMANDS.length} 条，去重后 ${ALL_COMMANDS.length} 条（检查 COMMAND_GROUPS）`,
  );
}

if (new Set(NATIVE_COMMANDS).size !== NATIVE_COMMANDS.length) {
  throw new Error('原生命令表有重复 id（检查 NATIVE_COMMANDS）');
}

const overlap = ALL_COMMANDS.filter((name) => NATIVE_COMMAND_SET.has(name));
if (overlap.length > 0) {
  throw new Error(`同一个命令既在 Mock 分组又在原生命令表里：${overlap.join('、')}`);
}

/**
 * 校验 Rust 注册名：两条命令不能映射到同一个函数名，否则 `invoke()` 会投错命令。
 */
const RUST_NAME_OWNER = new Map<string, string>();
for (const id of EVERY_COMMAND) {
  const rust = toRustCommandName(id);
  const owner = RUST_NAME_OWNER.get(rust);
  if (owner !== undefined) {
    throw new Error(`命令 ${owner} 与 ${id} 映射到同一个 Rust 命令名：${rust}`);
  }
  RUST_NAME_OWNER.set(rust, id);
}
