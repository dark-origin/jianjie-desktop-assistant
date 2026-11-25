/**
 * 页面内组合键监听，模拟全局热键。
 *
 * Rust 阶段由系统注册全局热键（窗口失焦后仍生效）；Mock 阶段只能监听页面 `keydown`，
 * 因此窗口未聚焦时不响应（交付报告列为系统能力缺口）。
 *
 * 匹配规则取已生效设置 `configApplied` 的四组热键（`Ctrl/Alt/Shift/Meta + 键`）。
 * 优先级：输入框聚焦 → 忽略；整屏提醒页打开 → 忽略；锁屏打开 → 只响应锁屏热键并退出；
 * 其余情况按 看板 / 今日 / 锁屏 / 暂停 依次匹配。
 */
import { callCommand } from '../api/commands';
import type { AppConfig } from '../api/types';
import { state } from './state';

/** 热键项在设置对象里的键名。 */
type HotkeyKey = 'lockHotkey' | 'pauseHotkey' | 'boardHotkey' | 'taskHotkey';

/** 修饰键的规范化名称。 */
type Modifier = 'ctrl' | 'alt' | 'shift' | 'meta';

/** 把热键词条规范化：`Control` → `ctrl`，`Cmd/Win` → `meta`。 */
function normalizeToken(token: string): string {
  const text = token.trim().toLowerCase();
  if (text === 'control') {
    return 'ctrl';
  }
  if (text === 'cmd' || text === 'command' || text === 'win' || text === 'meta') {
    return 'meta';
  }
  return text;
}

/** 判断事件的主键是否与热键词条一致。 */
function keyMatches(expected: string, event: KeyboardEvent): boolean {
  const key = event.key.toLowerCase();
  if (key === expected) {
    return true;
  }
  if (expected === 'space') {
    return event.code === 'Space' || key === ' ';
  }
  if (expected === 'esc' || expected === 'escape') {
    return event.key === 'Escape';
  }
  return event.code.toLowerCase() === expected;
}

/**
 * 判断一次按键是否命中某组热键。
 *
 * 组合键必须至少两段（修饰键 + 主键）；修饰键状态严格相等，多按不会命中。
 */
function comboMatches(combo: string[], event: KeyboardEvent): boolean {
  if (combo.length < 2) {
    return false;
  }
  const modifiers = new Set<Modifier>(combo.slice(0, -1).map(normalizeToken) as Modifier[]);
  if (event.ctrlKey !== modifiers.has('ctrl')) {
    return false;
  }
  if (event.altKey !== modifiers.has('alt')) {
    return false;
  }
  if (event.shiftKey !== modifiers.has('shift')) {
    return false;
  }
  if (event.metaKey !== modifiers.has('meta')) {
    return false;
  }
  return keyMatches(normalizeToken(combo[combo.length - 1]), event);
}

/** 判断焦点是否在可输入控件上，是则不响应热键。 */
function isTypingTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) {
    return false;
  }
  const tag = target.tagName.toLowerCase();
  return tag === 'input' || tag === 'textarea' || tag === 'select' || target.isContentEditable;
}

/** 发一条命令并忽略结果；失败只打日志，不影响后续按键。 */
function run(name: string, args?: Record<string, unknown>): void {
  void callCommand(name, args).catch((error: unknown) => {
    console.error(`热键命令失败：${name}`, error);
  });
}

/**
 * 处理一次按键，命中的热键交给对应命令。
 *
 * @param event 键盘事件
 */
function handleKeydown(event: KeyboardEvent): void {
  if (event.repeat || isTypingTarget(event.target)) {
    return;
  }
  if (state.page.open || state.shell.hotkeyRecording !== null) {
    return;
  }

  const config: AppConfig = state.configApplied;
  if (state.player.open) {
    if (comboMatches(config.lockHotkey, event)) {
      event.preventDefault();
      run('player-exit');
    }
    return;
  }

  const actions: { key: HotkeyKey; command: string; args?: Record<string, unknown> }[] = [
    { key: 'boardHotkey', command: 'open-window', args: { win: 'board' } },
    { key: 'taskHotkey', command: 'open-window', args: { win: 'today' } },
    { key: 'lockHotkey', command: 'player-start', args: { preview: false } },
    { key: 'pauseHotkey', command: 'pause-toggle' },
  ];

  for (const action of actions) {
    if (!comboMatches(config[action.key], event)) {
      continue;
    }
    event.preventDefault();
    run(action.command, action.args);
    return;
  }
}

/**
 * 安装页面内热键监听。
 *
 * @returns 取消监听的函数
 */
export function installHotkeys(): () => void {
  document.addEventListener('keydown', handleKeydown);
  return () => {
    document.removeEventListener('keydown', handleKeydown);
  };
}
