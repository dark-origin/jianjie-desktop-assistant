/**
 * 界面标识与展示名的统一定义。
 *
 * 窗口标签必须与 `src-tauri/tauri.conf.json` 里的 `label` 一致。
 */
export const WINDOW_LABELS = {
  settings: 'settings',
  board: 'board',
  today: 'today',
  pageOverlay: 'page-overlay',
} as const;

/** 各主界面的中文名，供路由标题与占位视图使用。 */
export const MODULE_TITLES = {
  settings: '设置中心',
  board: '计划任务看板',
  today: '今日任务',
  player: '健康锁屏',
} as const;
