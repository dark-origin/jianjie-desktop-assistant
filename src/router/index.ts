/**
 * 路由表。
 *
 * 结构约定：
 * - 四个主界面（设置中心、计划看板、今日任务、健康锁屏）挂在任务栏外壳 `DockBar` 下；
 * - 全屏页面（弹窗页面、预提醒页面、锁屏页面）挂在空白外壳 `BlankLayout` 下，
 *   由 Rust 侧按提醒调度结果唤起对应窗口。
 */
import { createRouter, createWebHashHistory, type RouteRecordRaw } from 'vue-router';

import BlankLayout from '../layouts/BlankLayout.vue';
import DockBar from '../layouts/DockBar.vue';

const routes: RouteRecordRaw[] = [
  {
    path: '/',
    component: DockBar,
    children: [
      { path: '', redirect: '/settings' },
      {
        path: 'settings',
        name: 'settings',
        component: () => import('../views/settings/SettingsView.vue'),
      },
      {
        path: 'board',
        name: 'board',
        component: () => import('../views/board/BoardView.vue'),
      },
      {
        path: 'today',
        name: 'today',
        component: () => import('../views/today/TodayView.vue'),
      },
      {
        path: 'player',
        name: 'player',
        component: () => import('../views/player/PlayerView.vue'),
      },
    ],
  },
  {
    path: '/pages',
    component: BlankLayout,
    children: [
      {
        path: 'popup',
        name: 'page-popup',
        component: () => import('../views/pages/PopupPage.vue'),
      },
      {
        path: 'prelock',
        name: 'page-prelock',
        component: () => import('../views/pages/PrelockPage.vue'),
      },
      {
        path: 'lock',
        name: 'page-lock',
        component: () => import('../views/pages/LockPage.vue'),
      },
    ],
  },
];

export const router = createRouter({
  // 桌面应用没有可分享的地址，用 hash 模式避免打包后刷新 404。
  history: createWebHashHistory(),
  routes,
});
