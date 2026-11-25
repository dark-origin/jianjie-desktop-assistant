/**
 * @file 今日任务视图的统一拼装：今日窗口、模板追加与锁屏任务面板共用一份。
 *
 * 三处都读同一份 `state.today.items` 与同一个 Markdown 视图开关（`state.today.markdownMode`），
 * 避免各自拼装时丢掉 Markdown 模式或文本，导致界面在锁屏面板勾选后跳回卡片视图。
 */
import type { TaskView, TodayView } from '../../api/types';
import type { MockState } from '../seed';
import { toMarkdown } from './markdown';
import { stats } from './task-ops';

/** 中文星期名，索引与 `Date.getDay()` 一致。 */
const WEEKDAYS = ['周日', '周一', '周二', '周三', '周四', '周五', '周六'] as const;

/**
 * 生成顶部日期文案，如「11 月 25 日 · 周二」。
 *
 * @returns 按当前系统日期生成的文案
 */
export function formatDateText(): string {
  const now = new Date();
  return `${now.getMonth() + 1} 月 ${now.getDate()} 日 · ${WEEKDAYS[now.getDay()]}`;
}

/**
 * 组装今日任务视图。
 *
 * @param state Mock 状态，任务数据取自 `state.today.items`
 * @returns 含子任务进度、完成计数、Markdown 模式与文本的视图
 */
export function buildTodayView(state: MockState): TodayView {
  const items = state.today.items;
  const rows: TaskView[] = items.map((item) => ({ ...item, children: stats(items, item.id) }));
  return {
    items: rows,
    done: items.filter((item) => item.done).length,
    total: items.length,
    dateText: formatDateText(),
    markdownMode: state.today.markdownMode,
    markdownText: toMarkdown(items),
  };
}
