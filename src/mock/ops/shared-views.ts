/**
 * @file 提醒与模板的视图拼装。
 *
 * 设置中心的「取消」「导入」「重置」会整份替换提醒与模板草稿，改完必须让 03、05
 * 的 store 也看到新列表；视图形状只能有一份，因此拼装放在这里，03/05 的 handler 与
 * 设置 handler 共用同一套函数。选中项记录也在这里，避免两处各存一份。
 */
import { EVENT_NAMES } from '../../api/events';
import type {
  DurationUnit,
  Id,
  Reminder,
  ReminderContentOption,
  ReminderView,
  RemindersView,
  TemplatesView,
} from '../../api/types';
import { emit } from '../emitter';
import { state } from '../state';
import { toMarkdown } from './markdown';
import { stats } from './task-ops';

/** 显示单位对应的中文量词。 */
const UNIT_TEXT: Record<DurationUnit, string> = { sec: '秒', min: '分钟', hour: '小时' };

/** 提醒类型的中文名。 */
const KIND_TEXT = { lock: '锁屏', popup: '弹窗' } as const;

/** 保留两位小数，避免小时单位出现长尾。 */
function roundAmount(value: number): number {
  return Math.round(value * 100) / 100;
}

/**
 * 按提醒当前选用的单位换算出一个时长字段的显示值。
 *
 * @param reminder 提醒
 * @param field `gap` 以分钟存储，`advance` 以秒存储
 * @returns 输入框里应显示的数字
 */
function displayAmount(reminder: Reminder, field: 'gap' | 'advance'): number {
  const unit = (field === 'gap' ? reminder.gapUnit : reminder.advanceUnit) ?? 'min';
  const base = field === 'gap' ? reminder.gap : reminder.advance;
  if (field === 'gap') {
    if (unit === 'hour') return roundAmount(base / 60);
    if (unit === 'sec') return roundAmount(base * 60);
    return base;
  }
  if (unit === 'hour') return roundAmount(base / 3600);
  if (unit === 'min') return roundAmount(base / 60);
  return base;
}

/** 当前选中的提醒 id；`null` 表示回落到列表第一条。 */
let reminderSelectedId: Id | null = null;

/** 当前选中的模板 id；`null` 表示回落到列表第一条。 */
let templateSelectedId: Id | null = null;

/** 模板编辑区是否处于 Markdown 写法；属于界面模式，随会话存在。 */
let templateMarkdownMode = false;

/**
 * 清空提醒与模板的选中项、模板 Markdown 写法。
 *
 * 这些是纯界面状态，`window.__jjMock.seed()` 时与种子数据一起复位。
 */
export function resetSharedSelection(): void {
  reminderSelectedId = null;
  templateSelectedId = null;
  templateMarkdownMode = false;
}

/**
 * 切换模板编辑区的 Markdown 写法。
 *
 * @param on 是否切到 Markdown
 */
export function setTemplateMarkdownMode(on: boolean): void {
  templateMarkdownMode = on;
}

/**
 * 记录用户在提醒列表里选中的条目。
 *
 * @param id 提醒 id，传 `null` 清空选择
 */
export function selectReminder(id: Id | null): void {
  reminderSelectedId = id;
}

/**
 * 记录用户在模板列表里选中的条目。
 *
 * @param id 模板 id，传 `null` 清空选择
 */
export function selectTemplate(id: Id | null): void {
  templateSelectedId = id;
}

/**
 * 生成提醒列表第二行的节奏文案。
 *
 * @param reminder 提醒
 * @returns 定时提醒列时间点，间隔提醒列间隔与生效时段
 */
export function scheduleText(reminder: Reminder): string {
  if (reminder.mode === 'fixed') {
    const times = reminder.times.length ? reminder.times.join(' / ') : '未设置';
    return `定时提醒 · ${times}`;
  }
  const span = reminder.from && reminder.to ? `（${reminder.from}–${reminder.to}）` : '';
  const unit = reminder.gapUnit ?? 'min';
  return `间隔提醒 · 每 ${displayAmount(reminder, 'gap')} ${UNIT_TEXT[unit]}${span}`;
}

/**
 * 拼装提醒管理视图。
 *
 * @returns 全部提醒、当前选中项、删除可用性与下拉里可选的内容
 */
export function buildRemindersView(): RemindersView {
  const reminders: ReminderView[] = state.reminders.map((reminder) => ({
    ...reminder,
    times: [...reminder.times],
    scheduleText: scheduleText(reminder),
    kindLabel: KIND_TEXT[reminder.kind],
    gapDisplay: displayAmount(reminder, 'gap'),
    advanceDisplay: displayAmount(reminder, 'advance'),
  }));
  const selectedId = reminders.some((item) => item.id === reminderSelectedId)
    ? (reminderSelectedId as Id)
    : (reminders[0]?.id ?? '');
  const videos: ReminderContentOption[] = state.library.items
    .filter((item) => item.type === 'video')
    .map((item) => ({ id: item.id, title: item.title }));
  const backgrounds: ReminderContentOption[] = state.library.items
    .filter((item) => item.type === 'image')
    .map((item) => ({ id: item.id, title: item.title }));
  return { reminders, selectedId, canDeleteSelected: reminders.length >= 2, videos, backgrounds };
}

/**
 * 广播提醒管理视图。
 *
 * @returns 已广播的视图
 */
export function notifyReminders(): RemindersView {
  const view = buildRemindersView();
  emit(EVENT_NAMES.reminderChanged, view);
  return view;
}

/**
 * 拼装今日任务模板视图。
 *
 * @returns 全部模板、当前选中项与编辑区的 Markdown 文本
 */
export function buildTemplatesView(): TemplatesView {
  const templates = state.templates.map((template) => ({
    ...template,
    items: template.items.map((item) => ({ ...item, children: stats(template.items, item.id) })),
  }));
  const selectedId = templates.some((item) => item.id === templateSelectedId)
    ? (templateSelectedId as Id)
    : (templates[0]?.id ?? '');
  const selected = templates.find((template) => template.id === selectedId);
  return {
    templates,
    selectedId,
    markdownMode: templateMarkdownMode,
    markdownText: selected ? toMarkdown(selected.items) : '',
  };
}

/**
 * 广播今日任务模板视图。
 *
 * @returns 已广播的视图
 */
export function notifyTemplates(): TemplatesView {
  const view = buildTemplatesView();
  emit(EVENT_NAMES.templatesChanged, view);
  return view;
}
