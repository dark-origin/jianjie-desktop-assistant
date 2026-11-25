/**
 * @file 设置中心的命令处理器。
 *
 * 三份设置状态与脏标记的语义（计划 3.3.4 第 2、3 条）：
 * - `configSaved` 上次保存值，`configDraft` 编辑中，`configApplied` 已生效；
 * - 脏标记只由「设置取值差异」与「提醒列表差异」决定，内容库、模板、看板与今日不计；
 * - 只有配色与弹窗位置即时写进 `configApplied`，其余字段保存或应用后才生效。
 *
 * 状态拷贝、脏标记与视图拼装在 `mock/ops/settings-state.ts`，暂停机与外壳视图在
 * `mock/scheduler.ts`，本文件只做「入参 → 状态 → 广播」的编排。
 */
import { EVENT_NAMES } from '../../api/events';
import type { AppConfig, FlagKey, HotkeyKey, SettingsView, ValueKey } from '../../api/types';
import type { Ctx } from '../context';
import { emit } from '../emitter';
import { playCue } from '../media';
import { notifyReminders, notifyTemplates } from '../ops/shared-views';
import {
  buildSettingsView,
  cloneConfig,
  cloneReminders,
  getExportText,
  setExportText,
  writeClipboard,
  writeValue,
} from '../ops/settings-state';
import { APP_VERSION, createInitialConfig, createSeedReminders, createSeedTemplates } from '../seed';
import {
  checkPauseWindow,
  ensureNextFires,
  notifyShell,
  pauseFromUser,
  resumeAll,
  resumeFromUser,
} from '../scheduler';
import { state } from '../state';

/** 四个布尔开关的设置键。 */
const FLAG_KEYS: readonly FlagKey[] = ['autoStart', 'pauseWindow', 'cueStart', 'cueEnd'];

/** 四组全局热键的设置键。 */
const HOTKEY_KEYS: readonly HotkeyKey[] = ['lockHotkey', 'pauseHotkey', 'boardHotkey', 'taskHotkey'];

/** 组合键必须包含的修饰键；按下至少一项才算合法组合。 */
const MODIFIERS: Record<string, true> = { Ctrl: true, Alt: true, Shift: true, Meta: true };

/** 新增稍后选项时优先挑选的分钟数。 */
const SNOOZE_POOL = [1, 3, 5, 10, 15, 20, 25, 30, 45, 60, 90, 120];

/** 广播设置视图并顺带刷新外壳（脏标记、暂停文字）。 */
function publish(): SettingsView {
  const view = buildSettingsView();
  emit(EVENT_NAMES.settingsChanged, view);
  notifyShell();
  return view;
}

/** 当前时刻的 `HH:MM`，用于更新检查提示。 */
function clockText(): string {
  const now = new Date();
  return `${String(now.getHours()).padStart(2, '0')}:${String(now.getMinutes()).padStart(2, '0')}`;
}

/** 导入配置用的示例取值：逐项覆盖，便于截图与用例核对。 */
function sampleConfig(): AppConfig {
  return {
    ...createInitialConfig(),
    lang: 'en-US',
    themeMode: 'dark',
    trayStyle: 'mono',
    position: 'center',
    exitMethod: 'esc',
    duration: 25,
    volume: 45,
    cueVolume: 45,
    pauseFrom: '23:00',
    pauseTo: '07:00',
    snooze: [5, 10, 20],
    boardLines: 3,
    lockHotkey: ['Ctrl', 'Shift', 'L'],
    pauseHotkey: ['Ctrl', 'Shift', 'P'],
    boardHotkey: ['Ctrl', 'Shift', 'B'],
    taskHotkey: ['Ctrl', 'Shift', 'T'],
  };
}

