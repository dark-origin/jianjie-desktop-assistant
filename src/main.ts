/**
 * 前端入口：装配样式、Mock、Pinia 与 Element Plus，并挂载根组件。
 *
 * 每个 Tauri 窗口加载同一份产物，用地址里的 `win` 参数决定渲染哪一扇窗；
 * 浏览器里没有这个参数，渲染联调台给界面用例与截图配方使用。
 * Mock 只在浏览器里装配，桌面端命令与事件全部直连 Rust。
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
 * 浏览器先等 Mock 装好再挂载，界面首次发命令时传输已经就位；
 * 桌面端完全跳过 Mock，命令与事件走 Tauri。
 */
async function bootstrap(): Promise<void> {
  if (!isTauri()) {
    // 静态导入会把整套 Mock（emitter、handler、基准状态）打进桌面端产物，这里只在浏览器分支懒加载。
    const { installMock } = await import('./mock');
    installMock();
  }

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
  app.use(createPinia());
  app.use(ElementPlus, { locale: zhCn });
  app.mount('#app');
}

void bootstrap();
