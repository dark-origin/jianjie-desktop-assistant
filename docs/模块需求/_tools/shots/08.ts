import { defineShots } from '../capture.ts';

export default defineShots('08', [
  {
    name: 'overview',
    doc: '从页面预览进入健康锁屏，整屏的分区',
    steps: [
      { t: 'click', sel: '#dock-preview' },
      { t: 'click', sel: '#dock-preview-menu [data-act="page-lock"]' },
      { t: 'wait', ms: 400 },
      { t: 'crop', sel: 'viewport' },
      {
        t: 'js',
        code: `const m = document.querySelector('.pl-stage-meta'); if (m) { const left = parseFloat(getComputedStyle(m).left) || 0; m.style.left = (left + 34) + 'px'; }`,
        why: '视频标题紧贴舞台左上角，编号圆号会压住标题的第一个字；这里只把标题块向右让出 34 像素给圆号，标题文字本身的位置和内容都不变',
      },
      {
        t: 'marks',
        list: [
          ['.p-top', '1'],
          ['.pl-copy', '2'],
          ['#p-stage', '3'],
          ['#p-reel', '4'],
          ['.pl-tasks-count', '5'],
          ['.p-bottom', '6'],
        ],
      },
    ],
  },
  {
    name: 'real-lock',
    doc: '从托盘菜单开始健康锁屏，正式休息没有预览标记',
    steps: [
      { t: 'rclick', sel: '#tray-btn' },
      { t: 'click', sel: '#tray-menu [data-act="tray-item"][data-item="lock"]' },
      { t: 'wait', ms: 400 },
      { t: 'crop', sel: 'viewport' },
    ],
  },
  {
    name: 'paused',
    doc: '视频在播、休息计时停住，两处按钮各显示各的状态',
    steps: [
      { t: 'click', sel: '#dock-preview' },
      { t: 'click', sel: '#dock-preview-menu [data-act="page-lock"]' },
      { t: 'click', sel: '[data-act="p-toggle"]' },
      { t: 'wait', ms: 300 },
      { t: 'click', sel: '[data-act="player-toggle"]' },
      { t: 'crop', sel: 'viewport' },
      {
        t: 'marks',
        list: [
          ['#p-play svg', '1'],
          ['#p-vplay svg', '2'],
        ],
      },
    ],
  },
  {
    name: 'task-rail-collapsed',
    doc: '收起今日任务面板后只剩一行标题',
    steps: [
      { t: 'click', sel: '#dock-preview' },
      { t: 'click', sel: '#dock-preview-menu [data-act="page-lock"]' },
      { t: 'click', sel: '[data-act="p-tasks-toggle"]' },
      { t: 'wait', ms: 300 },
      { t: 'crop', sel: 'viewport' },
    ],
  },
  {
    name: 'task-rail-checked',
    doc: '在锁屏里勾掉一件事，勾选圈变绿、标题加删除线、计数加一',
    steps: [
      { t: 'click', sel: '#dock-preview' },
      { t: 'click', sel: '#dock-preview-menu [data-act="page-lock"]' },
      { t: 'wait', ms: 300 },
      { t: 'click', sel: '#p-tasks-list [data-act="p-task-toggle"]' },
      { t: 'wait', ms: 300 },
      { t: 'crop', sel: '#p-tasks .pl-tasks-head,#p-tasks-list,.pl-task-add' },
    ],
  },
  {
    name: 'video-picker',
    doc: '全部视频面板，含随机轮换和五段视频',
    steps: [
      { t: 'click', sel: '#dock-preview' },
      { t: 'click', sel: '#dock-preview-menu [data-act="page-lock"]' },
      { t: 'click', sel: '[data-act="video-list"]' },
      { t: 'wait', ms: 300 },
      { t: 'crop', sel: 'viewport' },
    ],
  },
  {
    name: 'stage-fullscreen',
    doc: '视频舞台全屏播放，顶部提示按 Esc 退出',
    steps: [
      { t: 'click', sel: '#dock-preview' },
      { t: 'click', sel: '#dock-preview-menu [data-act="page-lock"]' },
      { t: 'wait', ms: 300 },
      { t: 'click', sel: '[data-act="p-full"]' },
      { t: 'wait', ms: 400 },
      { t: 'crop', sel: 'viewport' },
    ],
  },
  {
    name: 'complete-preview',
    doc: '预览模式点休息完成，出现预览结束层',
    steps: [
      { t: 'click', sel: '#dock-preview' },
      { t: 'click', sel: '#dock-preview-menu [data-act="page-lock"]' },
      { t: 'wait', ms: 300 },
      { t: 'click', sel: '[data-act="player-complete"]' },
      { t: 'wait', ms: 300 },
      { t: 'crop', sel: 'viewport' },
    ],
  },
  {
    name: 'complete-real',
    doc: '正式休息点休息完成，显示已休息时长和自动关闭倒计时',
    steps: [
      { t: 'rclick', sel: '#tray-btn' },
      { t: 'click', sel: '#tray-menu [data-act="tray-item"][data-item="lock"]' },
      { t: 'wait', ms: 400 },
      { t: 'click', sel: '[data-act="player-complete"]' },
      { t: 'wait', ms: 300 },
      { t: 'crop', sel: 'viewport' },
    ],
  },
  {
    name: 'image-mode',
    doc: '背景图试播进入的整屏背景图模式',
    steps: [
      { t: 'click', sel: '#dock-settings' },
      { t: 'click', sel: '[data-act="settings-tab"][data-tab="image"]' },
      { t: 'click', sel: '[data-act="lib-preview"]' },
      { t: 'wait', ms: 500 },
      { t: 'crop', sel: 'viewport' },
    ],
  },
  {
    name: 'controls',
    doc: '底部控制条：进度、计时、播放、静音、音量、白噪音、退出、休息完成',
    steps: [
      { t: 'click', sel: '#dock-settings' },
      { t: 'click', sel: '[data-act="settings-tab"][data-tab="image"]' },
      { t: 'click', sel: '[data-act="lib-preview"]' },
      { t: 'wait', ms: 400 },
      { t: 'click', sel: '[data-act="player-sound"]' },
      {
        t: 'js',
        code: `const wrap = (b) => { if (!b || b.querySelector('.jj-lbl')) return; const s = document.createElement('span'); s.className = 'jj-lbl'; s.textContent = b.textContent.trim(); b.textContent = ''; b.appendChild(s); };
wrap(document.getElementById('p-sound'));
wrap(document.getElementById('p-exit'));
wrap(document.querySelector('[data-act="player-complete"]'));`,
        why: '控制条上的文字按钮没有内层元素，编号圆号会压住按钮上的第一个字；这里把按钮文字包一层内层元素，只为给圆号找落脚点，文字内容和排版都不变',
      },
      { t: 'crop', sel: '.p-bottom', pad: 22 },
      {
        t: 'marks',
        list: [
          ['#p-progress', '1'],
          ['#p-play svg', '2'],
          ['#p-mute svg', '3'],
          ['#p-vol', '4'],
          ['#p-sound .jj-lbl', '5'],
          ['#p-exit .jj-lbl', '6'],
          ['[data-act="player-complete"] .jj-lbl', '7'],
        ],
      },
    ],
  },
]);
