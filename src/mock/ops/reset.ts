/**
 * @file Mock 模块级界面状态的复位。
 *
 * `resetState()` 只把 `state` 字段换回种子数据；搜索词、选中项、编辑中的草稿这些
 * 存在各模块闭包里的纯界面状态不随状态对象走。`window.__jjMock.seed()` 先重置
 * 状态，再调本函数把它们一并清回初始值，避免用例之间互相污染。
 *
 * 会话、调度、提示条等状态已搬进原生侧，这里只调浏览器替身的复位。
 */
import { resetNative } from '../native';
import { resetBoardUi } from '../handlers/board';
import { resetLibraryUi } from '../handlers/library';
import { resetTemplatesUi } from '../handlers/templates';
import { resetSettingsUi } from './settings-state';
import { resetSharedSelection } from './shared-views';

/** 把各模块的模块级界面状态清回初始值。 */
export function resetModuleState(): void {
  resetNative();
  resetSettingsUi();
  resetSharedSelection();
  resetLibraryUi();
  resetBoardUi();
  resetTemplatesUi();
}
