import { defineShots } from '../capture.ts';

export default defineShots('01', [
  {
    name: 'shell',
    doc: '整屏：任务栏、设置中心窗口与右上角窗口按钮',
    steps: [
      { t: 'crop', sel: 'viewport' },
      { t: 'marks', list: [
        ['.dock-brand', '1'],
        ['#dock-settings', '2'],
        ['#dock-preview', '3'],
        ['#dock-clock', '4'],
        ['#tray-btn', '5'],
        ['#win-settings .win-ctrls', '6'],
      ] },
    ],
  },
  {
    name: 'dock-preview-menu',
    doc: '任务栏「页面预览」菜单展开',
    steps: [
      { t: 'click', sel: '#dock-preview' },
      { t: 'crop', sel: '#dock,#dock-preview-menu', pad: 14 },
    ],
  },
  {
    name: 'tray-menu',
    doc: '右键托盘图标打开的托盘菜单，六项与暂停状态',
    steps: [
      { t: 'rclick', sel: '#tray-btn' },
      { t: 'crop', sel: '#tray-menu,#tray-btn,#dock-clock', pad: 14 },
    ],
  },
  {
    name: 'paused-pill',
    doc: '暂停全部提醒后任务栏出现暂停胶囊，托盘圆点变灰',
    steps: [
      { t: 'rclick', sel: '#tray-btn' },
      { t: 'click', sel: '[data-act="tray-item"][data-item="pause"]' },
      { t: 'crop', sel: 'viewport' },
      { t: 'marks', list: [
        ['#pause-pill', '1'],
        ['#tray-btn .tray-dot', '2'],
        ['.toast', '3'],
      ] },
    ],
  },
  {
    name: 'minimized',
    doc: '点窗口最小化后窗口收起，提示条说明已最小化到托盘',
    steps: [
      { t: 'click', sel: '#win-settings [data-act="minimize"]' },
      { t: 'crop', sel: 'viewport' },
      { t: 'marks', list: [['.toast', '1']] },
    ],
  },
  {
    name: 'quit-confirm',
    doc: '托盘菜单里点退出后先出现的确认弹窗',
    steps: [
      { t: 'rclick', sel: '#tray-btn' },
      { t: 'click', sel: '[data-act="tray-item"][data-item="quit"]' },
      { t: 'crop', sel: '#dlg-confirm' },
    ],
  },
  {
    name: 'quit-card',
    doc: '确认退出后窗口全关、任务栏隐藏，只留退出卡片',
    steps: [
      { t: 'rclick', sel: '#tray-btn' },
      { t: 'click', sel: '[data-act="tray-item"][data-item="quit"]' },
      { t: 'click', sel: '#c-yes' },
      { t: 'crop', sel: 'viewport' },
      { t: 'marks', list: [['#quit-card', '1']] },
    ],
  },
  {
    name: 'restarted',
    doc: '点「重新启动简颉」后回到设置中心并出现提示',
    steps: [
      { t: 'rclick', sel: '#tray-btn' },
      { t: 'click', sel: '[data-act="tray-item"][data-item="quit"]' },
      { t: 'click', sel: '#c-yes' },
      { t: 'click', sel: '[data-act="restart-app"]' },
      { t: 'crop', sel: 'viewport' },
      { t: 'marks', list: [
        ['#win-settings .win-bar', '1'],
        ['.toast', '2'],
      ] },
    ],
  },
  {
    name: 'tray-normal',
    doc: '正常状态下的时钟与托盘圆点',
    steps: [
      { t: 'crop', sel: '#dock-clock,#tray-btn', pad: 8 },
    ],
  },
  {
    name: 'tray-paused',
    doc: '暂停后的时钟与灰色托盘圆点',
    steps: [
      { t: 'rclick', sel: '#tray-btn' },
      { t: 'click', sel: '[data-act="tray-item"][data-item="pause"]' },
      { t: 'crop', sel: '#dock-clock,#tray-btn', pad: 8 },
    ],
  },
  {
    name: 'tray-reminding',
    doc: '有提醒弹出时的橙色托盘圆点',
    viaScript: true,
    steps: [
      { t: 'js', code: "showPrealert(REMINDERS[1]);", why: '原型没有自动到点触发，直接调用原型已有的提醒展示函数，让托盘圆点进入提醒状态' },
      { t: 'crop', sel: '#dock-clock,#tray-btn', pad: 8 },
    ],
  },
]);
