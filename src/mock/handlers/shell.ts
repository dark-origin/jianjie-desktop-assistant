/**
 * 应用外壳命令：联调台的窗口选择与设置页签。
 *
 * 真实多窗口下窗口开关由原生命令 `window_open` / `window_close` 负责，本文件只维护
 * 联调台（`DevStage`）用到的 `state.shell`：当前显示哪一个主窗口、设置中心页签、
 * 正在录入的热键项。视图一律现取自状态，不在本文件拼装文字。
 */
import { EVENT_NAMES } from '../../api/events';
import type { SettingsTab, ShellView, WindowName } from '../../api/types';
import type { Ctx } from '../context';
import { state } from '../state';

/** 可打开的三个主窗口。 */
const WINDOWS: readonly WindowName[] = ['settings', 'board', 'today'];

/** 设置中心八个页签，用于校验 `settings-tab` 入参。 */
const TABS: readonly SettingsTab[] = ['general', 'reminders', 'lock', 'video', 'image', 'noise', 'today', 'data'];

/**
 * 判断入参是否为合法窗口名。
 *
 * @param value 命令入参
 * @returns 是三个主窗口之一时为 `true`
 */
function isWindow(value: unknown): value is WindowName {
  return typeof value === 'string' && (WINDOWS as readonly string[]).includes(value);
}

/**
 * 判断入参是否为合法设置页签。
 *
 * @param value 命令入参
 * @returns 是八个页签之一时为 `true`
 */
function isTab(value: unknown): value is SettingsTab {
  return typeof value === 'string' && (TABS as readonly string[]).includes(value);
}

/**
 * 现取外壳视图。
 *
 * @returns 当前窗口、当前页签与热键录入项
 */
function buildView(): ShellView {
  return {
    win: state.shell.win,
    settingsTab: state.shell.settingsTab,
    hotkeyRecording: state.shell.hotkeyRecording,
  };
}

/**
 * 广播外壳视图并把它交回调用方。
 *
 * @param ctx 命令上下文
 * @returns 广播后的外壳视图
 */
function publish(ctx: Ctx): ShellView {
  const view = buildView();
  ctx.emit(EVENT_NAMES.shellChanged, view);
  return view;
}

/** 外壳命令处理表，键为命令表 `shell` 分组的命令 id。 */
export default {
  'shell.get': (): ShellView => buildView(),

  'open-window': (args: Record<string, unknown>, ctx: Ctx): ShellView => {
    const win = args.win;
    if (!isWindow(win)) {
      ctx.fail('打开窗口需要合法的 win 参数');
    }
    state.shell.win = win;
    return publish(ctx);
  },

  'close-window': (_args: Record<string, unknown>, ctx: Ctx): ShellView => {
    // 联调台语义：收起舞台上的窗口；真实隐藏由原生 `window_close` 处理。
    state.shell.win = null;
    return publish(ctx);
  },

  minimize: (_args: Record<string, unknown>, ctx: Ctx): ShellView => {
    state.shell.win = null;
    return publish(ctx);
  },

  'settings-tab': (args: Record<string, unknown>, ctx: Ctx): ShellView => {
    const tab = args.tab;
    if (!isTab(tab)) {
      ctx.fail('设置页签需要合法的 tab 参数');
    }
    state.shell.settingsTab = tab;
    return publish(ctx);
  },
};
