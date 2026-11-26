/**
 * @file 09 计划任务看板的命令处理器。
 *
 * 看板的分组、行数、宽度与任务树都存在 `state.board`，视图由本文件现算：
 * 每个任务带直接子任务的完成统计（`TaskView.children`），分组带完成数与总数。
 * 任务增删、勾选与层级调整复用 `src/mock/ops/task-ops.ts`，Markdown 解析复用
 * `src/mock/ops/markdown.ts`。所有改数据的命令都会发 `task-tree://changed`，
 * 看板 store 收到事件后整体替换视图。
 *
 * 弹窗里的草稿（新增分组、分组管理、Markdown 导入）也由本文件持有：
 * 界面只负责打开/关闭弹窗与输入文字，校验、id 生成、行分配与提示条都在这里。
 */
import {
  LANE_COLORS,
  MAX_LANE_NAME_LEN,
  MAX_LANE_WIDTH,
  MAX_QUICK_TASK_LEN,
  MIN_LANE_WIDTH,
} from '../../api/contract';
import { EVENT_NAMES } from '../../api/events';
import type { BoardView, Id, LaneView, TaskView } from '../../api/types';
import { createCtx, type Ctx } from '../context';
import { parseBoardMarkdown, parseMarkdown, toBoardMarkdown, toMarkdown } from '../ops/markdown';
import { add, addAtTop, createTaskId, levelOf, remove, setLevel, stats, toggle } from '../ops/task-ops';
import { registerRepublisher } from '../republish';
import { state } from '../state';

/** 分组管理弹窗里的一行草稿。 */
interface GroupRow {
  /** 分组 id；新建分组用 `g` 前缀的临时 id。 */
  id: Id;
  /** 分组名称，未保存前的输入值。 */
  name: string;
  /** 主题色。 */
  color: string;
}

/** Markdown 导入弹窗的导入方式。 */
type ImportMode = 'replace' | 'append';

/** 看板视图的附加字段：只在对应弹窗打开时出现，界面读原始返回值即可。 */
interface BoardExtras {
  /** 新增分组弹窗的默认配色。 */
  laneDraft?: { color: string };
  /** 分组管理弹窗的草稿行。 */
  groupDraft?: GroupRow[];
  /** 导入弹窗的默认方式。 */
  mdImport?: { text: string; mode: ImportMode };
  /** 当前导入方式。 */
  mdMode?: ImportMode;
  /** 导出弹窗的 Markdown 文本。 */
  exportText?: string;
}

/** 看板视图里的分组，额外携带已序列化的 Markdown 文本供编辑区显示。 */
type LaneResult = LaneView & { mdText: string };

/** 附加字段与视图的组合，用作命令返回值。 */
type BoardResult = Omit<BoardView, 'lanes'> & { lanes: LaneResult[] } & BoardExtras;

/** 分组管理弹窗模块级草稿；弹窗关闭后保留到下次 `group-open` 覆盖。 */
let groupDraft: GroupRow[] = [];

/** 清空分组管理弹窗的草稿行，供 `window.__jjMock.seed()` 复位界面状态。 */
export function resetBoardUi(): void {
  groupDraft = [];
}

/** 读取字符串参数。 */
function str(args: Record<string, unknown>, key: string): string {
  const value = args[key];
  return typeof value === 'string' ? value : '';
}

/** 读取数字参数，非法时用 `fallback`。 */
function num(args: Record<string, unknown>, key: string, fallback: number): number {
  const value = Number(args[key]);
  return Number.isFinite(value) ? value : fallback;
}

/** 按 id 找分组。 */
function findLane(id: string) {
  return state.board.lanes.find((lane) => lane.id === id);
}

/** 找到任务所在的分组与下标。 */
function findTask(taskId: string): { lane: (typeof state.board.lanes)[number]; index: number } | null {
  for (const lane of state.board.lanes) {
    const index = lane.tasks.findIndex((task) => task.id === taskId);
    if (index >= 0) return { lane, index };
  }
  return null;
}

