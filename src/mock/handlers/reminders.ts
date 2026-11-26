/**
 * @file 03 提醒管理的命令处理器。
 *
 * 提醒列表即编辑中的草稿（`state.reminders`），保存与取消由 02 的 settings handler
 * 负责；本文件只做「入参 → 改写草稿 → 广播」。周期文案、单位换算后的输入值与
 * 删除可用性都在 `ops/shared-views.ts` 里算好，界面不做判断。
 */
import { callCommand } from '../../api/commands';
import {
  MAX_ADVANCE_SEC,
  MAX_GAP_MINUTES,
  MAX_TITLE_LEN,
  MIN_GAP_MINUTES,
  POPUP_HOLD_OPTIONS,
} from '../../api/contract';
import { EVENT_NAMES } from '../../api/events';
import {
  NO_VIDEO,
  RANDOM_CONTENT,
  type DurationUnit,
  type Reminder,
  type ReminderKind,
  type ReminderMode,
  type RemindersView,
} from '../../api/types';
import type { Ctx } from '../context';
import { emit } from '../emitter';
import { buildSettingsView } from '../ops/settings-state';
import { buildRemindersView, notifyReminders, selectReminder } from '../ops/shared-views';
import { registerRepublisher } from '../republish';
import { state } from '../state';

// 其它窗口改动共享数据后，本窗口按域重发提醒视图。
registerRepublisher('reminders', () => notifyReminders());

/** 提醒标题里可插入的剩余时间占位符。 */
const REMAINING_VAR = '{remaining}';

/** `HH:MM` 时段格式。 */
const TIME_RE = /^([01]\d|2[0-3]):[0-5]\d$/;

/** 可选的显示单位。 */
const UNITS: readonly DurationUnit[] = ['sec', 'min', 'hour'];

/** 把数值夹到区间内。 */
function clamp(value: number, min: number, max: number): number {
  return Math.min(Math.max(value, min), max);
}

/** 按 id 找一条提醒。 */
function findReminder(args: Record<string, unknown>): Reminder | null {
  const id = String(args.id ?? '');
  return state.reminders.find((reminder) => reminder.id === id) ?? null;
}

/** 读取一个字段当前选用的显示单位。 */
function unitOf(reminder: Reminder, field: 'gap' | 'advance'): DurationUnit {
  return (field === 'gap' ? reminder.gapUnit : reminder.advanceUnit) ?? 'min';
}

/**
 * 把输入框里的数字换算成存储单位：`gap` 存分钟，`advance` 存秒。
 *
 * @param reminder 提醒
 * @param field 字段名
 * @param value 输入框里的数字
 * @returns 换算后的存储值，尚未夹取
 */
function toBase(reminder: Reminder, field: 'gap' | 'advance', value: number): number {
  const unit = unitOf(reminder, field);
  if (field === 'gap') {
    if (unit === 'hour') return value * 60;
    if (unit === 'sec') return value / 60;
    return value;
  }
  if (unit === 'hour') return value * 3600;
  if (unit === 'min') return value * 60;
  return value;
}

/** 写入一个时长字段：换算后夹取，再按单位回写显示值。 */
function writeDuration(reminder: Reminder, field: 'gap' | 'advance', raw: unknown): void {
  const value = Number(raw);
  if (!Number.isFinite(value)) return;
  const base = toBase(reminder, field, value);
  if (field === 'gap') {
    reminder.gap = clamp(Math.round(base), MIN_GAP_MINUTES, MAX_GAP_MINUTES);
  } else {
    reminder.advance = clamp(Math.round(base), 0, MAX_ADVANCE_SEC);
  }
}

/**
 * 切换显示单位；小时只保留在整小时上，除不尽时回落到分钟。
 *
 * @param reminder 提醒
 * @param field 字段名
 * @param raw 目标单位
 */
function writeUnit(reminder: Reminder, field: 'gap' | 'advance', raw: unknown): void {
  const unit = UNITS.find((item) => item === raw);
  if (!unit) return;
  const base = field === 'gap' ? reminder.gap : reminder.advance;
  const step = field === 'gap' ? 60 : 3600;
  const next: DurationUnit = unit === 'hour' && base % step !== 0 ? 'min' : unit;
  if (field === 'gap') reminder.gapUnit = next;
  else reminder.advanceUnit = next;
}

