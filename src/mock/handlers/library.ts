/**
 * @file 04 内容库的命令处理器。
 *
 * 视频管理页与背景管理页共用一份 `state.library.items`，页面只渲染本文件算好的视图。
 * 两个页签各自保留搜索词与选中项，切换页签时由界面重新发一次空搜索清空；搜索只比标题、
 * 区分大小写，空结果时视图里没有选中项。
 *
 * 默认锁屏视频存在 `state.library.defaultVideoId`，同时镜像到三份设置取值的 `videoId`
 * （已保存、草稿、已生效）：绑定与删除都属于即时生效，不应点亮未保存标记，保存设置时
 * 也不能把刚换的锁屏视频覆盖回去。
 */
import { callCommand } from '../../api/commands';
import { MAX_TITLE_LEN } from '../../api/contract';
import { EVENT_NAMES } from '../../api/events';
import type { Id, LibraryItem, LibraryKind, LibraryView } from '../../api/types';
import { type Ctx, createCtx } from '../context';
import { registerRepublisher } from '../republish';
import { LIBRARY_DIR } from '../seed';
import { state } from '../state';

/** 详情区的展示数据：类型、预览、来源说明与两个按钮的可用性。 */
interface LibraryDetailView {
  /** 选中内容的 id。 */
  id: Id;
  /** 内容类型。 */
  type: LibraryKind;
  /** 类型标记文案：视频 / 背景图。 */
  typeLabel: string;
  /** 标题，同时作为标题输入框的初值。 */
  title: string;
  /** 预览图地址。 */
  previewSrc: string;
  /** 预览图替代文本。 */
  previewAlt: string;
  /** 来源说明的标签：时长与来源 / 用途。 */
  metaLabel: string;
  /** 来源说明正文。 */
  metaText: string;
  /** 是否显示「设为锁屏视频」按钮（只有视频显示）。 */
  showBind: boolean;
  /** 按钮是否可点；已绑定时为 `false`。 */
  canBind: boolean;
  /** 按钮文案：设为锁屏视频 / 已用于锁屏。 */
  bindLabel: string;
  /** 删除按钮的无障碍文案。 */
  deleteLabel: string;
}

/** 内容库视图：在契约视图上追加页签、搜索与详情字段，界面只读不算。 */
interface LibraryResult extends LibraryView {
  /** 当前页签。 */
  kind: LibraryKind;
  /** 当前页签的搜索词。 */
  query: string;
  /** 当前选中内容 id；没有可用内容时为空串。 */
  selectedId: Id;
  /** 条数文案，如「5 条内容」。 */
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
  /** 选中内容的详情；没有选中项时为 `null`。 */
  detail: LibraryDetailView | null;
}

/** 两个页签各自的搜索词。 */
const queries: Record<LibraryKind, string> = { video: '', image: '' };

/** 两个页签各自的选中项；失效时由视图回落到可见第一条。 */
const selections: Record<LibraryKind, Id> = { video: '', image: '' };

/** 最近一次组装视图用的页签，共享数据变化后按它重发视图。 */
let activeKind: LibraryKind = 'video';

/**
 * 清空两个页签的搜索词与选中项。
 *
 * 这两项是纯界面状态、不随种子数据重置，`window.__jjMock.seed()` 时一并对齐。
 */
export function resetLibraryUi(): void {
  queries.video = '';
  queries.image = '';
  selections.video = '';
  selections.image = '';
}

/** 演示导入复用的封面：与原型一致，固定取「茶歇 · 呼吸练习」的图。 */
const IMPORT_COVER = '/assets/stock/tea.jpg';

/** 背景图的用途说明，详情区与原型逐字一致。 */
const IMAGE_USAGE = '作为锁屏与弹窗的背景图，锁屏时会从内容管理里随机轮换。';

/** 把秒数格式化成 `mm:ss`，与原型 `fmt()` 四舍五入方式一致。 */
function fmt(totalSeconds: number): string {
  const safe = Math.max(0, Math.round(totalSeconds));
  return `${String(Math.floor(safe / 60)).padStart(2, '0')}:${String(safe % 60).padStart(2, '0')}`;
}

/** 读取字符串参数。 */
function str(args: Record<string, unknown>, key: string): string {
  const value = args[key];
  return typeof value === 'string' ? value : '';
}

/** 把入参里的页签收窄成合法取值，缺失或非法时用 `fallback`。 */
function kindArg(args: Record<string, unknown>, fallback: LibraryKind = 'video'): LibraryKind {
  const kind = str(args, 'kind');
  return kind === 'video' || kind === 'image' ? kind : fallback;
}

