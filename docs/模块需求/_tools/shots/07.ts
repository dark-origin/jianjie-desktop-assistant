import { defineShots } from '../capture.ts';

export default defineShots('07', [
  {
    name: 'popup-page',
    doc: '从页面预览打开的弹窗页面：透明底上一层卡片，卡片上是标题、正文、时间和自动收起说明',
    steps: [
      { t: 'click', sel: '#dock-preview' },
      { t: 'click', sel: '#dock-preview-menu [data-act="page-popup"]' },
      { t: 'wait', ms: 320 },
      { t: 'crop', sel: 'viewport' },
      {
        t: 'marks',
        list: [
          ['#ps-kicker', '1'],
          ['#ps-text', '2'],
          ['#ps-card .ps-foot.ps-popup-only [data-act="page-back"]', '3'],
        ],
      },
    ],
  },
  {
    name: 'prelock-page',
    doc: '从页面预览打开的预提醒页面：倒计时、稍后提醒选项和底部两个按钮',
    steps: [
      { t: 'click', sel: '#dock-preview' },
      { t: 'click', sel: '#dock-preview-menu [data-act="page-prelock"]' },
      { t: 'wait', ms: 320 },
      { t: 'crop', sel: 'viewport' },
      {
        t: 'marks',
        list: [
          ['#ps-count-num', '1'],
          ['#ps-chips', '2'],
          ['#ps-card [data-act="pa-cancel"]', '3'],
          ['#ps-card [data-act="pa-lock"]', '4'],
        ],
      },
    ],
  },
  {
    name: 'prelock-urgent',
    doc: '预提醒页面的倒计时只剩 4 秒，数字换成警示色',
    viaScript: true,
    steps: [
      {
        t: 'js',
        code: 'REMINDERS[0].advance = "6";',
        why: '把倒计时缩短到 6 秒，等两秒就能拍到计数变成警示色的样子；原型默认是 300 秒，等不起',
      },
      { t: 'click', sel: '#dock-preview' },
      { t: 'click', sel: '#dock-preview-menu [data-act="page-prelock"]' },
      { t: 'wait', ms: 2200 },
      { t: 'crop', sel: '#ps-card', pad: 16 },
    ],
  },
  {
    name: 'prelock-center',
    doc: '弹窗位置改成屏幕中央以后，预提醒卡片出现在画面正中',
    viaScript: true,
    steps: [
      {
        t: 'js',
        code: 'S.vals.position = "center";',
        why: '把弹窗位置改成屏幕中央，拍下五选一里的居中位置；原型默认在右下角，界面上要点设置页才能改',
      },
      { t: 'click', sel: '#dock-preview' },
      { t: 'click', sel: '#dock-preview-menu [data-act="page-prelock"]' },
      { t: 'wait', ms: 320 },
      { t: 'crop', sel: 'viewport' },
    ],
  },
  {
    name: 'corner-prealert',
    doc: '桌面右下角的锁屏预提醒卡：倒计时、稍后提醒、取消和现在锁屏',
    viaScript: true,
    steps: [
      {
        t: 'js',
        code: 'showPrealert(REMINDERS[0]);',
        why: '角落提醒卡在原型里没有入口，直接调用原型已有的展示功能，拍出锁屏预提醒卡的样子',
      },
      { t: 'wait', ms: 320 },
      { t: 'crop', sel: '#corner', pad: 12 },
      {
        t: 'marks',
        list: [
          ['.pa-top', '1'],
          ['.pa-flag', '2'],
        ],
      },
    ],
  },
  {
    name: 'corner-popup',
    doc: '桌面右下角的弹窗提醒卡：类型说明、标题、正文、自动收起和关闭按钮',
    viaScript: true,
    steps: [
      {
        t: 'js',
        code: 'showPrealert(REMINDERS[1]);',
        why: '角落提醒卡在原型里没有入口，直接调用原型已有的展示功能，拍出弹窗提醒卡的样子',
      },
      { t: 'wait', ms: 320 },
      { t: 'crop', sel: '#corner', pad: 12 },
      {
        t: 'marks',
        list: [
          ['.pa-top', '1'],
          ['.pa-flag', '2'],
        ],
      },
    ],
  },
  {
    name: 'video-modal',
    doc: '视频弹窗：封面、播放控制、播放进度、静音和音量',
    viaScript: true,
    steps: [
      {
        t: 'js',
        code: 'openVideoModal(LIB.items[0]);',
        why: '视频弹窗在原型里没有入口：弹窗提醒卡上的视频缩略条永远不出现，直接调用原型已有的打开视频弹窗功能',
      },
      { t: 'wait', ms: 320 },
      { t: 'crop', sel: 'viewport' },
    ],
  },
  {
    name: 'video-modal-max',
    doc: '视频弹窗点最大化以后铺满几乎整个画面',
    viaScript: true,
    steps: [
      {
        t: 'js',
        code: 'openVideoModal(LIB.items[0]);',
        why: '视频弹窗在原型里没有入口：弹窗提醒卡上的视频缩略条永远不出现，直接调用原型已有的打开视频弹窗功能',
      },
      { t: 'click', sel: '[data-act="vm-max"]' },
      { t: 'wait', ms: 320 },
      { t: 'crop', sel: 'viewport' },
    ],
  },
  {
    name: 'toasts',
    doc: '右下角堆叠的三条提示条：检查更新、喝水提醒带按钮、护眼提醒',
    viaScript: true,
    steps: [
      { t: 'click', sel: '#set-nav [data-tab="general"]' },
      { t: 'click', sel: '[data-act="check-update"]' },
      {
        t: 'js',
        code: 'toast({ title: "喝口水吧", body: "已经专注 45 分钟，起身接杯水。", kind: "warn", icon: "bell", action: { label: "知道了", act: "toast-dismiss" } });',
        why: '提示条预览没有按钮，直接调用原型已有的提示条功能，拍出提醒图标加操作按钮的那一条',
      },
      {
        t: 'js',
        code: 'toast({ title: "看向 6 米外", body: "20 秒后再回到屏幕，眼睛会舒服很多。", kind: "eye", icon: "eye", sticky: true });',
        why: '提示条预览没有按钮，直接调用原型已有的提示条功能，拍出护眼图标的那一条',
      },
      { t: 'crop', sel: '#corner', pad: 10 },
    ],
  },
  {
    name: 'snooze-toast',
    doc: '预提醒页面上点「5 分钟」稍后提醒，卡片关闭并留下一条提示条',
    steps: [
      { t: 'click', sel: '#dock-preview' },
      { t: 'click', sel: '#dock-preview-menu [data-act="page-prelock"]' },
      { t: 'click', sel: '#ps-chips .ps-chip:nth-child(3)' },
      { t: 'crop', sel: '#corner', pad: 10 },
    ],
  },
  {
    name: 'cancel-toast',
    doc: '预提醒页面上点「取消锁屏」，卡片关闭并留下一条取消提示条',
    steps: [
      { t: 'click', sel: '#dock-preview' },
      { t: 'click', sel: '#dock-preview-menu [data-act="page-prelock"]' },
      { t: 'click', sel: '#ps-card [data-act="pa-cancel"]' },
      { t: 'crop', sel: '#corner', pad: 10 },
    ],
  },
]);