/** 把分组里的存储任务转成带子任务统计的视图任务。 */
function toTaskViews(tasks: readonly { id: Id; title: string; level: 1 | 2 | 3; done: boolean }[]): TaskView[] {
  return tasks.map((task) => ({
    id: task.id,
    title: task.title,
    level: task.level,
    done: task.done,
    children: stats(tasks, task.id),
  }));
}

/**
 * 计算看板视图。
 *
 * @returns 分组视图、行数、宽度与全盘完成数
 */
function buildView(): BoardResult {
  const lanes: LaneResult[] = state.board.lanes.map((lane) => ({
    id: lane.id,
    name: lane.name,
    color: lane.color,
    row: lane.row,
    folded: lane.folded,
    mode: lane.mode,
    tasks: toTaskViews(lane.tasks),
    // Markdown 文本由 Mock 序列化，界面只负责显示与回传输入。
    mdText: toMarkdown(lane.tasks),
    done: lane.tasks.filter((task) => task.done).length,
    total: lane.tasks.length,
  }));
  const total = state.board.lanes.reduce((sum, lane) => sum + lane.tasks.length, 0);
  const done = state.board.lanes.reduce(
    (sum, lane) => sum + lane.tasks.filter((task) => task.done).length,
    0,
  );
  return { lanes, lines: state.board.lines, laneWidth: state.board.laneWidth, done, total };
}

/** 发任务树事件并返回视图；`extras` 一起带回给打开中的弹窗。 */
function publish(ctx: Ctx, extras: BoardExtras = {}): BoardResult {
  const view: BoardResult = { ...buildView(), ...extras };
  ctx.emit(EVENT_NAMES.taskTreeChanged, view);
  return view;
}

// 共享数据被其它窗口改动后，重新拼一次看板视图广播出去。
registerRepublisher('board', () => {
  publish(createCtx());
});

/** 只读命令的返回值：不发事件，避免无谓的重渲染。 */
function snapshot(extras: BoardExtras = {}): BoardResult {
  return { ...buildView(), ...extras };
}

/**
 * 按分组顺序把分组平均分配到当前行数。
 * 多的余数从前面的行开始多一个，允许出现空行（R09-04）。
 */
function evenDistributeRows(): void {
  const rows = state.board.lines;
  const lanes = state.board.lanes;
  const base = Math.floor(lanes.length / rows);
  const remainder = lanes.length % rows;
  let cursor = 0;
  for (let row = 0; row < rows; row += 1) {
    const count = base + (row < remainder ? 1 : 0);
    for (let i = 0; i < count; i += 1) {
      lanes[cursor].row = row;
      cursor += 1;
    }
  }
}

/** 把任务追加到指定分组末尾；分组不存在时返回 `false`。 */
function appendTask(laneId: string, title: string): boolean {
  const lane = findLane(laneId);
  if (!lane) return false;
  lane.tasks = add(lane.tasks, title.slice(0, MAX_QUICK_TASK_LEN));
  return true;
}

/** 更新分组管理草稿里的一行。 */
function updateDraft(index: number, patch: Partial<GroupRow>): void {
  const row = groupDraft[index];
  if (!row) return;
  groupDraft[index] = { ...row, ...patch };
}

/** 读取分组管理草稿的副本，避免界面直接改到 Mock 内部数组。 */
function draftCopy(): GroupRow[] {
  return groupDraft.map((row) => ({ ...row }));
}

/** 把 Markdown 文本写回某个分组；按行顺序复用原任务 id，其余字段保留。 */
function applyLaneMarkdown(laneId: string, text: string, ctx: Ctx): BoardResult {
  const lane = findLane(laneId);
  if (!lane) return snapshot();
  lane.tasks = parseMarkdown(text).map((task, index) => ({
    ...task,
    id: lane.tasks[index]?.id ?? task.id,
  }));
  return publish(ctx);
}

