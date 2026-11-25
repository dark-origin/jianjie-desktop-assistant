/**
 * 任务树算法：在扁平 `TaskItem[]` 上做增删改与层级调整。
 *
 * 扁平数组的层级规则：`level` 取值 1–3，数组顺序即显示顺序；
 * 一条任务的子树是它之后连续出现的、层级大于它的条目。
 * 今日清单、模板、看板分组共用这一份实现，避免三处各写一套。
 */
import { MAX_TASK_DEPTH } from '../../api/contract';
import type { Id, TaskItem, TaskLevel } from '../../api/types';

/** 直接子任务的完成统计，没有子任务时为 `null`。 */
export type TaskStats = { done: number; total: number } | null;

/** 上一次生成 id 的时间戳，保证同一毫秒内连续新建也各不相同。 */
let lastTaskStamp = 0;

/**
 * 生成任务 id：`i` + 时间戳的 36 进制。
 * 同一毫秒内重复调用时递增时间戳，保证唯一。
 */
export function createTaskId(): Id {
  const now = Date.now();
  lastTaskStamp = now > lastTaskStamp ? now : lastTaskStamp + 1;
  return `i${lastTaskStamp.toString(36)}`;
}

/** 把数值夹到 1–3 的合法层级。 */
function clampLevel(value: number): TaskLevel {
  return Math.min(MAX_TASK_DEPTH, Math.max(1, value)) as TaskLevel;
}

/** 查找任务下标，未找到返回 -1。 */
function indexOf(items: readonly TaskItem[], id: Id): number {
  return items.findIndex((item) => item.id === id);
}

/** 返回以 `index` 为根的子树的结束下标（不含），即第一条层级不深于它的条目。 */
function subtreeEnd(items: readonly TaskItem[], index: number): number {
  const level = items[index].level;
  let end = index + 1;
  while (end < items.length && items[end].level > level) {
    end += 1;
  }
  return end;
}

/** 返回最近的祖先下标；没有祖先（一级任务）时返回 -1。 */
function parentIndexOf(items: readonly TaskItem[], index: number): number {
  const level = items[index].level;
  for (let i = index - 1; i >= 0; i -= 1) {
    if (items[i].level < level) {
      return i;
    }
  }
  return -1;
}

/**
 * 勾选或取消勾选一条任务：整棵子树与它同步取反。
 *
 * 完成后把整棵子树移到同级未完成项之后；取消完成时按同样规则回到未完成区。
 * 排序只发生在该任务所在的同级分组内，跨层级的相对位置不变。
 *
 * @param items 任务清单
 * @param id 目标任务 id
 * @returns 新的任务清单；id 不存在时返回原清单副本
 */
export function toggle(items: readonly TaskItem[], id: Id): TaskItem[] {
  const index = indexOf(items, id);
  if (index < 0) {
    return items.slice();
  }
  const end = subtreeEnd(items, index);
  const done = !items[index].done;
  const next = items.slice();
  for (let i = index; i < end; i += 1) {
    next[i] = { ...next[i], done };
  }
  return reorderSiblings(next, index);
}

/**
 * 把 `index` 所在同级的子树块按「未完成在前、完成后」重排，保持各自原有顺序。
 * 需要重排的区域是父任务的子任务区；一级任务覆盖整个清单。
 */
function reorderSiblings(items: TaskItem[], index: number): TaskItem[] {
  const parent = parentIndexOf(items, index);
  const regionStart = parent < 0 ? 0 : parent + 1;
  const regionEnd = parent < 0 ? items.length : subtreeEnd(items, parent);
  const level = items[index].level;
  const blocks: TaskItem[][] = [];
  for (let i = regionStart; i < regionEnd;) {
    const blockEnd = subtreeEnd(items, i);
    // 只有与目标同级的条目参与兄弟排序，更深层级已包含在各自的块里。
    if (items[i].level === level) {
      blocks.push(items.slice(i, blockEnd));
    }
    i = blockEnd;
  }
  const doneFirst = blocks.filter((block) => !block[0].done);
  const doneLast = blocks.filter((block) => block[0].done);
  const ordered = [...doneFirst, ...doneLast].flat();
  return [...items.slice(0, regionStart), ...ordered, ...items.slice(regionEnd)];
}

/**
 * 调整一条任务的层级，整棵子树跟着移动。
 *
 * 目标层级夹在 1–3；子树各层同步加减同一幅度，
 * 并且不超过三级（祖先已到二级时子孙仍压在三级）。
 *
 * @param items 任务清单
 * @param id 目标任务 id
 * @param delta 层级增量，通常为 +1（Tab）或 -1（Shift+Tab）
 * @returns 新的任务清单；无法移动时返回原清单副本
 */
