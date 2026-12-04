import { defineShots } from '../capture.ts';

export default defineShots('00', [
  {
    name: 'shell',
    doc: '加载后的整体界面，设置中心、任务栏和底部时钟同时出现',
    steps: [
      { t: 'crop', sel: 'viewport' },
      {
        t: 'marks',
        list: [
          ['#dock', '1'],
          ['#set-nav', '2'],
          ['#rem-list', '3'],
          ['.set-actions', '4'],
        ],
      },
    ],
  },
  {
    name: 'window-board',
    doc: '点任务栏的计划看板，看板窗口整窗出现',
    steps: [
      { t: 'click', sel: '#dock-board' },
      { t: 'crop', sel: '#win-board' },
    ],
  },
  {
    name: 'window-tasks',
    doc: '点任务栏的今日任务，今日任务窗口整窗出现',
    steps: [
      { t: 'click', sel: '#dock-tasks' },
      { t: 'crop', sel: '#win-tasks' },
    ],
  },
  {
    name: 'prelock-page',
    doc: '从页面预览打开预提醒页面，整屏显示倒计时和稍后提醒',
    steps: [
      { t: 'click', sel: '#dock-preview' },
      { t: 'click', sel: '#dock-preview-menu [data-act="page-prelock"]' },
      { t: 'crop', sel: 'viewport' },
    ],
  },
  {
    name: 'lock-screen',
    doc: '从页面预览打开锁屏页面，整屏显示健康锁屏',
    steps: [
      { t: 'click', sel: '#dock-preview' },
      { t: 'click', sel: '#dock-preview-menu [data-act="page-lock"]' },
      { t: 'crop', sel: 'viewport' },
    ],
  },
]);
