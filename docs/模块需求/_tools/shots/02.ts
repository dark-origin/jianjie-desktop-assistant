import { defineShots } from '../capture.ts';

export default defineShots('02', [
  {
    name: 'settings-regions',
    doc: '设置中心的五个分区',
    steps: [
      { t: 'click', sel: '[data-tab="general"]' },
      { t: 'crop', sel: '#win-settings', pad: 12 },
      {
        t: 'marks',
        list: [
          ['#win-settings .win-bar', '1'],
          ['#set-nav', '2'],
          ['#set-scroll', '3'],
          ['.set-actions', '4'],
          ['#set-nav [data-act="open-window"]', '5'],
        ],
      },
    ],
  },
  {
    name: 'tab-general-top',
    doc: '常规页上方的启动、外观、全局热键三块',
    steps: [
      { t: 'click', sel: '[data-tab="general"]' },
      { t: 'crop', sel: '#win-settings', pad: 12 },
      {
        t: 'marks',
        list: [
          ['#set-scroll .panel:nth-of-type(1)', '1'],
          ['#set-scroll .panel:nth-of-type(2)', '2'],
          ['#set-scroll .panel:nth-of-type(3)', '3'],
        ],
      },
    ],
  },
  {
    name: 'tab-general-bottom',
    doc: '常规页下方的暂停全部提醒与语言版本',
    steps: [
      { t: 'click', sel: '[data-tab="general"]' },
      { t: 'scroll', sel: '#set-scroll', y: 'bottom' },
      { t: 'crop', sel: '#win-settings', pad: 12 },
      {
        t: 'marks',
        list: [
          ['#set-scroll .panel:nth-of-type(4)', '1'],
          ['#set-scroll .panel:nth-of-type(5)', '2'],
        ],
      },
    ],
  },
  {
    name: 'dirty-bar',
    doc: '有未保存修改时的操作栏',
    steps: [
      { t: 'click', sel: '[data-tab="general"]' },
      { t: 'click', sel: '[data-key="startTrayOnly"]' },
      { t: 'crop', sel: '.set-actions', pad: 3 },
    ],
  },
  {
    name: 'hotkey-recording',
    doc: '点热键区域后等待录入组合键',
    steps: [
      { t: 'click', sel: '[data-tab="general"]' },
      { t: 'click', sel: '[data-act="hotkey"][data-key="lockHotkey"]' },
      { t: 'crop', sel: '#win-settings,#corner', pad: 12 },
      {
        t: 'marks',
        list: [
          ['#set-scroll .set-row:has([data-act="hotkey"][data-key="lockHotkey"])', '1'],
          ['.toast', '2'],
        ],
      },
    ],
  },
  {
    name: 'theme-dark',
    doc: '深色配色下的整屏',
    steps: [
      { t: 'click', sel: '[data-tab="general"]' },
      { t: 'click', sel: '[data-value="dark"]' },
      { t: 'wait', ms: 400 },
      { t: 'crop', sel: 'viewport' },
    ],
  },
  {
    name: 'tab-lock-top',
    doc: '锁屏页上方的进入锁屏与时长声音',
    steps: [
      { t: 'click', sel: '[data-tab="lock"]' },
      { t: 'crop', sel: '#win-settings', pad: 12 },
      {
        t: 'marks',
        list: [
          ['#set-scroll .panel:nth-of-type(1)', '1'],
          ['#set-scroll .panel:nth-of-type(2)', '2'],
        ],
      },
    ],
  },
  {
    name: 'tab-lock-bottom',
    doc: '锁屏页下方的提示音与稍后提醒',
    steps: [
      { t: 'click', sel: '[data-tab="lock"]' },
      { t: 'scroll', sel: '#set-scroll', y: 'bottom' },
      { t: 'crop', sel: '#win-settings', pad: 12 },
      {
        t: 'marks',
        list: [
          ['#set-scroll .panel:nth-of-type(3)', '1'],
          ['#set-scroll .panel:nth-of-type(4)', '2'],
        ],
      },
    ],
  },
  {
    name: 'tab-data',
    doc: '数据页的目录与三个配置操作',
    steps: [
      { t: 'click', sel: '[data-tab="data"]' },
      { t: 'crop', sel: '#win-settings', pad: 12 },
      {
        t: 'marks',
        list: [
          ['#set-scroll .set-row:has([data-act="lib-path"])', '1'],
          ['#set-scroll .set-row:has([data-act="cfg-export"])', '2'],
          ['#set-scroll .set-row:has([data-act="cfg-import"])', '3'],
          ['#set-scroll .set-row:has([data-act="cfg-reset"])', '4'],
        ],
      },
    ],
  },
  {
    name: 'export-config',
    doc: '导出配置的弹窗',
    steps: [
      { t: 'click', sel: '[data-tab="data"]' },
      { t: 'click', sel: '[data-act="cfg-export"]' },
      { t: 'crop', sel: '#dlg-export', pad: 12 },
    ],
  },
  {
    name: 'import-confirm',
    doc: '导入配置前的确认弹窗',
    steps: [
      { t: 'click', sel: '[data-tab="data"]' },
      { t: 'click', sel: '[data-act="cfg-import"]' },
      { t: 'crop', sel: '#dlg-confirm', pad: 12 },
    ],
  },
  {
    name: 'reset-confirm',
    doc: '重置全部配置前的确认弹窗',
    steps: [
      { t: 'click', sel: '[data-tab="data"]' },
      { t: 'click', sel: '[data-act="cfg-reset"]' },
      { t: 'crop', sel: '#dlg-confirm', pad: 12 },
    ],
  },
]);
