/**
 * 内容库视图的附加字段类型。
 *
 * `LibraryView` 只描述契约里的条目与默认视频；当前页签、搜索词与选中项由 04 的
 * store 按页签追加。界面按本文件收窄 store 状态，不自己推导文案。
 */
import type { Id, LibraryKind, LibraryView } from '../../api/types';

/** 内容库视图：契约视图加页签、搜索与选中项。 */
export interface LibraryResult extends LibraryView {
  /** 当前页签。 */
  kind: LibraryKind;
  /** 当前页签的搜索词。 */
  query: string;
  /** 当前选中内容 id。 */
  selectedId: Id;
}
