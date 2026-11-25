import { defineShots } from '../capture.ts';

export default defineShots('05', [
  {
    name: 'regions',
    doc: '今日任务模板页整块界面与五个区域',
    steps: [
      { t: 'click', sel: '[data-act="settings-tab"][data-tab="today"]' },
      { t: 'crop', sel: '#win-settings' },
      {
        t: 'marks',
        list: [
          ['#tpl-list', '1'],
          ['#tpl-edit .rem-head', '2'],
          ['#tpl-todo', '3'],
          ['.tpl-composer', '4'],
          ['.panel-foot', '5'],
        ],
      },
    ],
  },
  {
    name: 'template-md',
    doc: '模板切换到 Markdown 视图',
    steps: [
      { t: 'click', sel: '[data-act="settings-tab"][data-tab="today"]' },
      { t: 'click', sel: '[data-act="tpl-md"]' },
      { t: 'crop', sel: '#tpl-edit' },
    ],
  },
  {
    name: 'item-dialog',
    doc: '编辑模板条目的弹窗',
    steps: [
      { t: 'click', sel: '[data-act="settings-tab"][data-tab="today"]' },
      { t: 'click', sel: '#tpl-todo [data-act="todo-edit"]' },
      {
        t: 'js',
        code: "const el = document.getElementById('td-title'); if (el) { el.blur(); el.setSelectionRange(0, 0); }",
        why: '弹窗打开时会自动全选标题文字，截图上会留下选中的灰色底色，这里先取消选中',
      },
      { t: 'crop', sel: '#dlg-today' },
    ],
  },
  {
    name: 'new-template',
    doc: '新增模板后列表与编辑区',
    steps: [
      { t: 'click', sel: '[data-act="settings-tab"][data-tab="today"]' },
      { t: 'click', sel: '[data-act="tpl-add"]' },
      { t: 'crop', sel: '#win-settings' },
    ],
  },
  {
    name: 'capture-result',
    doc: '用今天清单生成模板后的结果',
    steps: [
      { t: 'click', sel: '[data-act="settings-tab"][data-tab="today"]' },
      { t: 'click', sel: '[data-act="tpl-capture"]' },
      { t: 'crop', sel: '#win-settings,#corner' },
    ],
  },
  {
    name: 'delete-confirm',
    doc: '删除模板的确认弹窗',
    steps: [
      { t: 'click', sel: '[data-act="settings-tab"][data-tab="today"]' },
      { t: 'click', sel: '[data-act="tpl-del"]' },
      { t: 'crop', sel: '#dlg-confirm' },
    ],
  },
  {
    name: 'append-dialog',
    doc: '今日任务窗口里的追加模板弹窗',
    steps: [
      { t: 'click', sel: '#dock-tasks' },
      { t: 'click', sel: '[data-act="tpl-append-open"]' },
      { t: 'crop', sel: '#dlg-tpl-append' },
    ],
  },
  {
    name: 'append-result',
    doc: '追加模板之后的今日清单与提示条',
    steps: [
      { t: 'click', sel: '#dock-tasks' },
      { t: 'click', sel: '[data-act="tpl-append-open"]' },
      { t: 'click', sel: '[data-act="tpl-append-ok"]' },
      { t: 'crop', sel: '#win-tasks,#corner' },
    ],
  },
]);
