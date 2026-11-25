import { defineShots } from '../capture.ts';

export default defineShots('04', [
  {
    name: 'video-tab',
    doc: '视频管理页的整体分区',
    steps: [
      { t: 'click', sel: '[data-act="settings-tab"][data-tab="video"]' },
      { t: 'crop', sel: '#win-settings' },
      {
        t: 'marks',
        list: [
          ['#lib-search', '1'],
          ['[data-act="lib-import"]', '2'],
          ['#lib-detail', '3'],
        ],
      },
    ],
  },
  {
    name: 'image-tab',
    doc: '背景管理页的整体分区',
    steps: [
      { t: 'click', sel: '[data-act="settings-tab"][data-tab="image"]' },
      { t: 'crop', sel: '#win-settings' },
    ],
  },
  {
    name: 'video-detail',
    doc: '视频详情区',
    steps: [
      { t: 'click', sel: '[data-act="settings-tab"][data-tab="video"]' },
      { t: 'crop', sel: '#lib-detail' },
    ],
  },
  {
    name: 'bind-button',
    doc: '未绑定视频的详情按钮',
    steps: [
      { t: 'click', sel: '[data-act="settings-tab"][data-tab="video"]' },
      { t: 'click', sel: '[data-act="lib-select"][data-id="v2"]' },
      { t: 'crop', sel: '#lib-detail' },
    ],
  },
  {
    name: 'import-toast',
    doc: '点导入后出现的提示条',
    steps: [
      { t: 'click', sel: '[data-act="settings-tab"][data-tab="video"]' },
      { t: 'click', sel: '[data-act="lib-import"]' },
      { t: 'crop', sel: '#toast-stack', pad: 14 },
    ],
  },
  {
    name: 'imported',
    doc: '模拟导入后的新卡片',
    steps: [
      { t: 'click', sel: '[data-act="settings-tab"][data-tab="video"]' },
      { t: 'click', sel: '[data-act="lib-import"]' },
      { t: 'click', sel: '[data-act="lib-import-done"]' },
      { t: 'click', sel: '#toast-stack [data-act="toast-dismiss"]' },
      { t: 'click', sel: '#toast-stack [data-act="toast-dismiss"]' },
      { t: 'wait', ms: 150 },
      { t: 'crop', sel: '#win-settings' },
    ],
  },
  {
    name: 'search-empty',
    doc: '搜索没有结果的样子',
    steps: [
      { t: 'click', sel: '[data-act="settings-tab"][data-tab="image"]' },
      { t: 'fill', sel: '#lib-search', text: 'zzz' },
      { t: 'crop', sel: '#lib-search,#lib-groups,#lib-grid .hint,#lib-count' },
    ],
  },
  {
    name: 'delete-confirm',
    doc: '删除内容的确认弹窗',
    steps: [
      { t: 'click', sel: '[data-act="settings-tab"][data-tab="video"]' },
      { t: 'click', sel: '[data-act="lib-delete"]' },
      { t: 'crop', sel: '#dlg-confirm' },
    ],
  },
  {
    name: 'trial',
    doc: '视频试播进入健康锁屏预览',
    steps: [
      { t: 'click', sel: '[data-act="settings-tab"][data-tab="video"]' },
      { t: 'click', sel: '[data-act="lib-preview"]' },
      { t: 'wait', ms: 400 },
      { t: 'crop', sel: 'viewport' },
    ],
  },
]);
