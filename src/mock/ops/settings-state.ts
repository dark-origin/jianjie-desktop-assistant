/**
 * @file 设置中心的状态工具：三份设置副本、脏标记、视图拼装与取值写入。
 *
 * 这些函数只读写 `state` 与传入的上下文，不广播事件；命令处理器决定何时 publish。
 * 单独成文件是为了让 `handlers/settings.ts` 保持「一张命令表」的形态。
 */
import type { AppConfig, SettingsView, ValueKey } from '../../api/types';
import type { Ctx } from '../context';
import { LIBRARY_DIR, APP_VERSION } from '../seed';
import { state } from '../state';

/** `HH:MM` 时段格式。 */
const TIME_RE = /^([01]\d|2[0-3]):[0-5]\d$/;

/** 最近一次导出的配置文本，供数据页的导出弹窗与复制命令共用。 */
let exportText = '';

/** 读取最近一次导出的配置文本。 */
export function getExportText(): string {
  return exportText;
}

/**
 * 记录最近一次导出的配置文本。
 *
 * @param text 配置 JSON
 */
export function setExportText(text: string): void {
  exportText = text;
}

/** 清空导出文本，供 `window.__jjMock.seed()` 复位界面状态。 */
export function resetSettingsUi(): void {
  exportText = '';
}

/**
 * 深拷贝设置，避免三份副本共享热键与稍后数组。
 *
 * @param config 源设置
 * @returns 独立副本
 */
export function cloneConfig(config: AppConfig): AppConfig {
  return {
    ...config,
    lockHotkey: [...config.lockHotkey],
    pauseHotkey: [...config.pauseHotkey],
    boardHotkey: [...config.boardHotkey],
    taskHotkey: [...config.taskHotkey],
    snooze: [...config.snooze],
  };
}

/**
 * 深拷贝提醒草稿，`times` 必须逐份复制。
 *
 * @returns 与 `state.reminders` 结构一致的独立数组
 */
export function cloneReminders(): typeof state.reminders {
  return state.reminders.map((reminder) => ({ ...reminder, times: [...reminder.times] }));
}

/**
 * 判断当前是否存在未保存改动。
 *
 * @returns 设置草稿与上次保存值不同，或提醒列表与保存快照不同
 */
export function isDirty(): boolean {
  return (
    JSON.stringify(state.configDraft) !== JSON.stringify(state.configSaved)
    || JSON.stringify(state.reminders) !== JSON.stringify(state.remindersSaved)
  );
}

/**
 * 拼装设置中心视图。
 *
 * @param config 要展示的设置，默认取草稿（`settings.get` 传已生效值）
 * @returns 设置视图
 */
export function buildSettingsView(config: AppConfig = state.configDraft): SettingsView {
  return {
    config: cloneConfig(config),
    dirty: isDirty(),
    pauseStatusText: state.schedulerView.pauseStatusText,
    libraryDir: state.configDraft.contentDir || LIBRARY_DIR,
    version: APP_VERSION,
    exportText,
    appliedThemeMode: state.configApplied.themeMode,
  };
}

/**
 * 一次取值命令的公共实现：解析并夹取数值，配色与位置同时写进已生效值。
 *
 * @param key 设置键
 * @param raw 界面传来的原始值
 * @param ctx 命令上下文，用于非法时段提示
 * @returns 是否写入成功
 */
export function writeValue(key: ValueKey, raw: unknown, ctx: Ctx): boolean {
  const config = state.configDraft;
  switch (key) {
    case 'lang':
      if (raw === 'zh-CN' || raw === 'ja-JP' || raw === 'en-US') config.lang = raw;
      break;
    case 'themeMode':
      if (raw === 'light' || raw === 'dark' || raw === 'system') config.themeMode = raw;
      break;
    case 'trayStyle':
      if (raw === 'color' || raw === 'mono') config.trayStyle = raw;
      break;
    case 'position':
      if (raw === 'bottomRight' || raw === 'bottomLeft' || raw === 'topRight' || raw === 'topLeft' || raw === 'center') {
        config.position = raw;
      }
      break;
    case 'exitMethod':
      if (raw === 'button' || raw === 'esc' || raw === 'click' || raw === 'doubleClick' || raw === 'hotkey') {
        config.exitMethod = raw;
      }
      break;
    case 'pauseFrom':
    case 'pauseTo': {
      const text = String(raw ?? '');
      if (!TIME_RE.test(text)) {
        ctx.toast({ kind: 'warn', title: '请填完整的暂停时段', body: '格式为 HH:MM，例如 22:00。' });
        return false;
      }
      config[key] = text;
      break;
    }
    case 'duration': {
      const minutes = Math.round(Number(raw));
      if (!Number.isFinite(minutes)) return false;
      config.duration = Math.min(180, Math.max(1, minutes));
      break;
    }
    case 'volume':
    case 'cueVolume': {
      const volume = Math.round(Number(raw));
      if (!Number.isFinite(volume)) return false;
      config[key] = Math.min(100, Math.max(0, volume));
      break;
    }
    default:
      return false;
  }
  if (key === 'themeMode') state.configApplied.themeMode = config.themeMode;
  if (key === 'position') state.configApplied.position = config.position;
  return true;
}

/**
 * 写入剪贴板。
 *
 * @param text 要复制的内容
 * @returns 成功为 `true`；浏览器拒绝时返回 `false`，由调用方提示手动复制
 */
export async function writeClipboard(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}
