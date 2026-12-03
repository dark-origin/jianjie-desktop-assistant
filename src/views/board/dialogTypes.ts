/**
 * @file 看板弹窗的视图侧类型。
 *
 * Mock 的看板视图固定为 `BoardView`，弹窗需要的草稿数据以附加字段随命令返回；
 * 这里集中声明附加字段与带 Markdown 文本的分组，供各组件收窄使用。
 */
import type { BoardView, LaneView } from '../../api/types';

/** 类别管理弹窗里的一行。 */
export interface CategoryRow {
  /** 类别 id。 */
  id: string;
  /** 名称输入值。 */
  name: string;
  /** 主题色。 */
  color: string;
}

/** 分组管理弹窗里的一行。 */
export interface GroupRow {
  /** 分组 id。 */
  id: string;
  /** 分组名称输入值。 */
  name: string;
  /** 主题色。 */
  color: string;
}

/** 看板视图的附加字段，只在对应弹窗的命令返回值里出现。 */
export interface BoardExtras {
  /** 分组管理草稿。 */
  groupDraft?: GroupRow[];
  /** 类别管理草稿。 */
  categoryDraft?: CategoryRow[];
  /** 导入弹窗的默认方式。 */
  mdImport?: { text: string; mode: 'replace' | 'append' };
  /** 当前选中的导入方式。 */
  mdMode?: 'replace' | 'append';
  /** 导出弹窗的 Markdown 文本。 */
  exportText?: string;
}

/** 看板 store 里可能带附加字段的视图。 */
export type BoardState = BoardView & BoardExtras;

/** 分组视图附加已序列化的 Markdown 文本。 */
export type LaneState = LaneView & { mdText: string };

/** 带 Markdown 文本的分组列表，用于给 `LaneColumn` 传参。 */
export type BoardLaneState = Omit<BoardView, 'lanes'> & { lanes: LaneState[] } & BoardExtras;
