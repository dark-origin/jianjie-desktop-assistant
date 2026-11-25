/**
 * 前端入口：装配样式、Mock、Pinia 与 Element Plus，并挂载根组件。
 *
 * 这里只做装配，不承载业务逻辑。样式引入顺序即层叠顺序，后面的覆盖前面的；
 * `installMock()` 无条件调用，是否真正接管通道由 `VITE_USE_MOCK` 决定。
 */
import { createApp } from 'vue';
import { createPinia } from 'pinia';
import ElementPlus from 'element-plus';
import zhCn from 'element-plus/es/locale/lang/zh-cn';
import 'element-plus/dist/index.css';
import 'element-plus/theme-chalk/dark/css-vars.css';

import App from './App.vue';
import { installMock } from './mock';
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
import './styles/tray-menu.css';
import './styles/quit-card.css';
import './styles/board-lines.css';
import './styles/reminders.css';
import './styles/today.css';
import './styles/player-v2.css';
import './styles/prealert-v2.css';
import './styles/windows.css';
import './styles/element-overrides.scss';

installMock();

const app = createApp(App);
app.use(createPinia());
app.use(ElementPlus, { locale: zhCn });
app.mount('#app');
