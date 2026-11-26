/**
 * 今日任务窗口的 Mock 处理函数。
 *
 * 今日清单只有一份状态（`state.today.items`），健康锁屏的任务面板读同一份数据，
 * 因此这里每个改动只需发 `today://changed`，锁屏面板与今日窗口会同时跟上。
 * 任务树的增删改与层级调整全部复用 `mock/ops/task-ops.ts`，Markdown 方言复用
 * `mock/ops/markdown.ts`，本文件只负责参数校验、文案与视图组装。
 */
import { MAX_QUICK_TASK_LEN, MAX_TITLE_LEN } from '../../api/contract';
import { EVENT_NAMES } from '../../api/events';
import type { Id, TodayView } from '../../api/types';
import { createCtx, type Ctx } from '../context';
import { parseMarkdown } from '../ops/markdown';
import {
  add,
  addChild,
  levelOf,
  remove,
  setLevel,
  toggle,
} from '../ops/task-ops';
import { buildTodayView } from '../ops/today-view';
import { registerRepublisher } from '../republish';

/**
 * 组装视图并发 `today://changed`。
 *
 * @param ctx 命令上下文
 * @returns 最新视图
 */
function publish(ctx: Ctx): TodayView {
  const view = buildTodayView(ctx.state);
  ctx.emit(EVENT_NAMES.todayChanged, view);
  return view;
}

// 共享数据被其它窗口改动后，重新拼一次今日清单视图广播出去。
registerRepublisher('today', () => {
  publish(createCtx());
});

/**
 * 读取字符串参数。
 *
 * @param args 命令入参
 * @param key 参数名
 * @returns 字符串值；缺失时为空串
 */
function textArg(args: Record<string, unknown>, key: string): string {
  const value = args[key];
  return typeof value === 'string' ? value : '';
}

/**
 * 读取数值参数。
 *
 * @param args 命令入参
 * @param key 参数名
 * @returns 数值；缺失或非有限数时为 0
 */
function numberArg(args: Record<string, unknown>, key: string): number {
  const value = args[key];
  return typeof value === 'number' && Number.isFinite(value) ? value : 0;
}

/**
 * 统计一条任务整棵子树的后代条数（不含自身）。
 *
 * @param items 今日清单
 * @param id 根任务 id
 * @returns 后代条数；任务不存在时为 0
 */
function descendantCount(items: readonly { id: Id; level: number }[], id: Id): number {
  const index = items.findIndex((item) => item.id === id);
  if (index < 0) return 0;
  const rootLevel = items[index].level;
  let end = index + 1;
  while (end < items.length && items[end].level > rootLevel) end += 1;
  return end - index - 1;
}