export default {
  'settings.get': (): SettingsView => buildSettingsView(state.configApplied),

  flag: (args: Record<string, unknown>): SettingsView => {
    const key = args.key as FlagKey;
    if (!FLAG_KEYS.includes(key)) return buildSettingsView();
    const config = state.configDraft;
    config[key] = !config[key];
    return publish();
  },

  value: (args: Record<string, unknown>, ctx: Ctx): SettingsView => {
    writeValue(args.key as ValueKey, args.value, ctx);
    return publish();
  },

  'value-live': (args: Record<string, unknown>, ctx: Ctx): SettingsView => {
    writeValue(args.key as ValueKey, args.value, ctx);
    return publish();
  },

  'value-press': (args: Record<string, unknown>, ctx: Ctx): SettingsView => {
    writeValue(args.key as ValueKey, args.value, ctx);
    return publish();
  },

  'value-flag': (args: Record<string, unknown>): SettingsView => {
    const key = args.key as FlagKey;
    if (key !== 'cueStart' && key !== 'cueEnd') return buildSettingsView();
    state.configDraft[key] = typeof args.value === 'boolean' ? args.value : !state.configDraft[key];
    return publish();
  },

  hotkey: (args: Record<string, unknown>, ctx: Ctx): SettingsView => {
    const key = args.key as HotkeyKey;
    if (!HOTKEY_KEYS.includes(key)) return buildSettingsView();
    state.shell.hotkeyRecording = key;
    ctx.toast({ title: '请按下新的组合键', body: 'Esc 取消录入。' });
    return publish();
  },

  'hotkey-set': (args: Record<string, unknown>, ctx: Ctx): SettingsView => {
    const key = args.key as HotkeyKey;
    if (!HOTKEY_KEYS.includes(key)) return buildSettingsView();
    const parts = Array.isArray(args.parts) ? args.parts.map((part) => String(part)) : [];
    if (!parts.some((part) => MODIFIERS[part] === true) || parts.length < 2) {
      ctx.toast({ kind: 'warn', title: '需要组合键', body: '至少包含 Ctrl / Alt / Shift / Meta 中的一项。' });
      return buildSettingsView();
    }
    state.configDraft[key] = parts;
    state.shell.hotkeyRecording = null;
    ctx.toast({ title: '热键已更新', body: parts.join(' + ') });
    return publish();
  },

  'hotkey-cancel': (): SettingsView => {
    state.shell.hotkeyRecording = null;
    return publish();
  },

  'check-update': (_args: Record<string, unknown>, ctx: Ctx): SettingsView => {
    ctx.toast({ title: '已是最新版本', body: `简颉 ${APP_VERSION} · 检查于 今天 ${clockText()}` });
    return buildSettingsView();
  },

  'cue-play': (args: Record<string, unknown>): SettingsView => {
    playCue(args.kind === 'end' ? 'end' : 'start');
    return publish();
  },

  'pause-toggle': (): SettingsView => {
    if (state.scheduler.pauseReason !== null) resumeFromUser();
    else pauseFromUser();
    return publish();
  },

  'snooze-add': (_args: Record<string, unknown>, ctx: Ctx): SettingsView => {
    const list = state.configDraft.snooze;
    if (list.length >= 6) {
      ctx.toast({ kind: 'warn', title: '最多 6 个选项', body: '先删掉一个再添加。' });
      return buildSettingsView();
    }
    const next = SNOOZE_POOL.find((value) => !list.includes(value))
      ?? Math.min(120, (list[list.length - 1] ?? 0) + 5);
    state.configDraft.snooze = [...list, next].sort((left, right) => left - right);
    return publish();
  },

  'snooze-del': (args: Record<string, unknown>, ctx: Ctx): SettingsView => {
    const index = Math.trunc(Number(args.index));
    const list = state.configDraft.snooze;
    if (!Number.isInteger(index) || index < 0 || index >= list.length) return buildSettingsView();
    if (list.length <= 1) {
      ctx.toast({ kind: 'warn', title: '至少保留一个选项', body: '可以改成更小的分钟数。' });
      return buildSettingsView();
    }
    state.configDraft.snooze = list.filter((_, position) => position !== index);
    return publish();
  },

  'snooze-set': (args: Record<string, unknown>): SettingsView => {
    const index = Math.trunc(Number(args.index));
    const minutes = Math.round(Number(args.value));
    const list = state.configDraft.snooze;
    if (!Number.isInteger(index) || index < 0 || index >= list.length || !Number.isFinite(minutes)) {
      return buildSettingsView();
    }
    list[index] = Math.min(120, Math.max(1, minutes));
    return publish();
  },

  'snooze-reset': (_args: Record<string, unknown>, ctx: Ctx): SettingsView => {
    state.configDraft.snooze = [1, 3, 5, 10, 15];
    ctx.toast({ title: '已恢复默认', body: '1 / 3 / 5 / 10 / 15 分钟' });
    return publish();
  },

  'lib-path': (_args: Record<string, unknown>, ctx: Ctx): SettingsView => {
    ctx.toast({ kind: 'warn', title: '选择内容文件夹', body: '桌面端接入后可用。' });
    return buildSettingsView();
  },

  'cfg-export': (): SettingsView => {
    setExportText(JSON.stringify(
      {
        config: state.configDraft,
        reminders: state.reminders,
        templates: state.templates,
        today: state.today.items,
        board: state.board,
      },
      null,
      2,
    ));
    return publish();
  },

  'cfg-import': (_args: Record<string, unknown>, ctx: Ctx): SettingsView => {
    state.configDraft = cloneConfig(sampleConfig());
    const lunch = state.reminders.find((reminder) => reminder.id === 'r1');
    if (lunch) lunch.advance = 120;
    notifyReminders();
    ctx.toast({ title: '配置已导入', body: '示例配置已覆盖当前设置，保存后生效。' });
    return publish();
  },

  'cfg-reset': (_args: Record<string, unknown>, ctx: Ctx): SettingsView => {
    const defaults = createInitialConfig();
    state.configSaved = cloneConfig(defaults);
    state.configDraft = cloneConfig(defaults);
    state.configApplied = cloneConfig(defaults);
    state.reminders = createSeedReminders();
    state.remindersSaved = cloneReminders();
    state.templates = createSeedTemplates();
    state.board.lines = defaults.boardLines;
    state.shell.hotkeyRecording = null;
    resumeAll(null);
    ensureNextFires();
    checkPauseWindow();
    notifyReminders();
    notifyTemplates();
    ctx.toast({ title: '已重置', body: '设置与提醒已恢复默认，看板、今日清单与内容库标题保留。' });
    return publish();
  },

  'settings-save': (_args: Record<string, unknown>, ctx: Ctx): SettingsView => {
    state.configSaved = cloneConfig(state.configDraft);
    state.configApplied = cloneConfig(state.configDraft);
    state.remindersSaved = cloneReminders();
    ensureNextFires();
    checkPauseWindow();
    ctx.toast({ title: '设置已保存', body: '提醒引擎将按新配置重新计时。' });
    return publish();
  },

  'settings-apply': (_args: Record<string, unknown>, ctx: Ctx): SettingsView => {
    state.configApplied = cloneConfig(state.configDraft);
    ensureNextFires();
    checkPauseWindow();
    ctx.toast({ title: '已应用', body: '窗口关闭后配置仍然生效。' });
    return publish();
  },

  'settings-cancel': (_args: Record<string, unknown>, ctx: Ctx): SettingsView => {
    state.configDraft = cloneConfig(state.configSaved);
    state.configApplied = cloneConfig(state.configSaved);
    state.reminders = state.remindersSaved.map((reminder) => ({ ...reminder, times: [...reminder.times] }));
    state.board.lines = state.configSaved.boardLines;
    state.shell.hotkeyRecording = null;
    ensureNextFires();
    checkPauseWindow();
    notifyReminders();
    ctx.toast({ title: '已还原修改', body: '回到上次保存的配置。' });
    return publish();
  },

  'export-copy': async (args: Record<string, unknown>, ctx: Ctx): Promise<SettingsView> => {
    const text = typeof args.text === 'string' && args.text ? args.text : getExportText();
    const copied = await writeClipboard(text);
    if (copied) ctx.toast({ title: '已复制', body: '内容已写入剪贴板。' });
    else ctx.toast({ kind: 'warn', title: '请手动复制', body: '按 Ctrl+C 复制即可。' });
    return buildSettingsView();
  },
};
