/**
 * @file 旧配方的任务栏操作替身。
 *
 * 多窗口改造去掉了自绘任务栏与页面内托盘菜单，但 107 张截图配方与 96 条用例里
 * 仍写着「点任务栏的看板入口」「右键托盘图标」这类步骤。本表把每个旧选择器换成
 * 等价的原生调用，`lib.ts` 在点击/等待/断言前先查表，页面里根本不存在这些元素也能跑。
 *
 * 键是旧选择器原文；未登记的选择器照常走 DOM。
 */

/** 一条替身动作。 */
export type ShimAction =
  | { kind: 'command'; name: string; args?: Record<string, unknown> }
  | { kind: 'skip' };

/** 旧选择器 → 替身动作。 */
export const SHIM: Record<string, ShimAction> = {
  '#dock-settings': { kind: 'command', name: 'open-window', args: { win: 'settings' } },
  '#dock-board': { kind: 'command', name: 'open-window', args: { win: 'board' } },
  '#dock-tasks': { kind: 'command', name: 'open-window', args: { win: 'today' } },
  '#dock-preview': { kind: 'skip' },
  '#dock-preview-menu [data-act="page-popup"]': {
    kind: 'command',
    name: 'session_open_preview',
    args: { request: { kind: 'popup', form: 'fullscreen' } },
  },
  '#dock-preview-menu [data-act="page-prelock"]': {
    kind: 'command',
    name: 'session_open_preview',
    args: { request: { kind: 'prelock', form: 'fullscreen' } },
  },
  '#dock-preview-menu [data-act="page-lock"]': {
    kind: 'command',
    name: 'session_open_preview',
    args: { request: { kind: 'lock' } },
  },
  '#tray-btn': { kind: 'skip' },
  '#tray-menu [data-act="tray-item"][data-item="lock"]': {
    kind: 'command',
    name: 'debug_tray_item',
    args: { item: 'lock' },
  },
  '#tray-menu [data-act="tray-item"][data-item="pause"]': {
    kind: 'command',
    name: 'debug_tray_item',
    args: { item: 'pause' },
  },
  '[data-act="page-popup"]': {
    kind: 'command',
    name: 'session_open_preview',
    args: { request: { kind: 'popup', form: 'fullscreen' } },
  },
  '[data-act="page-prelock"]': {
    kind: 'command',
    name: 'session_open_preview',
    args: { request: { kind: 'prelock', form: 'fullscreen' } },
  },
  '[data-act="page-lock"]': {
    kind: 'command',
    name: 'session_open_preview',
    args: { request: { kind: 'lock' } },
  },
  // 02 的「脏标记」配方点的是已删除的「启动后仅在托盘运行」开关：
  // 换成同页签之外的等价开关命令，效果只是把草稿改脏，截图目标不变。
  '[data-key="startTrayOnly"]': {
    kind: 'command',
    name: 'flag',
    args: { key: 'cueStart' },
  },
  '[data-act="tray-item"][data-item="lock"]': {
    kind: 'command',
    name: 'debug_tray_item',
    args: { item: 'lock' },
  },
  '[data-act="tray-item"][data-item="pause"]': {
    kind: 'command',
    name: 'debug_tray_item',
    args: { item: 'pause' },
  },
  '#pause-pill': { kind: 'command', name: 'scheduler_resume' },
  '[data-act="board-max"]': { kind: 'command', name: 'window_toggle_maximize' },
  '#tray-menu [data-item="lock"]': { kind: 'command', name: 'debug_tray_item', args: { item: 'lock' } },
  '#tray-menu [data-item="pause"]': { kind: 'command', name: 'debug_tray_item', args: { item: 'pause' } },
  '#tray-menu [data-item="settings"]': { kind: 'command', name: 'debug_tray_item', args: { item: 'settings' } },
};

/**
 * 查一个选择器的替身动作。
 *
 * @param selector 旧选择器原文。
 * @returns 替身动作；未登记时为 `null`。
 */
export function shimFor(selector: string): ShimAction | null {
  return SHIM[selector.trim()] ?? null;
}

/**
 * 在页面里执行替身命令。
 *
 * 通过页面自己的命令路由调用，因此浏览器走 Mock 替身、Tauri 走 Rust，与界面一致。
 *
 * @param evaluate 页面求值函数（会话的 `page.eval`）。
 * @param action 替身动作。
 */
export async function runShim(
  evaluate: (script: string) => Promise<unknown>,
  action: ShimAction,
): Promise<void> {
  if (action.kind === 'skip') return;
  const script = `(async () => {
    const mod = await import('/src/api/commands.ts');
    await mod.callCommand(${JSON.stringify(action.name)}, ${JSON.stringify(action.args ?? {})});
    return true;
  })()`;
  await evaluate(script);
}
