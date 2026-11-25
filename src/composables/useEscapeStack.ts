/**
 * Esc 分层关闭栈。
 *
 * 原型在 `document` 的 keydown 里按固定顺序逐层关闭浮层；这里把顺序换成
 * 优先级登记：数值越大越先获得 Esc。各浮层组件挂载时登记、卸载时注销，
 * 处理函数返回 `true` 表示已消费该次 Esc（同时阻止浏览器默认行为）。
 */

/** 一次 Esc 事件的处理函数，返回是否消费。 */
export type EscapeHandler = () => boolean;

/** 登记项：优先级与处理函数。 */
interface EscapeEntry {
  /** 数值越大越先响应。 */
  priority: number;
  /** 处理函数。 */
  handler: EscapeHandler;
}

/**
 * 各浮层的 Esc 优先级，沿用原型的关闭顺序：
 * 舞台全屏 → 视频弹窗 → 锁屏 → 提醒页 → 托盘菜单 → 预览菜单 → 确认框。
 */
export const ESCAPE_PRIORITIES = {
  /** 播放器舞台全屏。 */
  stageFullscreen: 70,
  /** 视频弹窗。 */
  videoModal: 63,
  /** 健康锁屏。 */
  lockScreen: 56,
  /** 整屏提醒页。 */
  pageScene: 49,
  /** 托盘右键菜单。 */
  trayMenu: 42,
  /** 任务栏页面预览菜单。 */
  previewMenu: 35,
  /** 确认框。 */
  confirm: 28,
} as const;

/** 当前登记的处理器，按登记顺序保存，比较时再排序。 */
const entries: EscapeEntry[] = [];
let listening = false;

/** 安装全局 keydown 监听，只在第一次登记时调用。 */
function ensureListener(): void {
  if (listening) return;
  listening = true;
  document.addEventListener('keydown', onKeydown);
}

/** 全局 Esc 分发：从高到低执行，第一个返回 true 的处理器消费事件。 */
function onKeydown(event: KeyboardEvent): void {
  if (event.key !== 'Escape' || event.isComposing) return;

  const ordered = [...entries].sort((a, b) => b.priority - a.priority);
  for (const entry of ordered) {
    if (entry.handler()) {
      event.preventDefault();
      return;
    }
  }
}

/**
 * 登记一个 Esc 处理器。
 *
 * @param priority 优先级，数值越大越先响应，建议取 `ESCAPE_PRIORITIES`。
 * @param handler 处理函数，返回 `true` 表示已消费本次 Esc。
 * @returns 注销函数，组件卸载时调用。
 */
export function registerEscape(priority: number, handler: EscapeHandler): () => void {
  const entry: EscapeEntry = { priority, handler };
  entries.push(entry);
  ensureListener();

  return () => {
    const index = entries.indexOf(entry);
    if (index >= 0) entries.splice(index, 1);
  };
}
