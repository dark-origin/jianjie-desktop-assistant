/**
 * 今日任务模板的 Mock 处理函数。
 *
 * 模板只存名称与条目（标题、层级、模板内勾选），不存优先级与日期；改动即时生效，
 * 不计设置中心的未保存标记（计划 3.7.2 取 02:280）。条目增删改与层级调整复用
 * `mock/ops/task-ops.ts`，Markdown 方言复用 `mock/ops/markdown.ts`。
 * 追加弹窗的状态（当前模板与勾选项）只在这里保存，界面每次打开都重新取一份视图。
 */
import { MAX_QUICK_TASK_LEN, MAX_TASK_DEPTH, MAX_TITLE_LEN } from '../../api/contract';
import { EVENT_NAMES } from '../../api/events';
import type {
  Id,
  TaskLevel,
  TemplateAppendView,
  TemplatesView,
} from '../../api/types';
import type { Ctx } from '../context';
import { parseMarkdown } from '../ops/markdown';
import {
  buildTemplatesView,
  notifyTemplates,
  selectTemplate,
  setTemplateMarkdownMode,
} from '../ops/shared-views';
import {
  addChild,
  createTaskId,
  levelOf,
  remove,
  setLevel,
  toggle,
} from '../ops/task-ops';
import { buildTodayView } from '../ops/today-view';
import { registerRepublisher } from '../republish';
import type { MockState, MockTemplate } from '../seed';

registerRepublisher('templates', () => notifyTemplates());

/** 追加弹窗当前选中的模板 id；空串表示回落到当前模板。 */
let appendTemplateId: Id | '' = '';
/** 追加弹窗当前勾选的条目 id。 */
let appendChecked = new Set<string>();

/** 清空追加弹窗的模板选择与勾选，供 `window.__jjMock.seed()` 复位界面状态。 */
export function resetTemplatesUi(): void {
  appendTemplateId = '';
  appendChecked = new Set<string>();
}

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

/** 把数值夹到 1–3 的合法层级。 */
function clampLevel(value: number): TaskLevel {
  return Math.min(MAX_TASK_DEPTH, Math.max(1, value)) as TaskLevel;
}

/**
 * 读取当前选中的模板。
 *
 * @param state Mock 状态
 * @returns 选中的模板；没有模板时返回 `null`
 */
function currentTemplate(state: MockState): MockTemplate | null {
  const { selectedId } = buildTemplatesView();
  return state.templates.find((template) => template.id === selectedId) ?? null;
}

/**
 * 读取追加弹窗使用的模板：优先上次选中的，否则回落到当前模板。
 *
 * @param state Mock 状态
 * @returns 模板；没有模板时返回 `null`
 */
function appendTemplate(state: MockState): MockTemplate | null {
  return state.templates.find((template) => template.id === appendTemplateId)
    ?? currentTemplate(state);
}

/**
 * 判断今日清单里是否已有同名条目。
 *
 * @param state Mock 状态
 * @param title 待判断标题
 * @returns 已有同名条目时为 `true`
 */
function inToday(state: MockState, title: string): boolean {
  return state.today.items.some((item) => item.title === title);
}

/**
 * 按「今日没有同名」生成默认勾选集合。
 *
 * @param state Mock 状态
 * @param template 模板
 * @returns 默认勾选的条目 id
 */
function defaultChecked(state: MockState, template: MockTemplate): Set<string> {
  return new Set(
    template.items.filter((item) => !inToday(state, item.title)).map((item) => item.id),
  );
}

/**
 * 拼装追加弹窗视图。
 *
 * @param state Mock 状态
 * @returns 条目、勾选、计数与追加可用性
 */
function buildAppendView(state: MockState): TemplateAppendView {
  const template = appendTemplate(state);
  const items = (template?.items ?? []).map((item) => ({
    itemId: item.id,
    title: item.title,
    level: clampLevel(item.level),
    inToday: inToday(state, item.title),
  }));
  const checkedIds = items
    .filter((item) => !item.inToday && appendChecked.has(item.itemId))
    .map((item) => item.itemId);
  return {
    templateId: template?.id ?? '',
    items,
    checkedIds,
    canAppend: checkedIds.length > 0,
    countText: `已选 ${checkedIds.length} / ${items.length}`,
  };
}

