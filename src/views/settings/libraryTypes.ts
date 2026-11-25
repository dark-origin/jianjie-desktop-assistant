/**
 * 内容库视图的附加字段类型。
 *
 * `LibraryView` 只描述契约里的条目与默认视频；页签、搜索词、条数文案与详情区数据
 * 由 04 的 Mock handler 追加。界面按本文件收窄 store 状态，不自己推导文案。
 */
import type { Id, LibraryKind, LibraryView } from '../../api/types';

/** 详情区的展示数据，全部由 Mock 算好。 */
export interface LibraryDetailState {
  /** 选中内容的 id。 */
  id: Id;
  /** 内容类型。 */
  type: LibraryKind;
  /** 类型标记文案。 */
  typeLabel: string;
  /** 标题。 */
  title: string;
  /** 预览图地址。 */
  previewSrc: string;
  /** 预览图替代文本。 */
  previewAlt: string;
  /** 来源说明的标签。 */
  metaLabel: string;
  /** 来源说明正文。 */
  metaText: string;
  /** 是否显示绑定按钮。 */
  showBind: boolean;
  /** 绑定按钮是否可点。 */
  canBind: boolean;
  /** 绑定按钮文案。 */
  bindLabel: string;
  /** 删除按钮的无障碍文案。 */
  deleteLabel: string;
}

/** 内容库视图：契约视图加页签、搜索、条数与详情。 */
export interface LibraryResult extends LibraryView {
  /** 当前页签。 */
  kind: LibraryKind;
  /** 当前页签的搜索词。 */
  query: string;
  /** 当前选中内容 id。 */
  selectedId: Id;
  /** 条数文案。 */
  countText: string;
  /** 说明行文案。 */
  hintText: string;
  /** 导入按钮文案。 */
  importLabel: string;
  /** 搜索框提示语。 */
  searchPlaceholder: string;
  /** 列表的无障碍标签。 */
  listLabel: string;
  /** 详情区的无障碍标签。 */
  detailLabel: string;
  /** 选中内容的详情。 */
  detail: LibraryDetailState | null;
}