/** 写入「弹出内容 · 视频」：`NO_VIDEO` 表示只用背景图。 */
function writeContentVideo(reminder: Reminder, raw: unknown): void {
  const value = String(raw ?? '');
  if (value === NO_VIDEO) {
    reminder.showVideo = false;
    reminder.contentVideo = NO_VIDEO;
    return;
  }
  reminder.showVideo = true;
  reminder.contentVideo = value === '' ? RANDOM_CONTENT : value;
}

/**
 * 写入编辑区的一个普通字段。
 *
 * @param reminder 提醒
 * @param field 字段名
 * @param raw 界面传入的原始值
 */
function writeField(reminder: Reminder, field: string, raw: unknown): void {
  switch (field) {
    case 'gap':
    case 'advance':
      writeDuration(reminder, field, raw);
      break;
    case 'gapUnit':
    case 'advanceUnit':
      writeUnit(reminder, field === 'gapUnit' ? 'gap' : 'advance', raw);
      break;
    case 'from':
    case 'to':
      if (TIME_RE.test(String(raw ?? ''))) reminder[field] = String(raw);
      break;
    case 'popupHold': {
      const hold = Number(raw);
      if (POPUP_HOLD_OPTIONS.includes(hold as (typeof POPUP_HOLD_OPTIONS)[number])) {
        reminder.popupHold = hold;
      }
      break;
    }
    case 'contentVideo':
      writeContentVideo(reminder, raw);
      break;
    case 'noiseEnabled':
      reminder.noiseEnabled = Boolean(raw);
      break;
    case 'noiseId': {
      const value = String(raw ?? '');
      const known = value === 'default' || state.noise.items.some((item) => item.id === value);
      reminder.noiseId = known ? value : 'default';
      break;
    }
    case 'contentBg': {
      const value = String(raw ?? '');
      reminder.contentBg = value === '' ? RANDOM_CONTENT : value;
      break;
    }
    case 'title':
      reminder.title = String(raw ?? '').slice(0, MAX_TITLE_LEN);
      break;
    case 'preBody':
      reminder.preBody = String(raw ?? '');
      break;
    case 'body':
      reminder.body = String(raw ?? '');
      break;
    case 'name':
      reminder.name = String(raw ?? '');
      break;
    default:
      break;
  }
}

/**
 * 改动后的统一收尾：广播提醒与设置（脏标记）。
 *
 * @returns 最新的提醒视图
 */
function publish(): RemindersView {
  const view = notifyReminders();
  emit(EVENT_NAMES.settingsChanged, buildSettingsView());
  return view;
}

/**
 * 新建一条提醒的默认值：锁屏 60 分钟 + 提前 60 秒，弹窗 45 分钟 + 弹出 30 秒。
 *
 * @param id 新提醒 id
 * @param kind 提醒类型
 * @returns 追加用的提醒对象
 */
function createReminder(id: string, kind: ReminderKind): Reminder {
  const base = {
    id,
    kind,
    enabled: true,
    mode: 'interval' as ReminderMode,
    from: '09:00',
    to: '18:00',
    times: ['12:00'],
    showVideo: true,
    contentVideo: RANDOM_CONTENT,
    contentBg: RANDOM_CONTENT,
    noiseEnabled: false,
    noiseId: 'default',
    gapUnit: 'min' as DurationUnit,
    advanceUnit: 'min' as DurationUnit,
  };
  if (kind === 'lock') {
    return {
      ...base,
      name: '新锁屏提醒',
      gap: 60,
      advance: 60,
      title: '该休息了',
      preBody: '还有 {remaining}就要休息了，先把手上的事收个尾。',
      body: '离开屏幕，活动一下肩颈和眼睛。',
      popupHold: 30,
    };
  }
  return {
    ...base,
    name: '新提醒',
    times: ['10:00'],
    gap: 45,
    advance: 0,
    title: '休息一下',
    preBody: '',
    body: '起身活动两分钟，再回到屏幕前。',
    popupHold: 30,
  };
}

