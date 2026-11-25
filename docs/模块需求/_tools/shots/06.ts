import { defineShots } from '../capture.ts';

export default defineShots('06', [
  {
    name: 'pause-settings',
    doc: '设置中心常规页里的暂停全部提醒：当前状态、暂停 / 恢复、按时段自动暂停、暂停时段',
    steps: [
      { t: 'click', sel: '[data-tab="general"]' },
      { t: 'scroll', sel: '#set-scroll', y: 'bottom' },
      { t: 'crop', sel: '#set-scroll .panel:nth-of-type(4)', pad: 12 },
    ],
  },
  {
    name: 'paused-dock',
    doc: '从托盘菜单暂停后：任务栏胶囊、灰色托盘圆点、暂停提示条',
    steps: [
      { t: 'rclick', sel: '#tray-btn' },
      { t: 'click', sel: '[data-act="tray-item"][data-item="pause"]' },
      { t: 'crop', sel: '#dock,#corner', pad: 12 },
      {
        t: 'marks',
        list: [
          ['#pause-pill', '1'],
          ['#tray-btn', '2'],
          ['.toast', '3'],
        ],
      },
    ],
  },
  {
    name: 'fullscreen-autopause',
    doc: '健康锁屏里点全屏后整屏播放，提醒自动暂停',
    steps: [
      { t: 'click', sel: '#dock-preview' },
      { t: 'click', sel: '[data-act="page-lock"]' },
      { t: 'wait', ms: 400 },
      { t: 'click', sel: '#p-full' },
      { t: 'wait', ms: 400 },
      { t: 'crop', sel: 'viewport' },
      {
        t: 'marks',
        list: [
          ['.pl-stage-bar', '1'],
          ['#p-full', '2'],
        ],
      },
    ],
  },
]);