/** 命令表。 */
export default {
  /** 读取整个看板。 */
  'board.get': (): BoardView => buildView(),

  /** 切换分组行数并按分组顺序平均分配。 */
  'board-lines': (args: Record<string, unknown>, ctx: Ctx): BoardResult => {
    const n = Math.min(3, Math.max(1, Math.round(num(args, 'n', 2))));
    state.board.lines = n as 1 | 2 | 3;
    // 分组行数也是设置项（需求 R02-06）：三份设置副本按保存语义一起更新。
    state.configSaved.boardLines = n as 1 | 2 | 3;
    state.configDraft.boardLines = n as 1 | 2 | 3;
    state.configApplied.boardLines = n as 1 | 2 | 3;
    evenDistributeRows();
    return publish(ctx);
  },

  /** 点「新增分组」：返回默认配色，弹窗由界面打开。 */
  'board-add-lane': (): BoardResult =>
    snapshot({ laneDraft: { color: LANE_COLORS[state.board.lanes.length % LANE_COLORS.length] } }),

  /** 创建分组；名称为空时提示并返回失败，弹窗保持打开。 */
  'lane-create': (args: Record<string, unknown>, ctx: Ctx): BoardResult | { ok: false; message: string } => {
    const name = str(args, 'name').trim().slice(0, MAX_LANE_NAME_LEN);
    if (!name) {
      ctx.toast({ kind: 'warn', title: '先给分组起个名字', body: '名称不能为空。' });
      return { ok: false, message: '名称不能为空' };
    }
    const color = str(args, 'color') || LANE_COLORS[state.board.lanes.length % LANE_COLORS.length];
    state.board.lanes.push({
      id: ctx.id('l'),
      name,
      color,
      row: state.board.lines - 1,
      folded: false,
      mode: 'card',
      tasks: [],
    });
    ctx.toast({ title: '分组已创建', body: `${name} · 共 ${state.board.lanes.length} 个分组` });
    return publish(ctx);
  },

  /** 删除分组；只剩一个时拒绝。 */
  'lane-del': (args: Record<string, unknown>, ctx: Ctx): BoardResult => {
    const lane = findLane(str(args, 'id'));
    if (!lane) return snapshot();
    if (state.board.lanes.length <= 1) {
      ctx.toast({ kind: 'warn', title: '至少保留一个分组', body: '可以改名或清空任务，但不能删掉最后一个。' });
      return snapshot();
    }
    state.board.lanes = state.board.lanes.filter((item) => item.id !== lane.id);
    ctx.toast({ title: '分组已删除', body: lane.name });
    return publish(ctx);
  },

  /** 折叠/展开分组。 */
  'lane-fold': (args: Record<string, unknown>, ctx: Ctx): BoardResult => {
    const lane = findLane(str(args, 'id'));
    if (!lane) return snapshot();
    lane.folded = !lane.folded;
    return publish(ctx);
  },

  /** 卡片视图与 Markdown 视图互切。 */
  'lane-mode': (args: Record<string, unknown>, ctx: Ctx): BoardResult => {
    const lane = findLane(str(args, 'id'));
    if (!lane) return snapshot();
    lane.mode = lane.mode === 'card' ? 'md' : 'card';
    return publish(ctx);
  },

  /** 调整分组宽度，夹在 240–600 px，全组共用。 */
  'lane-resize': (args: Record<string, unknown>, ctx: Ctx): BoardResult => {
    const width = Math.round(num(args, 'width', state.board.laneWidth));
    state.board.laneWidth = Math.min(MAX_LANE_WIDTH, Math.max(MIN_LANE_WIDTH, width));
    return publish(ctx);
  },

  /**
   * 拖动换位：把分组放到目标行的指定列，并重排行序。
   *
   * `index` 是目标行「去掉被拖分组之后」的插入下标（0 到该行分组数）。
   * 先移除再插入，所以同行为内右移时不需要调用方补偏移；
   * 目标行原有的分组整体顺延，不会被替换。
   */
  'lane-move': (args: Record<string, unknown>, ctx: Ctx): BoardResult => {
    const lane = findLane(str(args, 'id'));
    if (!lane) return snapshot();
    const targetRow = Math.min(state.board.lines - 1, Math.max(0, Math.round(num(args, 'row', lane.row))));
    const fromRow = lane.row;
    const others = state.board.lanes.filter((item) => item.id !== lane.id);
    const rowPeers = others.filter((item) => item.row === targetRow);
    const insertAt = Math.min(Math.max(0, Math.round(num(args, 'index', rowPeers.length))), rowPeers.length);
    const anchor = rowPeers[insertAt];
    const lastPeer = rowPeers[rowPeers.length - 1];
    lane.row = targetRow;
    let next: typeof others;
    if (anchor) {
      // 插到该下标的分组之前。
      const globalIndex = others.indexOf(anchor);
      next = [...others.slice(0, globalIndex), lane, ...others.slice(globalIndex)];
    } else if (lastPeer) {
      // 下标等于行内分组数：追加到目标行末尾，仍让目标行整体靠前。
      const globalIndex = others.indexOf(lastPeer) + 1;
      next = [...others.slice(0, globalIndex), lane, ...others.slice(globalIndex)];
    } else {
      next = [...others, lane];
    }
    state.board.lanes = next;
    ctx.toast({
      title: fromRow === targetRow ? '分组已排序' : `分组已移动到第 ${targetRow + 1} 行`,
      body: '看板会按新的行与顺序排列。',
    });
    return publish(ctx);
  },

  /** 分组顶部快速输入：非空标题插到本组最前。 */
  'lane-task-add': (args: Record<string, unknown>, ctx: Ctx): BoardResult => {
    const lane = findLane(str(args, 'laneId'));
    const title = str(args, 'title').trim().slice(0, MAX_QUICK_TASK_LEN);
    if (!lane || !title) return snapshot();
    lane.tasks = addAtTop(lane.tasks, title);
    ctx.toast({ title: '任务已添加', body: `${lane.name} · ${title}` });
    return publish(ctx);
  },

  /** 勾选/取消勾选任务，整棵子树同步并重排。 */
  'todo-toggle': (args: Record<string, unknown>, ctx: Ctx): BoardResult => {
    const found = findTask(str(args, 'taskId'));
    if (!found) return snapshot();
    found.lane.tasks = toggle(found.lane.tasks, found.lane.tasks[found.index].id);
    return publish(ctx);
  },

  /** 打开编辑弹窗：不改变数据，界面自行打开。 */
  'todo-edit': (): BoardResult => snapshot(),

  /** 删除任务及其子树。 */
  'todo-delete': (args: Record<string, unknown>, ctx: Ctx): BoardResult => {
    const found = findTask(str(args, 'taskId'));
    if (!found) return snapshot();
    const title = found.lane.tasks[found.index].title;
    found.lane.tasks = remove(found.lane.tasks, found.lane.tasks[found.index].id);
    ctx.toast({ title: '任务已删除', body: title });
    return publish(ctx);
  },

  /** 调整层级，整棵子树跟随；提示新层级。 */
  'todo-level': (args: Record<string, unknown>, ctx: Ctx): BoardResult => {
    const taskId = str(args, 'taskId');
    const found = findTask(taskId);
    if (!found) return snapshot();
    const delta = num(args, 'delta', 0);
    found.lane.tasks = setLevel(found.lane.tasks, taskId, delta);
    const level = levelOf(found.lane.tasks, taskId) ?? 1;
    ctx.toast({ title: '层级已调整', body: `第 ${level} 级` });
    return publish(ctx);
  },

  /** 保存任务标题：标题为空时返回失败，界面保持弹窗打开。 */
  'task-save': (args: Record<string, unknown>, ctx: Ctx): BoardResult | { ok: false; message: string } => {
    const title = str(args, 'title').trim();
    if (!title) return { ok: false, message: '标题不能为空' };
    const taskId = str(args, 'taskId');
    if (taskId) {
      const found = findTask(taskId);
      if (!found) return snapshot();
      found.lane.tasks[found.index] = { ...found.lane.tasks[found.index], title };
      ctx.toast({ title: '任务已更新', body: title.split('\n')[0] });
      return publish(ctx);
    }
    if (!appendTask(str(args, 'laneId'), title)) return snapshot();
    ctx.toast({ title: '任务已新增', body: title.split('\n')[0] });
    return publish(ctx);
  },

  /** 编辑弹窗里的删除：与卡片上的删除同一套逻辑。 */
  'task-delete': (args: Record<string, unknown>, ctx: Ctx): BoardResult => {
    const taskId = str(args, 'taskId');
    const found = findTask(taskId);
    if (!found) return snapshot();
    const title = found.lane.tasks[found.index].title;
    found.lane.tasks = remove(found.lane.tasks, taskId);
    ctx.toast({ title: '任务已删除', body: title });
    return publish(ctx);
  },

  /** 打开分组管理：把当前分组拷进弹窗草稿。 */
  'group-open': (): BoardResult => {
    groupDraft = state.board.lanes.map((lane) => ({ id: lane.id, name: lane.name, color: lane.color }));
    return snapshot({ groupDraft: draftCopy() });
  },

  /** 分组管理里新增一行草稿。 */
  'group-add': (_args: Record<string, unknown>, ctx: Ctx): BoardResult => {
    groupDraft.push({
      id: ctx.id('g'),
      name: '新分组',
      color: LANE_COLORS[groupDraft.length % LANE_COLORS.length],
    });
    return snapshot({ groupDraft: draftCopy() });
  },

  /** 草稿行上移。 */
  'group-up': (args: Record<string, unknown>): BoardResult => {
    const index = Math.round(num(args, 'index', -1));
    if (index > 0 && index < groupDraft.length) {
      [groupDraft[index - 1], groupDraft[index]] = [groupDraft[index], groupDraft[index - 1]];
    }
    return snapshot({ groupDraft: draftCopy() });
  },

  /** 草稿行下移。 */
  'group-down': (args: Record<string, unknown>): BoardResult => {
    const index = Math.round(num(args, 'index', -1));
    if (index >= 0 && index < groupDraft.length - 1) {
      [groupDraft[index], groupDraft[index + 1]] = [groupDraft[index + 1], groupDraft[index]];
    }
    return snapshot({ groupDraft: draftCopy() });
  },

  /** 更换草稿行的配色。 */
  'group-color': (args: Record<string, unknown>): BoardResult => {
    const index = Math.round(num(args, 'index', -1));
    const color = str(args, 'color');
    if (color) updateDraft(index, { color });
    return snapshot({ groupDraft: draftCopy() });
  },

  /** 修改草稿行的名称，超出 24 字截断。 */
  'group-name': (args: Record<string, unknown>): BoardResult => {
    const index = Math.round(num(args, 'index', -1));
    updateDraft(index, { name: str(args, 'name').slice(0, MAX_LANE_NAME_LEN) });
    return snapshot({ groupDraft: draftCopy() });
  },

  /** 删除草稿行；分组任务随之删除，提示与结果对齐。 */
  'group-del': (args: Record<string, unknown>, ctx: Ctx): BoardResult => {
    const index = Math.round(num(args, 'index', -1));
    const row = groupDraft[index];
    if (!row) return snapshot({ groupDraft: draftCopy() });
    if (groupDraft.length <= 1) {
      ctx.toast({ kind: 'warn', title: '至少保留一个分组', body: '不能删掉最后一个分组。' });
      return snapshot({ groupDraft: draftCopy() });
    }
    groupDraft.splice(index, 1);
    state.board.lanes = state.board.lanes.filter((lane) => lane.id !== row.id);
    ctx.toast({ title: '已删除分组', body: row.name });
    return publish(ctx, { groupDraft: draftCopy() });
  },

  /** 保存分组管理：应用名称、配色与顺序，新分组落到最后一行。 */
  'group-save': (_args: Record<string, unknown>, ctx: Ctx): BoardResult => {
    const existing = new Map(state.board.lanes.map((lane) => [lane.id, lane]));
    state.board.lanes = groupDraft.map((row) => {
      const name = row.name.trim().slice(0, MAX_LANE_NAME_LEN) || '未命名分组';
      const lane = existing.get(row.id);
      if (lane) return { ...lane, name, color: row.color };
      return {
        id: row.id,
        name,
        color: row.color,
        row: state.board.lines - 1,
        folded: false,
        mode: 'card',
        tasks: [],
      };
    });
    const count = state.board.lanes.length;
    ctx.toast({ title: '分组已保存', body: `${count} 个分组` });
    return publish(ctx);
  },

  /** 打开导入弹窗：默认覆盖当前看板。 */
  'board-import': (): BoardResult => snapshot({ mdImport: { text: '', mode: 'replace' } }),

  /** Markdown 相关：切导入方式、把分组文本写回任务，二者以参数区分。 */
  'md-mode': (args: Record<string, unknown>, ctx: Ctx): BoardResult => {
    const laneId = str(args, 'laneId');
    if (laneId) return applyLaneMarkdown(laneId, str(args, 'text'), ctx);
    const mode: ImportMode = str(args, 'mode') === 'append' ? 'append' : 'replace';
    return snapshot({ mdMode: mode });
  },

  /** 执行导入：覆盖或追加，完成后关闭弹窗由界面负责。 */
  'md-import-run': (args: Record<string, unknown>, ctx: Ctx): BoardResult => {
    const text = str(args, 'text');
    const mode: ImportMode = str(args, 'mode') === 'append' ? 'append' : 'replace';
    const parsed = parseBoardMarkdown(text);
    if (parsed.length === 0) {
      ctx.toast({ kind: 'warn', title: '没有可导入的任务', body: '请粘贴包含 “- [ ] 任务” 的 Markdown 文本。' });
      return snapshot();
    }
    const stamp = Date.now();
    const made = parsed.map((lane, laneIndex) => ({
      id: `l${stamp}${laneIndex}`,
      name: lane.name,
      color: LANE_COLORS[laneIndex % LANE_COLORS.length],
      row: state.board.lines - 1,
      folded: false,
      mode: 'card' as const,
      tasks: lane.tasks.map((task) => ({ ...task, id: createTaskId() })),
    }));
    if (mode === 'append') {
      state.board.lanes = [...state.board.lanes, ...made];
    } else {
      state.board.lanes = made;
      evenDistributeRows();
    }
    const taskCount = made.reduce((sum, lane) => sum + lane.tasks.length, 0);
    ctx.toast({ title: '导入完成', body: `${made.length} 个分组 · ${taskCount} 个任务` });
    return publish(ctx);
  },

  /**
   * 导出整块看板为 Markdown，首行 `# 计划任务`。
   * 传 `copy: true` 表示剪贴板已由界面写入，这里只负责提示，不再返回文本。
   */
  'board-export': (args: Record<string, unknown>, ctx: Ctx): BoardResult => {
    if (args.copy === true) {
      ctx.toast({ title: '已复制到剪贴板', body: 'Markdown 已写入剪贴板。' });
      return snapshot();
    }
    return snapshot({
      exportText: toBoardMarkdown(state.board.lanes.map((lane) => ({ name: lane.name, tasks: lane.tasks }))),
    });
  },
};
