import { defineShots } from '../capture.ts';

export default defineShots('09', [
  {
    name: 'overview',
    doc: '计划任务看板窗口与工具栏各处入口',
    steps: [
      { t: 'click', sel: '#dock-board' },
      {
        t: 'js',
        code: `const wrap = (b) => { if (!b || b.querySelector('.jj-lbl')) return; const s = document.createElement('span'); s.className = 'jj-lbl'; s.textContent = b.textContent.trim(); b.textContent = ''; b.appendChild(s); };
wrap(document.querySelector('[data-act="board-add-lane"]'));
wrap(document.querySelector('[data-act="board-import"]'));
wrap(document.querySelector('[data-act="board-export"]'));`,
        why: '工具栏上这三个按钮只有一行文字，没有内层元素，编号圆号会压住开头的字；这里把按钮文字包一层内层元素，只为给圆号找落脚点，文字内容和排版都不变',
      },
      { t: 'crop', sel: '#win-board' },
      {
        t: 'js',
        code: `const lanes = document.getElementById('lanes'); if (lanes) { lanes.style.paddingTop = '34px'; lanes.style.marginTop = '-34px'; }`,
        why: '分组区左上角紧贴第一个分组的名称，编号圆号会压住名称；这里只在分组区上方留出 34 像素给圆号，所有分组的位置和内容都不变',
      },
      {
        t: 'marks',
        list: [
          ['#board-progress i', '1'],
          ['.board-toolbar .hint', '2'],
          ['span.hint:last-of-type', '3'],
          ['[data-act="group-open"] svg', '4'],
          ['[data-act="board-add-lane"] .jj-lbl', '5'],
          ['[data-act="board-import"] .jj-lbl', '6'],
          ['[data-act="board-export"] .jj-lbl', '7'],
          ['[data-act="board-max"] svg', '8'],
          ['#lanes', '9'],
        ],
      },
    ],
  },
  {
    name: 'lane-head',
    doc: '分组头部的五个部分',
    steps: [
      { t: 'click', sel: '#dock-board' },
      { t: 'crop', sel: '.lane[data-lane="l1"] .lane-head', pad: 40 },
      {
        t: 'marks',
        list: [
          ['.lane[data-lane="l1"] .lane-title', '1'],
          ['[data-act="lane-fold"][data-lane="l1"] svg', '2'],
          ['[data-act="lane-mode"][data-lane="l1"] svg', '3'],
          ['[data-act="lane-del"][data-lane="l1"] svg', '4'],
          ['[data-lane-handle="l1"] svg', '5'],
        ],
      },
    ],
  },
  {
    name: 'task-card',
    doc: '分组顶部的快速输入框与任务卡片',
    steps: [
      { t: 'click', sel: '#dock-board' },
      { t: 'click', sel: '[data-act="board-lines"][data-n="1"]' },
      { t: 'hover', sel: '.task[data-task="t1"]' },
      {
        t: 'crop',
        sel: '.lane[data-lane="l1"] .lane-head,.lane[data-lane="l1"] .lane-composer,.lane[data-lane="l1"] .task',
        pad: 8,
      },
    ],
  },
  {
    name: 'lane-folded',
    doc: '折叠起来的分组只剩头部',
    steps: [
      { t: 'click', sel: '#dock-board' },
      { t: 'crop', sel: '.lane[data-lane="l4"]', pad: 16 },
    ],
  },
  {
    name: 'lane-md',
    doc: '分组切换到 Markdown 写法',
    steps: [
      { t: 'click', sel: '#dock-board' },
      { t: 'click', sel: '[data-act="lane-mode"][data-lane="l1"]' },
      { t: 'crop', sel: '.lane[data-lane="l1"]' },
    ],
  },
  {
    name: 'maximized',
    doc: '看板最大化之后铺满桌面',
    steps: [
      { t: 'click', sel: '#dock-board' },
      { t: 'click', sel: '[data-act="board-max"]' },
      { t: 'crop', sel: 'viewport' },
    ],
  },
  {
    name: 'rows-1',
    doc: '分组排成一行',
    steps: [
      { t: 'click', sel: '#dock-board' },
      { t: 'click', sel: '[data-act="board-lines"][data-n="1"]' },
      { t: 'crop', sel: '#win-board' },
    ],
  },
  {
    name: 'rows-3',
    doc: '分组排成三行',
    steps: [
      { t: 'click', sel: '#dock-board' },
      { t: 'click', sel: '[data-act="board-lines"][data-n="3"]' },
      { t: 'crop', sel: '#win-board' },
    ],
  },
  {
    name: 'task-dialog',
    doc: '编辑任务的弹窗',
    steps: [
      { t: 'click', sel: '#dock-board' },
      { t: 'click', sel: '.task[data-task="t1"] [data-act="todo-edit"]' },
      {
        t: 'js',
        code: "const el = document.getElementById('te-title'); if (el) { el.blur(); el.setSelectionRange(0, 0); }",
        why: '弹窗打开时会自动全选标题文字，截图上会留下选中的灰色底色，这里先取消选中',
      },
      { t: 'crop', sel: '#dlg-task' },
    ],
  },
  {
    name: 'delete-confirm',
    doc: '删除任务的确认弹窗',
    steps: [
      { t: 'click', sel: '#dock-board' },
      { t: 'click', sel: '.task[data-task="t1"] [data-act="todo-delete"]' },
      { t: 'crop', sel: '#dlg-confirm' },
    ],
  },
  {
    name: 'new-lane-dialog',
    doc: '新增分组的弹窗',
    steps: [
      { t: 'click', sel: '#dock-board' },
      { t: 'click', sel: '[data-act="board-add-lane"]' },
      { t: 'crop', sel: '#dlg-lane' },
    ],
  },
  {
    name: 'lane-empty',
    doc: '新建的空分组',
    steps: [
      { t: 'click', sel: '#dock-board' },
      { t: 'click', sel: '[data-act="board-add-lane"]' },
      { t: 'fill', sel: '#lane-name', text: '学习' },
      { t: 'click', sel: '[data-act="lane-create"]' },
      {
        t: 'crop',
        sel: '#lanes .lane:nth-last-child(1) .lane-head,#lanes .lane:nth-last-child(1) .lane-composer,#lanes .lane:nth-last-child(1) .lane-empty',
        pad: 16,
      },
    ],
  },
  {
    name: 'group-dialog',
    doc: '分组管理弹窗',
    steps: [
      { t: 'click', sel: '#dock-board' },
      { t: 'click', sel: '[data-act="group-open"]' },
      { t: 'crop', sel: '#dlg-group' },
    ],
  },
  {
    name: 'import-dialog',
    doc: '导入 Markdown 的弹窗与填好的示例文本',
    steps: [
      { t: 'click', sel: '#dock-board' },
      { t: 'click', sel: '[data-act="board-import"]' },
      { t: 'fill', sel: '#md-import-text', text: '## 今天\n- [ ] 写方案\n  - [x] 列提纲\n    - [ ] 补两个例子' },
      { t: 'crop', sel: '#dlg-md' },
    ],
  },
  {
    name: 'import-result',
    doc: '导入 Markdown 之后的看板',
    steps: [
      { t: 'click', sel: '#dock-board' },
      { t: 'click', sel: '[data-act="board-import"]' },
      { t: 'fill', sel: '#md-import-text', text: '## 今天\n- [ ] 写方案\n  - [x] 列提纲\n    - [ ] 补两个例子' },
      { t: 'click', sel: '[data-act="md-import-run"]' },
      { t: 'crop', sel: '#win-board,#corner' },
    ],
  },
  {
    name: 'export-dialog',
    doc: '导出整块看板的 Markdown',
    steps: [
      { t: 'click', sel: '#dock-board' },
      { t: 'click', sel: '[data-act="board-export"]' },
      { t: 'crop', sel: '#dlg-export' },
    ],
  },
  {
    name: 'lane-width',
    doc: '拖动分组右边缘加宽之后的分组',
    steps: [
      { t: 'click', sel: '#dock-board' },
      {
        t: 'js',
        code: "const h = document.querySelector('[data-lane-resize=\"l1\"]');\nconst r = h.getBoundingClientRect();\nconst opts = (x) => ({ bubbles: true, cancelable: true, clientX: x, clientY: r.top + 24, pointerId: 1, pointerType: 'mouse', isPrimary: true });\nh.dispatchEvent(new PointerEvent('pointerdown', opts(r.right - 8)));\ndocument.dispatchEvent(new PointerEvent('pointermove', opts(r.right + 82)));\ndocument.dispatchEvent(new PointerEvent('pointerup', opts(r.right + 82)));",
        why: '原型的调宽要按住分组右边缘拖动，截图工具只会点击和悬停，没法真的拖；这里按它自己的指针事件处理过程模拟一次：在右边缘按下，向右移动 90 像素，再松开',
      },
      { t: 'crop', sel: '#win-board' },
      { t: 'marks', list: [['#lane-w-label', '1']] },
    ],
  },
  {
    name: 'tab-level',
    doc: '在卡片上按 Tab 把一条任务降一级',
    steps: [
      { t: 'click', sel: '#dock-board' },
      { t: 'click', sel: '[data-act="board-lines"][data-n="1"]' },
      { t: 'focus', sel: '.task[data-task="t5"]' },
      { t: 'key', key: 'Tab' },
      { t: 'crop', sel: '.lane[data-lane="l1"]', pad: 16 },
    ],
  },
]);