export default {
  'reminders.get': (): RemindersView => buildRemindersView(),

  'rem-select': (args: Record<string, unknown>): RemindersView => {
    const reminder = findReminder(args);
    if (reminder) selectReminder(reminder.id);
    return notifyReminders();
  },

  'rem-on': (args: Record<string, unknown>): RemindersView => {
    const reminder = findReminder(args);
    if (!reminder) return buildRemindersView();
    reminder.enabled = !reminder.enabled;
    return publish();
  },

  'rem-add': (args: Record<string, unknown>, ctx: Ctx): RemindersView => {
    const kind: ReminderKind = args.kind === 'lock' ? 'lock' : 'popup';
    const reminder = createReminder(ctx.id('r'), kind);
    state.reminders.push(reminder);
    selectReminder(reminder.id);
    ctx.toast({
      title: kind === 'lock' ? '已新增锁屏提醒' : '已新增弹窗提醒',
      body: '补全内容与时间后保存。',
    });
    return publish();
  },

  'rem-del': (args: Record<string, unknown>, ctx: Ctx): RemindersView | { ok: false; message: string } => {
    const reminder = findReminder(args);
    if (!reminder) return buildRemindersView();
    if (state.reminders.length <= 1) {
      ctx.toast({ kind: 'warn', title: '至少保留一条提醒', body: '可以先关闭它，而不是删除。' });
      return { ok: false, message: '至少保留一条提醒' };
    }
    state.reminders = state.reminders.filter((item) => item.id !== reminder.id);
    selectReminder(state.reminders[0]?.id ?? null);
    return publish();
  },

  'rem-seg': (args: Record<string, unknown>): RemindersView => {
    const reminder = findReminder(args);
    const mode = args.value;
    if (!reminder || (mode !== 'interval' && mode !== 'fixed')) return buildRemindersView();
    reminder.mode = mode;
    if (mode === 'interval') {
      reminder.from = reminder.from || '09:00';
      reminder.to = reminder.to || '18:00';
    } else {
      reminder.from = '';
      reminder.to = '';
    }
    return publish();
  },

  'rem-time-add': (args: Record<string, unknown>): RemindersView => {
    const reminder = findReminder(args);
    if (!reminder) return buildRemindersView();
    reminder.times.push('12:00');
    return publish();
  },

  'rem-time-del': (args: Record<string, unknown>): RemindersView => {
    const reminder = findReminder(args);
    const index = Math.trunc(Number(args.index));
    if (!reminder || !Number.isInteger(index) || index < 0 || index >= reminder.times.length) {
      return buildRemindersView();
    }
    reminder.times.splice(index, 1);
    return publish();
  },

  'rem-time': (args: Record<string, unknown>): RemindersView => {
    const reminder = findReminder(args);
    const index = Math.trunc(Number(args.index));
    const value = String(args.value ?? '');
    if (
      !reminder
      || !Number.isInteger(index)
      || index < 0
      || index >= reminder.times.length
      || !TIME_RE.test(value)
    ) {
      return buildRemindersView();
    }
    reminder.times[index] = value;
    return publish();
  },

  'rem-field': (args: Record<string, unknown>): RemindersView => {
    const reminder = findReminder(args);
    if (!reminder) return buildRemindersView();
    writeField(reminder, String(args.field ?? ''), args.value);
    return publish();
  },

  'rem-var': (args: Record<string, unknown>): RemindersView => {
    const reminder = findReminder(args);
    if (!reminder) return buildRemindersView();
    const caret = clamp(Math.trunc(Number(args.caret)) || 0, 0, reminder.preBody.length);
    reminder.preBody = `${reminder.preBody.slice(0, caret)}${REMAINING_VAR}${reminder.preBody.slice(caret)}`;
    return publish();
  },

  'rem-preview': async (args: Record<string, unknown>, ctx: Ctx): Promise<RemindersView> => {
    const reminder = findReminder(args);
    if (!reminder) return buildRemindersView();
    ctx.toast({ kind: 'warn', title: '当前未保存', body: '预览使用编辑中的内容，保存后才会写入配置。' });
    await callCommand('session_open_preview', {
      request: {
        kind: reminder.kind === 'lock' ? 'prelock' : 'popup',
        form: 'fullscreen',
        reminder: { ...reminder },
        reminderId: reminder.id,
      },
    });
    return buildRemindersView();
  },

  'rem-lock-preview': async (args: Record<string, unknown>, ctx: Ctx): Promise<RemindersView> => {
    const reminder = findReminder(args);
    if (!reminder) return buildRemindersView();
    ctx.toast({ kind: 'warn', title: '当前未保存', body: '预览使用编辑中的内容，保存后才会写入配置。' });
    await callCommand('session_open_preview', {
      request: {
        kind: 'lock',
        reminder: { ...reminder },
        reminderId: reminder.id,
      },
    });
    return buildRemindersView();
  },
};
