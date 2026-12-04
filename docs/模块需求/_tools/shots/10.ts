import { defineShots } from '../capture.ts';

export default defineShots('10', [
  {
    name: 'overview',
    doc: '今日任务窗口的五个区域',
    steps: [
      { t: 'click', sel: '#dock-tasks' },
      {
        t: 'js',
        code: `const input = document.getElementById('today-input'); if (input) input.style.paddingLeft = '40px';`,
        why: '输入框左边的内边距太小，编号圆号会压住占位文字；这里只在输入框内多留一点左边距给圆号，输入框本身的边框和宽度都不动',
      },
      { t: 'crop', sel: '#win-tasks' },
      {
        t: 'marks',
        list: [
          ['#today-date', '1'],
          ['#today-progress i', '2'],
          ['#today-input', '3'],
          ['#today-list', '4'],
          ['.today-foot > span:first-child', '5'],
        ],
      },
    ],
  },
  {
    name: 'task-row',
    doc: '一条任务卡片的五个部分',
    steps: [
      { t: 'click', sel: '#dock-tasks' },
      { t: 'hover', sel: '#today-list .task[data-task="n1"]' },
      {
        t: 'js',
        code: `const s = document.querySelector('#today-list .task[data-task="n1"] .subprog'); if (s) s.style.height = '36px';`,
        why: '子任务进度这一行只有 14 像素高，编号圆号放不进去就会压到上面的标题；这里只把进度这一行撑高到 36 像素，让圆号落在进度条上方的空白里，标题和进度条的文字都不改',
      },
      { t: 'crop', sel: '#today-list .task[data-task="n1"]', pad: 32 },
      {
        t: 'marks',
        list: [
          ['#today-list .task[data-task="n1"] .check', '1'],
          ['#today-list .task[data-task="n1"] .task-title', '2'],
          ['#today-list .task[data-task="n1"] .subprog', '3'],
          ['#today-list .task[data-task="n1"] [data-act="todo-edit"]', '4'],
          ['#today-list .task[data-task="n1"] [data-act="todo-delete"]', '5'],
        ],
      },
    ],
  },
  {
    name: 'detail-dialog',
    doc: '任务详情弹窗',
    steps: [
      { t: 'click', sel: '#dock-tasks' },
      { t: 'click', sel: '#today-list .task[data-task="n1"] [data-act="todo-edit"]' },
      {
        t: 'js',
        code: 'const el = document.getElementById(\'td-title\'); if (el) { el.blur(); el.setSelectionRange(0, 0); }',
        why: '弹窗打开时会自动全选标题文字，截图上会留下选中的灰色底色，这里先取消选中',
      },
      { t: 'crop', sel: '#dlg-today' },
    ],
  },
  {
    name: 'child-added',
    doc: '在详情弹窗里加一条子任务之后',
    steps: [
      { t: 'click', sel: '#dock-tasks' },
      { t: 'click', sel: '#today-list .task[data-task="n1"] [data-act="todo-edit"]' },
      { t: 'click', sel: '[data-act="today-child"]' },
      { t: 'wait', ms: 150 },
      { t: 'crop', sel: '#win-tasks' },
    ],
  },
  {
    name: 'markdown',
    doc: '今日任务切到 Markdown 写法',
    steps: [
      { t: 'click', sel: '#dock-tasks' },
      { t: 'click', sel: '[data-act="today-md"]' },
      { t: 'wait', ms: 150 },
      { t: 'crop', sel: '#win-tasks' },
    ],
  },
  {
    name: 'cleared',
    doc: '点清空已完成之后剩下的清单',
    steps: [
      { t: 'click', sel: '#dock-tasks' },
      { t: 'click', sel: '[data-act="today-clear"]' },
      { t: 'wait', ms: 150 },
      { t: 'crop', sel: '#win-tasks' },
    ],
  },
  {
    name: 'delete-confirm',
    doc: '删除任务的确认弹窗',
    steps: [
      { t: 'click', sel: '#dock-tasks' },
      { t: 'click', sel: '#today-list .task[data-task="n1"] [data-act="todo-delete"]' },
      { t: 'crop', sel: '#dlg-confirm' },
    ],
  },
  {
    name: 'empty',
    doc: '清单一条任务都没有时的提示',
    viaScript: true,
    steps: [
      { t: 'click', sel: '#dock-tasks' },
      {
        t: 'js',
        code: 'TODAY.items.length = 0; renderToday();',
        why: '原型里没有一键清空全部任务的入口，这里直接清掉内存里的清单，拍空清单的提示',
      },
      { t: 'wait', ms: 150 },
      { t: 'crop', sel: '#win-tasks' },
    ],
  },
  {
    name: 'lock-rail',
    doc: '健康锁屏里的今日任务面板',
    steps: [
      { t: 'click', sel: '#dock-preview' },
      { t: 'click', sel: '#dock-preview-menu [data-act="page-lock"]' },
      { t: 'wait', ms: 500 },
      { t: 'crop', sel: '#p-tasks', pad: 0 },
    ],
  },
]);
