/**
 * @file 截图配方里脚本步骤的替换表。
 *
 * 原型配方有 19 处 `js` 步骤：一部分直接调用原型内部函数或改原型内部状态，
 * Vue 版没有这些全局量，必须换成 `window.__jjMock` 的调试接口；另一部分是
 * 纯装饰（给编号圆号让位、取消全选底色），Vue 版不画圆号也不需要，登记为空操作。
 *
 * 键名格式为 `<模块编号>/<截图短名>`；值按该截图里 `js` 步骤出现的顺序排列，
 * 一项对应一步。未登记的一律报错，避免配方新增脚本时被静默跳过。
 */

/** 单条脚本步骤的处置。 */
export interface JsOverride {
  /** 替换后执行的脚本；null 表示跳过该步骤。 */
  readonly code: string | null;
  /** 为什么替换或跳过。 */
  readonly reason: string;
}

/** 按下标的脚本处置表，键为 `NN/短名`。 */
export const JS_OVERRIDES: Record<string, readonly JsOverride[]> = {
  // 01：原型没有自动到点触发，改为让 Mock 直接展示锁屏型提醒 r2 的角落卡。
  '01/tray-reminding': [
    { code: "window.__jjMock.showCornerCard('r2');", reason: '原型直接调用 showPrealert，Vue 版用 Mock 调试接口展示同一张角落卡' },
  ],
  // 05：清掉标题的全选底色，截图用；详情弹窗不再有选中底色可露。
  '05/item-dialog': [
    { code: null, reason: '纯装饰：取消标题全选，只为避免截图出现灰色选中底色' },
  ],
  // 07：倒计时、弹窗位置与角落卡都改由 Mock 状态驱动。
  '07/prelock-urgent': [
    { code: "window.__jjMock.setAdvance('r1', 6);", reason: '原型改 REMINDERS 数组，Vue 版改 Mock 状态里的提前秒数' },
  ],
  '07/prelock-center': [
    { code: "window.__jjMock.setPosition('center');", reason: '原型改 S.vals.position，Vue 版改 Mock 的弹窗位置' },
  ],
  '07/corner-prealert': [
    { code: "window.__jjMock.showCornerCard('r1');", reason: '角落卡没有界面入口，用 Mock 调试接口展示锁屏型提醒 r1' },
  ],
  '07/corner-popup': [
    { code: "window.__jjMock.showCornerCard('r2');", reason: '角落卡没有界面入口，用 Mock 调试接口展示弹窗型提醒 r2' },
  ],
  '07/video-modal': [
    { code: "window.__jjMock.openVideoModal('v1');", reason: '视频弹窗没有界面入口，用 Mock 调试接口打开 v1' },
  ],
  '07/video-modal-max': [
    { code: "window.__jjMock.openVideoModal('v1');", reason: '视频弹窗没有界面入口，用 Mock 调试接口打开 v1' },
  ],
  // 07 的提示条：参数原样交给 Mock 的提示条接口。
  '07/toasts': [
    {
      code: 'window.__jjMock.toast({ title: "喝口水吧", body: "已经专注 45 分钟，起身接杯水。", kind: "warn", icon: "bell", action: { label: "知道了", act: "toast-dismiss" } });',
      reason: '原型直接调用 toast，Vue 版调用同一份参数的 Mock 提示条接口',
    },
    {
      code: 'window.__jjMock.toast({ title: "看向 6 米外", body: "20 秒后再回到屏幕，眼睛会舒服很多。", kind: "eye", icon: "eye", sticky: true });',
      reason: '原型直接调用 toast，Vue 版调用同一份参数的 Mock 提示条接口',
    },
  ],
  // 08：两处都只为编号圆号让位。
  '08/overview': [
    { code: null, reason: '纯装饰：把舞台标题右移 34 像素给编号圆号让位，回归不画圆号' },
  ],
  '08/controls': [
    { code: null, reason: '纯装饰：给按钮文字包内层元素，只为给编号圆号找落脚点' },
  ],
  // 09：第一处包内层元素、第二处给分组区留白，都只为圆号；拖动脚本保留原样。
  '09/overview': [
    { code: null, reason: '纯装饰：给工具栏按钮文字包内层元素，只为给编号圆号找落脚点' },
    { code: null, reason: '纯装饰：给分组区上方留出 34 像素，只为给编号圆号让位' },
  ],
  '09/task-dialog': [
    { code: null, reason: '纯装饰：取消标题全选，只为避免截图出现灰色选中底色' },
  ],
  '09/lane-width': [
    {
      code: `const h = document.querySelector('[data-lane-resize="l1"]');
const r = h.getBoundingClientRect();
const opts = (x) => ({ bubbles: true, cancelable: true, clientX: x, clientY: r.top + 24, pointerId: 1, pointerType: 'mouse', isPrimary: true });
h.dispatchEvent(new PointerEvent('pointerdown', opts(r.right - 8)));
document.dispatchEvent(new PointerEvent('pointermove', opts(r.right + 82)));
document.dispatchEvent(new PointerEvent('pointerup', opts(r.right + 82)));`,
      reason: '原样保留：用指针事件模拟拖动分组右边缘，Vue 版保留同一套 data-lane-resize 手柄',
    },
  ],
  // 10：三处装饰、一处真的清空清单。
  '10/overview': [
    { code: null, reason: '纯装饰：给输入框加左内边距，只为给编号圆号让位' },
  ],
  '10/task-row': [
    { code: null, reason: '纯装饰：撑高子任务进度行，只为给编号圆号让位' },
  ],
  '10/detail-dialog': [
    { code: null, reason: '纯装饰：取消标题全选，只为避免截图出现灰色选中底色' },
  ],
  '10/empty': [
    { code: 'window.__jjMock.clearToday();', reason: '原型直接改 TODAY 数组并重渲染，Vue 版用 Mock 调试接口清空今日清单' },
  ],
};

/** 报错时截取的原脚本长度上限（字符）。 */
const SNIPPET_LEN = 60;

/**
 * 取某张截图第 N 个脚本步骤的替换代码。
 *
 * @param key 配方键，形如 `07/prelock-center`。
 * @param jsIndex 该截图内脚本步骤的下标（从 0 开始，只数 js 步骤）。
 * @param original 原脚本，用于报错提示。
 * @returns 替换后执行的脚本；null 表示跳过该步骤。
 * @throws 该键未登记，或下标超出登记条数时抛错。
 */
export function resolveJsStep(key: string, jsIndex: number, original: string): string | null {
  const list = JS_OVERRIDES[key];
  const snippet = original.length > SNIPPET_LEN ? `${original.slice(0, SNIPPET_LEN)}…` : original;
  if (!list) {
    throw new Error(
      `脚本步骤未登记：${key} 有 js 步骤（原脚本：${snippet}）。请在 tools/ui-check/overrides.ts 登记替换或跳过。`,
    );
  }
  const entry = list[jsIndex];
  if (!entry) {
    throw new Error(
      `脚本步骤条数对不上：${key} 的第 ${jsIndex + 1} 个 js 步骤没有登记（原脚本：${snippet}），登记表只有 ${list.length} 条。`,
    );
  }
  return entry.code;
}