export function setLevel(items: readonly TaskItem[], id: Id, delta: number): TaskItem[] {
  const index = indexOf(items, id);
  if (index < 0) {
    return items.slice();
  }
  const node = items[index];
  const target = Math.min(MAX_TASK_DEPTH, Math.max(1, node.level + delta));
  const diff = target - node.level;
  if (diff === 0) {
    return items.slice();
  }
  const end = subtreeEnd(items, index);
  const next = items.slice();
  for (let i = index; i < end; i += 1) {
    next[i] = { ...next[i], level: clampLevel(items[i].level + diff) };
  }
  return next;
}

/**
 * 删除一条任务，连带删除它的整棵子树。
 *
 * @param items 任务清单
 * @param id 目标任务 id
 * @returns 新的任务清单；id 不存在时返回原清单副本
 */
export function remove(items: readonly TaskItem[], id: Id): TaskItem[] {
  const index = indexOf(items, id);
  if (index < 0) {
    return items.slice();
  }
  const end = subtreeEnd(items, index);
  return [...items.slice(0, index), ...items.slice(end)];
}

/**
 * 在指定任务之后插入一条子任务，插在该任务整棵子树之后。
 * 子任务层级为 `min(父级 + 1, 3)`；父级已是三级时新条目同级排在后面。
 *
 * @param items 任务清单
 * @param id 父任务 id
 * @param title 新任务标题
 * @returns 新的任务清单；父任务不存在时不插入，返回原清单副本
 */
export function addChild(items: readonly TaskItem[], id: Id, title: string): TaskItem[] {
  const index = indexOf(items, id);
  if (index < 0) {
    return items.slice();
  }
  const insertAt = subtreeEnd(items, index);
  const child: TaskItem = {
    id: createTaskId(),
    title,
    level: clampLevel(items[index].level + 1),
    done: false,
  };
  return [...items.slice(0, insertAt), child, ...items.slice(insertAt)];
}

/**
 * 在清单末尾追加一条一级任务。
 *
 * @param items 任务清单
 * @param title 新任务标题
 * @returns 新的任务清单
 */
export function add(items: readonly TaskItem[], title: string): TaskItem[] {
  return [...items, { id: createTaskId(), title, level: 1, done: false }];
}

/**
 * 在清单最前面插入一条一级任务，用于看板快速输入。
 *
 * @param items 任务清单
 * @param title 新任务标题
 * @returns 新的任务清单
 */
export function addAtTop(items: readonly TaskItem[], title: string): TaskItem[] {
  return [{ id: createTaskId(), title, level: 1, done: false }, ...items];
}

/**
 * 读取一条任务的层级。
 *
 * @param items 任务清单
 * @param id 目标任务 id
 * @returns 层级；id 不存在时返回 `null`
 */
export function levelOf(items: readonly TaskItem[], id: Id): TaskLevel | null {
  const index = indexOf(items, id);
  return index < 0 ? null : items[index].level;
}

/**
 * 统计一条任务的直接子任务完成情况（不含孙级）。
 *
 * @param items 任务清单
 * @param id 目标任务 id
 * @returns `{ done, total }`；没有子任务或 id 不存在时返回 `null`
 */
export function stats(items: readonly TaskItem[], id: Id): TaskStats {
  const index = indexOf(items, id);
  if (index < 0) {
    return null;
  }
  const end = subtreeEnd(items, index);
  const childLevel = items[index].level + 1;
  let done = 0;
  let total = 0;
  for (let i = index + 1; i < end; i += 1) {
    if (items[i].level === childLevel) {
      total += 1;
      if (items[i].done) {
        done += 1;
      }
    }
  }
  return total === 0 ? null : { done, total };
}

/**
 * 判断一条任务是否是另一条任务的后代（不含自身）。
 *
 * @param items 任务清单
 * @param id 待判断的任务 id
 * @param ancestorId 祖先任务 id
 * @returns 是后代时为 `true`
 */
export function isDescendantOf(items: readonly TaskItem[], id: Id, ancestorId: Id): boolean {
  const ancestor = indexOf(items, ancestorId);
  const target = indexOf(items, id);
  if (ancestor < 0 || target < 0 || ancestor === target) {
    return false;
  }
  return target > ancestor && target < subtreeEnd(items, ancestor);
}