/** 命令表：今日任务窗口的全部命令。 */
export default {
  /** 拉取今日视图。 */
  'today.get': (_args: Record<string, unknown>, ctx: Ctx): TodayView => buildTodayView(ctx.state),

  /** 在清单末尾添加一条一级任务。 */
  'today-add': (args: Record<string, unknown>, ctx: Ctx): TodayView => {
    const title = textArg(args, 'title').trim().slice(0, MAX_QUICK_TASK_LEN);
    if (!title) ctx.fail('任务标题不能为空');
    ctx.state.today.items = add(ctx.state.today.items, title);
    return publish(ctx);
  },

  /**
   * 切换或写入 Markdown 视图。
   *
   * 带 `text` 参数时按方言解析并整体替换清单（保留同下标旧任务的 id 与附加字段），
   * 不带参数时在卡片视图与 Markdown 视图之间切换。
   */
  'today-md': (args: Record<string, unknown>, ctx: Ctx): TodayView => {
    const text = args.text;
    if (typeof text === 'string') {
      const items = ctx.state.today.items;
      ctx.state.today.items = parseMarkdown(text).map((parsed, index) => {
        const old = items[index];
        return old
          ? { ...old, title: parsed.title, level: parsed.level, done: parsed.done }
          : parsed;
      });
    } else {
      ctx.state.today.markdownMode = !ctx.state.today.markdownMode;
    }
    return publish(ctx);
  },

  /** 移除全部已完成任务（不确认，与原型一致）。 */
  'today-clear': (_args: Record<string, unknown>, ctx: Ctx): TodayView => {
    ctx.state.today.items = ctx.state.today.items.filter((item) => !item.done);
    return publish(ctx);
  },

  /** 勾选或取消勾选一条任务，整棵子树同步并重排。 */
  'today-toggle': (args: Record<string, unknown>, ctx: Ctx): TodayView => {
    const id = textArg(args, 'id');
    ctx.state.today.items = toggle(ctx.state.today.items, id);
    return publish(ctx);
  },

  /** 编辑态由窗口持有，命令只校验任务仍存在，便于界面按统一入口确认。 */
  'today-edit': (args: Record<string, unknown>, ctx: Ctx): TodayView => {
    const id = textArg(args, 'id');
    if (!ctx.state.today.items.some((item) => item.id === id)) ctx.fail('任务不存在');
    return buildTodayView(ctx.state);
  },

  /** 删除一条任务及其整棵子树。 */
  'today-delete': (args: Record<string, unknown>, ctx: Ctx): TodayView => {
    const id = textArg(args, 'id');
    const target = ctx.state.today.items.find((item) => item.id === id);
    if (!target) ctx.fail('任务不存在');
    const kids = descendantCount(ctx.state.today.items, id);
    ctx.state.today.items = remove(ctx.state.today.items, id);
    ctx.toast({
      title: '已删除',
      body: kids > 0 ? `${target.title} 及 ${kids} 个子任务` : target.title,
    });
    return publish(ctx);
  },

  /** 把一条任务升降一级，整棵子树跟随。 */
  'today-level': (args: Record<string, unknown>, ctx: Ctx): TodayView => {
    const id = textArg(args, 'id');
    const delta = numberArg(args, 'delta');
    const before = levelOf(ctx.state.today.items, id);
    if (before === null) ctx.fail('任务不存在');
    ctx.state.today.items = setLevel(ctx.state.today.items, id, delta);
    const after = levelOf(ctx.state.today.items, id) ?? before;
    if (after !== before) ctx.toast({ title: '层级已调整', body: `第 ${after} 级` });
    return publish(ctx);
  },

  /** 保存详情弹窗里的标题；空标题提示后保持弹窗打开。 */
  'today-task-save': (args: Record<string, unknown>, ctx: Ctx): TodayView => {
    const id = textArg(args, 'id');
    const target = ctx.state.today.items.find((item) => item.id === id);
    if (!target) ctx.fail('任务不存在');
    const title = textArg(args, 'title').trim();
    if (!title) {
      ctx.toast({ title: '标题不能为空', kind: 'warn' });
      ctx.fail('标题不能为空');
    }
    target.title = title.slice(0, MAX_TITLE_LEN);
    ctx.toast({ title: '任务已更新', body: target.title.split('\n')[0] });
    return publish(ctx);
  },

  /** 在指定任务之后插入一条「新子任务」，层级最多三级。 */
  'today-child': (args: Record<string, unknown>, ctx: Ctx): TodayView => {
    const id = textArg(args, 'id');
    if (!ctx.state.today.items.some((item) => item.id === id)) ctx.fail('任务不存在');
    ctx.state.today.items = addChild(ctx.state.today.items, id, '新子任务');
    return publish(ctx);
  },

  /** 详情弹窗里的删除，与 `today-delete` 同一套规则与文案。 */
  'today-task-delete': (args: Record<string, unknown>, ctx: Ctx): TodayView => {
    const id = textArg(args, 'id');
    const target = ctx.state.today.items.find((item) => item.id === id);
    if (!target) ctx.fail('任务不存在');
    const kids = descendantCount(ctx.state.today.items, id);
    ctx.state.today.items = remove(ctx.state.today.items, id);
    ctx.toast({
      title: '已删除',
      body: kids > 0 ? `${target.title} 及 ${kids} 个子任务` : target.title,
    });
    return publish(ctx);
  },
};
