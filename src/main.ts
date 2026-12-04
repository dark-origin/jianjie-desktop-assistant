/**
 * 前端入口：装配样式、Pinia 与 Element Plus，并挂载根组件。
 *
 * 每个 Tauri 窗口加载同一份产物，用地址里的 `win` 参数决定渲染哪一扇窗；
 * 浏览器里没有这个参数，渲染联调台给界面用例与截图配方使用。
 * 命令与事件全部直连 Rust（`src/api/commands.ts`、`src/api/events.ts`）。
 * 这里只做装配，不承载业务逻辑。
 */
import { isTauri } from '@tauri-apps/api/core';
import { createApp } from 'vue';
import { createPinia } from 'pinia';
import ElementPlus from 'element-plus';
import zhCn from 'element-plus/es/locale/lang/zh-cn';
import 'element-plus/dist/index.css';
import 'element-plus/theme-chalk/dark/css-vars.css';

import App from './App.vue';
import type { WindowLabel } from './stores/start';
import './styles/od-layout.css';
import './styles/theme.css';
import './styles/dock.css';
import './styles/controls.css';
import './styles/settings.css';
import './styles/board.css';
import './styles/library.css';
import './styles/corner.css';
import './styles/page.css';
import './styles/player.css';
import './styles/dialogs.css';
import './styles/board-lines.css';
import './styles/reminders.css';
import './styles/today.css';
import './styles/player-v2.css';
import './styles/prealert-v2.css';
import './styles/tray-panel.css';
import './styles/element-overrides.scss';
import './styles/host.css';

/** 合法的窗口标识。 */
const LABELS: readonly WindowLabel[] = [
  'today',
  'settings',
  'board',
  'prelock',
  'popup',
  'lock',
  'toast',
  'tray',
  'video',
];

/**
 * 从地址里读窗口标识；浏览器或参数不合法时返回 `null`。
 *
 * @returns 窗口标识，联调台为 `null`。
 */
function readWindowLabel(): WindowLabel | null {
  if (!isTauri()) return null;
  const value = new URLSearchParams(window.location.search).get('win');
  const hit = LABELS.find((label) => label === value);
  return hit ?? 'settings';
}

/**
 * 装配并挂载应用。
 *
 * 桌面端命令与事件走 Tauri，浏览器联调台只渲染界面骨架，不替代后端。
 */
async function bootstrap(): Promise<void> {
  // 关掉 WebView 自带的右键菜单：应用没有需要右键的界面功能，
  // 弹出的「刷新/检查元素」只会暴露调试入口，属于要关闭的前端工具。
  window.addEventListener('contextmenu', (event) => event.preventDefault(), { capture: true });

  const label = readWindowLabel();
  if (label) {
    document.body.dataset.win = label;
  }
  if (isTauri()) {
    document.body.dataset.host = 'tauri';
  }
  if (label) {
    document.body.dataset.winRoot = label;
  }

  const app = createApp(App, { label });
  app.config.errorHandler = (error, instance, info) => {
    console.error('[vue] 未处理组件异常', {
      window: label ?? 'dev',
      component: instance?.$options.__name ?? instance?.$options.name ?? 'anonymous',
      info,
      error,
    });
  };
  window.addEventListener('error', (event) => {
    console.error('[window] 未处理运行时异常', {
      window: label ?? 'dev',
      message: event.message,
      source: event.filename,
      line: event.lineno,
      column: event.colno,
      error: event.error,
    });
  });
  window.addEventListener('unhandledrejection', (event) => {
    console.error('[window] 未处理 Promise rejection', {
      window: label ?? 'dev',
      reason: event.reason,
    });
  });
  app.use(createPinia());
  app.use(ElementPlus, { locale: zhCn });
  app.mount('#app');
}

void bootstrap();