/**
 * 用 Markdown 文本整体替换模板条目，按同下标保留旧条目 id 与完成状态。
 *
 * @param template 模板
 * @param text Markdown 文本
 */
function replaceFromMarkdown(template: MockTemplate, text: string): void {
  const previous = template.items;
  template.items = parseMarkdown(text).map((parsed, index) => {
    const old = previous[index];
    return old
      ? { ...old, title: parsed.title, level: parsed.level, done: parsed.done }
      : parsed;
  });
}

/**
 * 把追加弹窗里勾选的条目接到今日清单末尾。
 *
 * 层级按模板里的相对关系重算：父条目的有效层级 +1，最深三级；
 * 今日已有同名或标题为空的条目计入跳过。
 *
 * @param state Mock 状态
 * @param template 来源模板
 * @returns 新增条数与跳过条数
 */
function appendToToday(state: MockState, template: MockTemplate): { added: number; skipped: number } {
  const stack: { level: number; eff: number }[] = [];
  const picks: { title: string; level: TaskLevel }[] = [];
  for (const item of template.items) {
    if (!appendChecked.has(item.id)) continue;
    while (stack.length > 0 && stack[stack.length - 1].level >= item.level) stack.pop();
    const parent = stack[stack.length - 1];
    const level = parent ? clampLevel(parent.eff + 1) : (1 as TaskLevel);
    stack.push({ level: item.level, eff: level });
    picks.push({ title: item.title, level });
  }

  const titles = new Set(state.today.items.map((item) => item.title));
  let added = 0;
  let skipped = 0;
  for (const pick of picks) {
    const title = pick.title.trim();
    if (!title || titles.has(title)) {
      skipped += 1;
      continue;
    }
    state.today.items.push({ id: createTaskId(), title, level: pick.level, done: false });
    titles.add(title);
    added += 1;
  }
  return { added, skipped };
}