/** 按 id 找内容。 */
function findItem(id: Id): LibraryItem | undefined {
  return state.library.items.find((item) => item.id === id);
}

/** 当前页签下按搜索词过滤后的内容。 */
function visibleItems(kind: LibraryKind): LibraryItem[] {
  const query = queries[kind];
  return state.library.items.filter((item) => {
    if (item.type !== kind) return false;
    return !query || item.title.includes(query);
  });
}

/** 当前默认锁屏视频；未指定或已被删除时为 `null`。 */
function defaultVideo(): LibraryItem | null {
  const id = state.library.defaultVideoId;
  if (!id) return null;
  return state.library.items.find((item) => item.id === id && item.type === 'video') ?? null;
}

/**
 * 同步默认锁屏视频到内容库与三份设置取值。
 *
 * @param id 新的默认视频 id；`null` 表示未指定
 */
function syncDefaultVideo(id: Id | null): void {
  state.library.defaultVideoId = id;
  const videoId = id ?? '';
  state.configSaved.videoId = videoId;
  state.configDraft.videoId = videoId;
  state.configApplied.videoId = videoId;
}

/** 组装选中内容的详情区数据。 */
function buildDetail(item: LibraryItem): LibraryDetailView {
  const isVideo = item.type === 'video';
  const bound = isVideo && state.library.defaultVideoId === item.id;
  return {
    id: item.id,
    type: item.type,
    typeLabel: isVideo ? '视频' : '背景图',
    title: item.title,
    previewSrc: isVideo ? item.cover : item.src,
    previewAlt: item.alt || item.title,
    metaLabel: isVideo ? '时长与来源' : '用途',
    metaText: isVideo ? `${fmt(item.duration)} · 本地文件 · MP4 1080p` : IMAGE_USAGE,
    showBind: isVideo,
    canBind: isVideo && !bound,
    bindLabel: bound ? '已用于锁屏' : '设为锁屏视频',
    deleteLabel: `删除${item.title}`,
  };
}

/**
 * 组装内容库视图。
 *
 * 选中项不在过滤结果里时回落到可见第一条；没有可见内容时选中项为空，
 * 与原型 `renderLibrary()` 的行为一致。
 *
 * @param kind 当前页签
 * @returns 含页签、搜索、条数与详情的视图
 */
function buildView(kind: LibraryKind): LibraryResult {
  activeKind = kind;
  const items = visibleItems(kind);
  const selectedVisible = items.some((item) => item.id === selections[kind]);
  if (!selectedVisible) {
    selections[kind] = items[0]?.id ?? '';
  }
  const selected = items.find((item) => item.id === selections[kind]) ?? null;
  const video = defaultVideo();
  const isVideo = kind === 'video';
  return {
    items,
    defaultVideoId: state.library.defaultVideoId,
    defaultVideoTitle: video?.title ?? '未指定',
    dirPath: LIBRARY_DIR,
    kind,
    query: queries[kind],
    selectedId: selected?.id ?? '',
    countText: `${items.length} 条内容`,
    hintText: isVideo
      ? `锁屏播放：${video?.title ?? '未指定'} · 带「锁屏」标记的视频会优先出现`
      : '图片作为整屏背景图，锁屏时随机轮换',
    importLabel: isVideo ? '导入视频' : '导入图片',
    searchPlaceholder: isVideo ? '搜索视频' : '搜索背景图',
    listLabel: isVideo ? '视频列表' : '背景图列表',
    detailLabel: isVideo ? '视频详情' : '背景图详情',
    detail: selected ? buildDetail(selected) : null,
  };
}

/**
 * 组装视图并广播内容库变更。
 *
 * @param ctx 命令上下文
 * @param kind 当前页签
 * @returns 最新视图
 */
function publish(ctx: Ctx, kind: LibraryKind): LibraryResult {
  const view = buildView(kind);
  ctx.emit(EVENT_NAMES.libraryChanged, view);
  return view;
}

// 共享数据被其它窗口改动后，按当前页签重发一次内容库视图。
registerRepublisher('library', () => {
  publish(createCtx(), activeKind);
});

/**
 * 删除一条内容，并在删除默认锁屏视频时改绑剩余第一条视频。
 *
 * @param id 要删除的内容 id
 * @returns 被删内容所属页签；找不到内容时为 `null`
 */
