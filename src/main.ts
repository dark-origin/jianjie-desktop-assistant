/**
 * 前端入口：装配 Pinia、Vue Router、Element Plus 与全局主题变量。
 *
 * 这里只做装配，不承载任何业务逻辑；业务规则全部在 Rust 侧。
 */
import { createApp } from 'vue';
import { createPinia } from 'pinia';
import ElementPlus from 'element-plus';
import zhCn from 'element-plus/es/locale/lang/zh-cn';
import 'element-plus/dist/index.css';
import 'element-plus/theme-chalk/dark/css-vars.css';

import App from './App.vue';
import { router } from './router';
import './styles/theme.css';

const app = createApp(App);

app.use(createPinia());
app.use(router);
app.use(ElementPlus, { locale: zhCn });

app.mount('#app');