/** 命令表：今日任务模板的全部命令。 */
export default {
  /** 拉取模板视图。 */
  'templates.get': (_args: Record<string, unknown>, _ctx: Ctx): TemplatesView => buildTemplatesView(),

  /** 选中一个模板。 */
  'tpl-select': (args: Record<string, unknown>, ctx: Ctx): TemplatesView => {
    const id = textArg(args, 'id');
    if (ctx.state.templates.some((template) => template.id === id)) selectTemplate(id);
    return buildTemplatesView();
  },

  /** 新增「新模板」，内含一条「第一件事」并立即选中。 */
  'tpl-add': (_args: Record<string, unknown>, ctx: Ctx): TemplatesView => {
    const template: MockTemplate = {
      id: ctx.id('tp'),
      name: '新模板',
      items: [{ id: createTaskId(), title: '第一件事', level: 1, done: false }],
    };
    ctx.state.templates.push(template);
    selectTemplate(template.id);
    return notifyTemplates();
  },

  /** 用今日清单的标题与层级生成模板，不复制完成状态。 */
  'tpl-capture': (_args: Record<string, unknown>, ctx: Ctx): TemplatesView => {
    const today = ctx.state.today.items;
    if (today.length === 0) {
      ctx.toast({ kind: 'warn', title: '今天还没有任务', body: '先在今日任务窗口写几条，再生成模板。' });
      return buildTemplatesView();
    }
    const template: MockTemplate = {
      id: ctx.id('tp'),
      name: `今日清单 ${today.length} 条`,
      items: today.map((item) => ({ id: createTaskId(), title: item.title, level: item.level, done: false })),
    };
    ctx.state.templates.push(template);
    selectTemplate(template.id);
    ctx.toast({ title: '已生成模板', body: `共 ${template.items.length} 条任务，可在今日任务里一键套用。` });
    return notifyTemplates();
  },

  /** 删除一个模板，删后选中剩下的第一条。 */
  'tpl-del': (args: Record<string, unknown>, ctx: Ctx): TemplatesView => {
    const id = textArg(args, 'id');
    if (!ctx.state.templates.some((template) => template.id === id)) return buildTemplatesView();
    ctx.state.templates = ctx.state.templates.filter((template) => template.id !== id);
    selectTemplate(ctx.state.templates[0]?.id ?? null);
    return notifyTemplates();
  },

  /** 改名；清空后变成「未命名模板」。 */
  'tpl-name': (args: Record<string, unknown>, ctx: Ctx): TemplatesView => {
    const template = ctx.state.templates.find((item) => item.id === textArg(args, 'id'));
    if (!template) return buildTemplatesView();
    template.name = textArg(args, 'name').trim() || '未命名模板';
    return notifyTemplates();
  },

  /**
   * 切换卡片与 Markdown 写法；带 `text` 时按方言整体回写条目。
   */
  'tpl-md': (args: Record<string, unknown>, ctx: Ctx): TemplatesView => {
    const template = currentTemplate(ctx.state);
    const text = args.text;
    if (template && typeof text === 'string') {
      replaceFromMarkdown(template, text);
      return notifyTemplates();
    }
    setTemplateMarkdownMode(!buildTemplatesView().markdownMode);
    return notifyTemplates();
  },

  /** 在末尾新增一条一级条目；输入为空时叫「新任务」。 */
  'tpl-item-new': (args: Record<string, unknown>, ctx: Ctx): TemplatesView => {
    const template = currentTemplate(ctx.state);
    if (!template) return buildTemplatesView();
    const typed = textArg(args, 'title').trim().slice(0, MAX_QUICK_TASK_LEN);
    template.items.push({ id: createTaskId(), title: typed || '新任务', level: 1, done: false });
    setTemplateMarkdownMode(false);
    return notifyTemplates();
  },

  /** 保存条目标题；空标题提示后不写入。 */
  'tpl-item-save': (args: Record<string, unknown>, ctx: Ctx): TemplatesView => {
    const template = currentTemplate(ctx.state);
    const item = template?.items.find((entry) => entry.id === textArg(args, 'id'));
    if (!item) ctx.fail('条目不存在');
    const title = textArg(args, 'title').trim();
    if (!title) {
      ctx.toast({ kind: 'warn', title: '标题不能为空' });
      ctx.fail('标题不能为空');
    }
    item.title = title.slice(0, MAX_TITLE_LEN);
    return notifyTemplates();
  },

  /** 删除条目及其整棵子树；详情弹窗里删除时静默，不额外弹提示条。 */
  'tpl-item-delete': (args: Record<string, unknown>, ctx: Ctx): TemplatesView => {
    const template = currentTemplate(ctx.state);
    const item = template?.items.find((entry) => entry.id === textArg(args, 'id'));
    if (!template || !item) ctx.fail('条目不存在');
    template.items = remove(template.items, item.id);
    if (args.silent !== true) ctx.toast({ title: '模板待办已删除', body: item.title });
    return notifyTemplates();
  },

  /** 勾选或取消勾选条目，整棵子树同步并重排。 */
  'tpl-item-toggle': (args: Record<string, unknown>, ctx: Ctx): TemplatesView => {
    const template = currentTemplate(ctx.state);
    const id = textArg(args, 'id');
    if (!template || !template.items.some((item) => item.id === id)) ctx.fail('条目不存在');
    template.items = toggle(template.items, id);
    setTemplateMarkdownMode(false);
    return notifyTemplates();
  },

  /** 调整条目层级，整棵子树跟随。 */
  'tpl-item-level': (args: Record<string, unknown>, ctx: Ctx): TemplatesView => {
    const template = currentTemplate(ctx.state);
    const id = textArg(args, 'id');
    const before = template ? levelOf(template.items, id) : null;
    if (!template || before === null) ctx.fail('条目不存在');
    const delta = Math.trunc(Number(args.delta));
    template.items = setLevel(template.items, id, Number.isFinite(delta) ? delta : 0);
    const after = levelOf(template.items, id) ?? before;
    if (after !== before) ctx.toast({ title: '层级已调整', body: `第 ${after} 级` });
    return notifyTemplates();
  },

  /** 在条目后插入一条「新子任务」，层级最多三级。 */
  'tpl-item-child': (args: Record<string, unknown>, ctx: Ctx): TemplatesView => {
    const template = currentTemplate(ctx.state);
    const id = textArg(args, 'id');
    if (!template || !template.items.some((item) => item.id === id)) ctx.fail('条目不存在');
    template.items = addChild(template.items, id, '新子任务');
    setTemplateMarkdownMode(false);
    return notifyTemplates();
  },

  /** 打开追加弹窗：没有模板时只给提示。 */
  'tpl-append-open': (_args: Record<string, unknown>, ctx: Ctx): TemplateAppendView => {
    const template = currentTemplate(ctx.state) ?? ctx.state.templates[0];
    if (!template) {
      ctx.toast({ kind: 'warn', title: '还没有模板', body: '去设置里的「今日任务模板」先新增一个。' });
      ctx.fail('还没有模板，去设置里的「今日任务模板」先新增一个。');
    }
    appendTemplateId = template.id;
    appendChecked = defaultChecked(ctx.state, template);
    return buildAppendView(ctx.state);
  },

  /** 在追加弹窗里换一个模板，勾选按今日已有情况重算。 */
  'tpl-append-tpl': (args: Record<string, unknown>, ctx: Ctx): TemplateAppendView => {
    const template = ctx.state.templates.find((item) => item.id === textArg(args, 'id'));
    if (template) {
      appendTemplateId = template.id;
      appendChecked = defaultChecked(ctx.state, template);
    }
    return buildAppendView(ctx.state);
  },

  /** 勾选或取消一条可追加条目；今日已有的条目忽略。 */
  'tpl-append-toggle': (args: Record<string, unknown>, ctx: Ctx): TemplateAppendView => {
    const template = appendTemplate(ctx.state);
    const item = template?.items.find((entry) => entry.id === textArg(args, 'id'));
    if (item && !inToday(ctx.state, item.title)) {
      if (appendChecked.has(item.id)) appendChecked.delete(item.id);
      else appendChecked.add(item.id);
    }
    return buildAppendView(ctx.state);
  },

  /** 全选：只勾今天没有的条目。 */
  'tpl-append-all': (_args: Record<string, unknown>, ctx: Ctx): TemplateAppendView => {
    const template = appendTemplate(ctx.state);
    appendChecked = template ? defaultChecked(ctx.state, template) : new Set();
    return buildAppendView(ctx.state);
  },

  /** 全不选。 */
  'tpl-append-none': (_args: Record<string, unknown>, ctx: Ctx): TemplateAppendView => {
    appendChecked = new Set();
    return buildAppendView(ctx.state);
  },

  /** 追加：接到今日清单末尾，跳过重名，并广播今日与模板视图。 */
  'tpl-append-ok': (_args: Record<string, unknown>, ctx: Ctx): TemplateAppendView => {
    const template = appendTemplate(ctx.state);
    if (!template || appendChecked.size === 0) return buildAppendView(ctx.state);
    const result = appendToToday(ctx.state, template);
    if (result.added > 0) {
      const suffix = result.skipped > 0 ? `，跳过 ${result.skipped} 条` : '';
      ctx.toast({ title: `已追加 ${result.added} 条`, body: `来自「${template.name}」${suffix}` });
    } else {
      ctx.toast({ kind: 'warn', title: '没有可追加的条目', body: '勾选的内容今日已经有了。' });
    }
    ctx.emit(EVENT_NAMES.todayChanged, buildTodayView(ctx.state));
    notifyTemplates();
    return buildAppendView(ctx.state);
  },
};
