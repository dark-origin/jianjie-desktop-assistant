/**
 * 内容库状态镜像：视频与图片页签各留一份视图，互不串页。
 *
 * 后端按页签下发 `LibraryResult`（带 `kind`），本 store 按 `kind` 分桶保存；
 * `library://changed` 事件与命令返回值都按其自带的 `kind` 落桶，切换页签时
 * 只会看到自己页签的列表。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { callCommand } from '../api/commands';
import { EVENT_NAMES, onEvent as subscribe, type Unsubscribe } from '../api/events';
import type { LibraryKind, LibraryView } from '../api/types';
import { applyAlsoViews, asView, decodeCommandResult, registerViewSink } from './viewSink';

/** 从未知视图里读出页签类型；读不到时按视频页签处理。 */
function kindOf(view: unknown): LibraryKind {
  if (view && typeof view === 'object' && 'kind' in view) {
    const kind = (view as { kind?: unknown }).kind;
    if (kind === 'image') return 'image';
  }
  return 'video';
}

export const useLibraryStore = defineStore('library', () => {
  /** 每个页签一份视图；`null` 表示该页签尚未加载。 */
  const videoView = ref<LibraryView | null>(null);
  /** 图片页签的视图。 */
  const imageView = ref<LibraryView | null>(null);

  /**
   * 把一份视图按其自带 `kind` 写进对应页签的桶。
   *
   * @param view 新的内容库视图。
   */
  function setView(view: unknown): void {
    const target = kindOf(view) === 'image' ? imageView : videoView;
    target.value = view as LibraryView;
  }

  registerViewSink('library', setView);

  /** 当前页签的视图，供 `LibraryPanel` 按 `kind` 取用。 */
  function viewOf(kind: LibraryKind): LibraryView | null {
    return kind === 'image' ? imageView.value : videoView.value;
  }

  /** 拉取一次两个页签的内容库视图，启动阶段保持与其它 store 相同的无参签名。 */
  async function load(kind?: LibraryKind): Promise<void> {
    const targets: LibraryKind[] = kind ? [kind] : ['video', 'image'];
    for (const target of targets) {
      const view = asView<LibraryView>(await callCommand<unknown>('library.get', { kind: target }));
      if (view) setView(view);
    }
  }

  /**
   * 执行一个内容库命令，并把返回视图按 `kind` 落进对应页签。
   *
   * @param name 命令 id，取值见命令表 `library` 分组。
   * @param args 命令入参。
   * @returns 命令原始返回值，调用方按命令签名收窄。
   */
  async function dispatch<T = unknown>(
    name: string,
    args?: Record<string, unknown>,
    timeoutMs?: number,
  ): Promise<T> {
    // 导入会弹出系统文件对话框，可能停留很久，不设超时；其它命令走默认超时。
    const result = await callCommand<unknown>(name, args, name === 'lib-import' ? 0 : timeoutMs);
    const decoded = decodeCommandResult(result);
    if (decoded) {
      applyAlsoViews(decoded.also);
      setView(decoded.view);
    }
    return result as T;
  }

  /**
   * 订阅内容库变更事件；事件视图自带页签，按页签落桶即可，两个页签都会被刷新。
   *
   * @returns 取消订阅函数。
   */
  async function onEvent(): Promise<Unsubscribe> {
    return subscribe<LibraryView>(EVENT_NAMES.libraryChanged, setView);
  }

  /** 触发一次内容目录重扫；扫描完成后由 `library://changed` 刷新列表。 */
  async function rescan(): Promise<void> {
    await callCommand('lib-rescan');
  }

  return { state: videoView, setView, viewOf, load, dispatch, onEvent, rescan };
});