function removeItem(id: Id): LibraryKind | null {
  const item = findItem(id);
  if (!item) return null;
  const kind = item.type;
  state.library.items = state.library.items.filter((entry) => entry.id !== id);
  if (state.library.defaultVideoId === id) {
    const next = state.library.items.find((entry) => entry.type === 'video') ?? null;
    syncDefaultVideo(next?.id ?? null);
  }
  return kind;
}

/**
 * 演示导入：按页签加一条示例内容，放在列表最前并选中。
 *
 * @param ctx 命令上下文
 * @param kind 目标页签
 * @returns 导入后的视图
 */
function importDemo(ctx: Ctx, kind: LibraryKind): LibraryResult {
  const isVideo = kind === 'video';
  const item: LibraryItem = {
    id: ctx.id(isVideo ? 'v' : 'b'),
    type: kind,
    title: isVideo ? '新导入的视频' : '新导入的背景图',
    cover: IMPORT_COVER,
    src: isVideo ? '' : IMPORT_COVER,
    duration: isVideo ? 240 : 0,
    tip: isVideo ? '刚刚导入的内容，先看一遍再绑定到提醒' : '',
    alt: isVideo ? '视频封面占位图' : '背景图占位图',
  };
  state.library.items = [item, ...state.library.items];
  queries[kind] = '';
  selections[kind] = item.id;
  ctx.toast({
    kind: 'ok',
    title: isVideo ? '已导入 1 个视频' : '已导入 1 张背景图',
    body: isVideo ? `${item.title} · ${fmt(item.duration)}` : item.title,
  });
  return publish(ctx, kind);
}

/** 04 内容库的全部命令。 */
export default {
  'library.get': (args: Record<string, unknown>): LibraryResult => buildView(kindArg(args)),

  'lib-search': (args: Record<string, unknown>): LibraryResult => {
    const kind = kindArg(args);
    queries[kind] = str(args, 'query');
    if (args.reset === true) {
      selections[kind] = '';
    }
    return buildView(kind);
  },

  'lib-select': (args: Record<string, unknown>): LibraryResult => {
    const id = str(args, 'id');
    const item = findItem(id);
    if (!item) {
      return buildView(kindArg(args));
    }
    selections[item.type] = item.id;
    return buildView(item.type);
  },

  'lib-import': (args: Record<string, unknown>, ctx: Ctx): LibraryResult => {
    const kind = kindArg(args);
    const isVideo = kind === 'video';
    ctx.toast({
      kind: 'warn',
      title: '选择要导入的文件',
      body: '支持 MP4、WebM、JPG、PNG；导入后自动生成封面。',
      actionLabel: isVideo ? '模拟导入一条视频' : '模拟导入一张背景图',
      actionAct: 'lib-import-done',
      actionArgs: { kind },
    });
    return buildView(kind);
  },

  'lib-import-done': (args: Record<string, unknown>, ctx: Ctx): LibraryResult =>
    importDemo(ctx, kindArg(args)),

  'lib-preview': async (args: Record<string, unknown>): Promise<LibraryResult> => {
    const id = str(args, 'id');
    const item = findItem(id);
    if (!item) {
      return buildView(kindArg(args));
    }
    await callCommand('session_open_preview', { request: { kind: 'lock', itemId: item.id } });
    return buildView(item.type);
  },

  'lib-bind': (args: Record<string, unknown>, ctx: Ctx): LibraryResult => {
    const item = findItem(str(args, 'id'));
    if (!item || item.type !== 'video') {
      return buildView(kindArg(args));
    }
    syncDefaultVideo(item.id);
    ctx.toast({
      kind: 'ok',
      title: '已设为锁屏视频',
      body: `${item.title} · 锁屏播放器会优先播放它。`,
    });
    return publish(ctx, 'video');
  },

  'lib-delete': (args: Record<string, unknown>, ctx: Ctx): LibraryResult => {
    const id = str(args, 'id');
    const kind = removeItem(id) ?? kindArg(args);
    return publish(ctx, kind);
  },

  'lib-field': (args: Record<string, unknown>, ctx: Ctx): LibraryResult => {
    const id = str(args, 'id');
    const item = findItem(id);
    if (!item) {
      return buildView(kindArg(args));
    }
    if (str(args, 'field') !== 'title') {
      ctx.fail('不支持的内容字段');
    }
    const title = str(args, 'value').trim();
    if (!title) {
      ctx.toast({ kind: 'warn', title: '标题不能为空', body: '保留原标题不变。' });
      return buildView(item.type);
    }
    item.title = title.slice(0, MAX_TITLE_LEN);
    ctx.toast({ kind: 'ok', title: '内容已更新', body: item.title });
    return publish(ctx, item.type);
  },
};
