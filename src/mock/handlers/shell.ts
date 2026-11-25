/**
 * 应用外壳命令：窗口开关、任务栏菜单、托盘、暂停胶囊与退出重启。
 *
 * 视图文字、圆点与高亮全部复用 `scheduler.ts` 的 `buildShellView()`，本文件只改
 * `state.shell` 与退出态要收起的状态；任何状态文字都不在这里拼装。
 */
import { callCommand } from '../../api/commands';
import type { SettingsTab, ShellView, WindowName } from '../../api/types';
import type { Ctx } from '../context';
import { buildShellView, ensureNextFires, notifyFire, notifyShell, pauseFromUser, resumeFromUser } from '../scheduler';
import { createInitialCorner, createInitialPage, createInitialPlayer } from '../seed';

/** 可打开的三个主窗口。 */
const WINDOWS: readonly WindowName[] = ['settings', 'board', 'today'];

/** 设置中心七个页签，用于校验 `settings-tab` 入参。 */
const TABS: readonly SettingsTab[] = ['general', 'reminders', 'lock', 'video', 'image', 'today', 'data'];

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
 * @returns 是七个页签之一时为 `true`
 */
function isTab(value: unknown): value is SettingsTab {
  return typeof value === 'string' && (TABS as readonly string[]).includes(value);
}

/**
 * 打开一个主窗口并收起两个弹出菜单；退出态下忽略。
 *
 * @param ctx 命令上下文
 * @param win 目标窗口
 */
function openWindow(ctx: Ctx, win: WindowName): void {
  if (ctx.state.shell.appQuit) {
    return;
  }
  ctx.state.shell.win = win;
  ctx.state.shell.trayMenuOpen = false;
  ctx.state.shell.previewMenuOpen = false;
}

/**
 * 收起当前主窗口并提示已最小化到托盘，与原型 `closeWindow()` 一致。
 *
 * @param ctx 命令上下文
 */
function closeWindow(ctx: Ctx): void {
  if (ctx.state.shell.appQuit) {
    return;
  }
  ctx.state.shell.win = null;
  ctx.state.shell.trayMenuOpen = false;
  ctx.state.shell.previewMenuOpen = false;
  ctx.toast({ title: '已最小化到托盘', body: '左键点击托盘图标可再次打开设置中心。' });
}

/**
 * 进入退出态：收起三个窗口、角落卡、整屏页与播放器，只留退出卡片。
 *
 * @param ctx 命令上下文
 */
function quitApp(ctx: Ctx): void {
  const config = ctx.state.configApplied;
  ctx.state.shell.appQuit = true;
  ctx.state.shell.win = null;
  ctx.state.shell.trayMenuOpen = false;
  ctx.state.shell.previewMenuOpen = false;
  ctx.state.corner = createInitialCorner(config.position, config.snooze);
  ctx.state.page = createInitialPage();
  ctx.state.player = createInitialPlayer(config.volume);
  notifyFire();
}

/** 外壳命令处理表，键为命令表 `shell` 分组的命令 id。 */
export default {
  'shell.get': (): ShellView => buildShellView(),

  'open-window': (args: Record<string, unknown>, ctx: Ctx): ShellView => {
    const win = args.win;
    if (!isWindow(win)) {
      ctx.fail('打开窗口需要合法的 win 参数');
    }
    openWindow(ctx, win);
    notifyShell();
    return buildShellView();
  },

  'close-window': (_args: Record<string, unknown>, ctx: Ctx): ShellView => {
    closeWindow(ctx);
    notifyShell();
    return buildShellView();
  },

  minimize: (_args: Record<string, unknown>, ctx: Ctx): ShellView => {
    closeWindow(ctx);
    notifyShell();
    return buildShellView();
  },

  'dock-preview': (_args: Record<string, unknown>, ctx: Ctx): ShellView => {
    if (ctx.state.shell.appQuit) {
      return buildShellView();
    }
    const opening = !ctx.state.shell.previewMenuOpen;
    ctx.state.shell.previewMenuOpen = opening;
    if (opening) {
      ctx.state.shell.trayMenuOpen = false;
    }
    notifyShell();
    return buildShellView();
  },

  'tray-click': (args: Record<string, unknown>, ctx: Ctx): ShellView => {
    if (ctx.state.shell.appQuit) {
      return buildShellView();
    }
    if (ctx.state.shell.trayMenuOpen) {
      ctx.state.shell.trayMenuOpen = false;
      notifyShell();
      return buildShellView();
    }
    if (args.menu === true) {
      ctx.state.shell.trayMenuOpen = true;
      ctx.state.shell.previewMenuOpen = false;
      notifyShell();
      return buildShellView();
    }
    openWindow(ctx, 'settings');
    notifyShell();
    return buildShellView();
  },

  'tray-item': (args: Record<string, unknown>, ctx: Ctx): ShellView => {
    const item = args.item;
    if (typeof item !== 'string') {
      ctx.fail('托盘菜单项缺少 item 参数');
    }
    if (!['settings', 'board', 'today', 'lock', 'pause', 'quit'].includes(item)) {
      ctx.fail(`未知托盘菜单项：${item}`);
    }
    ctx.state.shell.trayMenuOpen = false;
    if (item === 'settings' || item === 'board' || item === 'today') {
      openWindow(ctx, item);
    }
    if (item === 'lock') {
      void callCommand('player-start', { preview: false });
    }
    if (item === 'pause') {
      if (ctx.state.scheduler.pauseReason === null) {
        pauseFromUser();
      } else {
        resumeFromUser();
      }
    }
    if (item === 'quit') {
      quitApp(ctx);
      return buildShellView();
    }
    notifyShell();
    return buildShellView();
  },

  'resume-reminders': (_args: Record<string, unknown>, ctx: Ctx): ShellView => {
    if (ctx.state.shell.appQuit) {
      return buildShellView();
    }
    resumeFromUser();
    notifyShell();
    return buildShellView();
  },

  quit: (_args: Record<string, unknown>, ctx: Ctx): ShellView => {
    quitApp(ctx);
    return buildShellView();
  },

  'restart-app': (_args: Record<string, unknown>, ctx: Ctx): ShellView => {
    ctx.state.shell.appQuit = false;
    ctx.state.shell.win = 'settings';
    ctx.state.shell.trayMenuOpen = false;
    ctx.state.shell.previewMenuOpen = false;
    ensureNextFires();
    ctx.toast({ title: '简颉已启动', body: '托盘图标与提醒引擎恢复运行。' });
    notifyShell();
    return buildShellView();
  },

  'clock-tick': (_args: Record<string, unknown>, ctx: Ctx): ShellView => {
    const now = new Date();
    ctx.state.shell.clock = `${String(now.getHours()).padStart(2, '0')}:${String(now.getMinutes()).padStart(2, '0')}`;
    notifyShell();
    return buildShellView();
  },

  'settings-tab': (args: Record<string, unknown>, ctx: Ctx): ShellView => {
    const tab = args.tab;
    if (!isTab(tab)) {
      ctx.fail('设置页签需要合法的 tab 参数');
    }
    ctx.state.shell.settingsTab = tab;
    notifyShell();
    return buildShellView();
  },
};
