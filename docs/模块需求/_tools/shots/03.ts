import { defineShots } from '../capture.ts';

export default defineShots('03', [
  {
    name: 'regions',
    doc: '提醒管理整体分区：左侧列表、右侧编辑区',
    steps: [
      { t: 'crop', sel: '#win-settings', pad: 8 },
      {
        t: 'marks',
        list: [
          ['#rem-list', '1'],
          ['#rem-edit', '2'],
          ['#rem-edit .set-row', '3'],
          ['#rem-edit .rem-content', '4'],
        ],
      },
    ],
  },
  {
    name: 'regions-bottom',
    doc: '提醒管理页面底部的新增按钮',
    steps: [
      { t: 'scroll', sel: '#set-scroll', y: 'bottom' },
      { t: 'crop', sel: '.panel-foot', pad: 6 },
      { t: 'marks', list: [['.panel-foot', '1']] },
    ],
  },
  {
    name: 'editor-lock-top',
    doc: '锁屏提醒编辑区上半部分：名称、提醒方式、定时时间、提前时间、弹出内容',
    steps: [
      {
        t: 'crop',
        sel: '#rem-list,#rem-edit .rem-head,#rem-edit .set-row,#rem-edit .time-block',
        pad: 10,
      },
      {
        t: 'marks',
        list: [
          ['#rem-edit .rem-head', '1'],
          ['#rem-edit .set-row:has([data-act="rem-seg"][data-field="mode"])', '2'],
          ['#rem-edit .time-block', '3'],
          ['#rem-edit .set-row:has([data-field="advance"])', '4'],
          ['#rem-edit .set-row:has([data-field="contentVideo"])', '5'],
          ['#rem-edit .set-row:has([data-field="contentBg"])', '6'],
        ],
      },
    ],
  },
  {
    name: 'editor-lock-bottom',
    doc: '锁屏提醒编辑区下半部分：提醒内容三段与预览按钮',
    steps: [
      { t: 'scroll', sel: '#set-scroll', y: 'bottom' },
      {
        t: 'crop',
        sel: '#rem-edit .rem-content,#rem-edit .rem-actions',
        pad: 10,
      },
      { t: 'marks', list: [
        ['#rem-edit .rem-content', '1'],
        ['#rem-edit .rem-actions', '2'],
      ] },
    ],
  },
  {
    name: 'editor-popup',
    doc: '弹窗提醒的编辑区：提醒间隔、生效时段、弹出时长',
    steps: [
      { t: 'click', sel: '[data-act="rem-select"][data-id="r2"]' },
      {
        t: 'crop',
        sel: '#rem-edit .rem-head,#rem-edit .set-row:has([data-act="rem-seg"][data-field="mode"]),#rem-edit .set-row:has([data-field="gap"]),#rem-edit .set-row:has([data-field="from"]),#rem-edit .set-row:has([data-field="popupHold"]) .set-label',
        pad: 8,
      },
      {
        t: 'marks',
        list: [
          ['#rem-edit .set-row:has([data-field="gap"])', '1'],
          ['#rem-edit .set-row:has([data-field="from"])', '2'],
          ['#rem-edit .set-row:has([data-field="popupHold"])', '3'],
        ],
      },
    ],
  },
  {
    name: 'fixed-times',
    doc: '定时提醒的时间组：添加时间与删除这组时间',
    steps: [
      {
        t: 'crop',
        sel: '#rem-edit .time-block-head,#rem-edit .time-grid,#rem-edit .time-block > .hint',
        pad: 4,
      },
      {
        t: 'marks',
        list: [
          ['[data-act="rem-time-add"]', '1'],
        ],
      },
    ],
  },
  {
    name: 'content-fields',
    doc: '提醒内容三段：提醒标题、预提醒信息、提醒信息',
    steps: [
      { t: 'scroll', sel: '#set-scroll', y: 'bottom' },
      { t: 'crop', sel: '.rem-content', pad: 12 },
      {
        t: 'marks',
        list: [
          ['.rem-content .md-field:has([data-field="title"])', '1'],
          ['.rem-content .md-field:has([data-field="preBody"])', '2'],
          ['#rem-edit [data-act="rem-var"]', '3'],
          ['.rem-content .md-field:has([data-field="body"])', '4'],
        ],
      },
    ],
  },
  {
    name: 'preview-buttons',
    doc: '锁屏提醒底部的两个预览按钮',
    steps: [
      { t: 'scroll', sel: '#set-scroll', y: 'bottom' },
      { t: 'crop', sel: '.rem-actions', pad: 12 },
      { t: 'marks', list: [
        ['[data-act="rem-preview"]', '1'],
        ['[data-act="rem-lock-preview"]', '2'],
      ] },
    ],
  },
  {
    name: 'new-reminder',
    doc: '新增一条锁屏提醒后的列表、编辑区与提示条',
    steps: [
      { t: 'click', sel: '[data-act="rem-add"][data-kind="lock"]' },
      { t: 'crop', sel: '#win-settings,#corner', pad: 8 },
      { t: 'marks', list: [['.rem-item[aria-current="true"]', '1']] },
    ],
  },
  {
    name: 'delete-confirm',
    doc: '删除提醒前的确认弹窗',
    steps: [
      { t: 'click', sel: '[data-act="rem-del"]' },
      { t: 'crop', sel: '#dlg-confirm', pad: 10 },
    ],
  },
]);
