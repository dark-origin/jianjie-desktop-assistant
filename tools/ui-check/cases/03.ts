/**
 * @file 03 提醒管理界面用例：默认值、夹取、单位换算、时间组、类型固定、删除确认与预览。
 *
 * 断言只读页面可见状态与 Mock 视图：文案、上下限与可用性必须由命令算好，
 * 用例不替界面做判断。
 */
import type { CaseContext } from '../lib.ts';

/** 从 Mock 状态里读一个表达式。 */
async function readState<T>(ctx: CaseContext, expr: string): Promise<T> {
  const value = await ctx.page.eval<T | null>(`(() => {
    const mock = window.__jjMock;
    return mock ? (${expr}) : null;
  })()`);
  if (value === null) throw new Error('Mock 调试接口不可用：window.__jjMock 缺失');
  return value;
}

/** 读一条提醒的某个字段。 */
async function reminderField<T>(ctx: CaseContext, id: string, path: string): Promise<T> {
  return readState<T>(ctx, `mock.state.reminders.find((r) => r.id === '${id}').${path}`);
}

/** 轮询一个页面表达式直到为真。 */
async function waitFor(
  ctx: CaseContext,
  expr: string,
  message: string,
  timeoutMs = 3000,
): Promise<void> {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    const value = await ctx.page.eval<boolean>(`(() => {
      const mock = window.__jjMock;
      return Boolean(${expr});
    })()`);
    if (value) return;
    await ctx.wait(100);
  }
  throw new Error(`等待超时：${message}`);
}

/** 是否打开了确认框。 */
function confirmOpenExpr(): string {
  return "document.querySelector('#dlg-confirm')?.open === true";
}

/** 打开提醒管理页签并等待清单渲染。 */
async function openRemindersTab(ctx: CaseContext): Promise<void> {
  await ctx.click('#set-nav [data-tab="reminders"]');
  await ctx.waitFor('#rem-list .rem-item');
  await ctx.wait(150);
}

/** 在 Element Plus 下拉里点一个可见选项。 */
async function chooseOption(ctx: CaseContext, label: string): Promise<void> {
  await ctx.page.eval(`(() => {
    const items = [...document.querySelectorAll('.el-select-dropdown__item')];
    const target = items.find((el) => {
      const text = (el.textContent || '').trim();
      return text === ${JSON.stringify(label)} && el.getBoundingClientRect().width > 0;
    });
    if (target instanceof HTMLElement) target.click();
  })()`);
  await ctx.wait(200);
}

/** 选一条提醒。 */
async function pickReminder(ctx: CaseContext, id: string): Promise<void> {
  await ctx.click(`[data-act="rem-select"][data-id="${id}"]`);
  await waitFor(
    ctx,
    `document.querySelector('.rem-item[aria-current="true"]')?.dataset.id === '${id}'`,
    `选中 ${id}`,
  );
}

/** 读当前提示条列表里最后一条的标题。 */
async function lastToastTitle(ctx: CaseContext): Promise<string | null> {
  return readState<string | null>(
    ctx,
    'mock.state.toasts.length ? mock.state.toasts[mock.state.toasts.length - 1].title : null',
  );
}

export default [
  {
    name: '启用开关切换清单圆点与状态',
    async run(ctx: CaseContext): Promise<void> {
      await openRemindersTab(ctx);
      await pickReminder(ctx, 'r2');
      await ctx.click('#rem-edit [data-act="rem-on"]');
      await waitFor(ctx, "mock.state.reminders.find((r) => r.id === 'r2').enabled === false", '关闭提醒');
      ctx.assert(
        (await ctx.attr('[data-act="rem-select"][data-id="r2"] .rem-state', 'data-on')) === 'false',
        '清单圆点应变灰',
      );
      await ctx.click('#rem-edit [data-act="rem-on"]');
      await waitFor(ctx, "mock.state.reminders.find((r) => r.id === 'r2').enabled === true", '重新启用');
      ctx.assert(
        (await ctx.attr('[data-act="rem-select"][data-id="r2"] .rem-state', 'data-on')) === 'true',
        '清单圆点应恢复为开',
      );
    },
  },
  {
    name: '改名后清单同步并点亮未保存标记',
    async run(ctx: CaseContext): Promise<void> {
      await openRemindersTab(ctx);
      await pickReminder(ctx, 'r2');
      await ctx.fill('#rem-edit input[data-field="name"]', '喝水与伸展');
      await ctx.wait(250);
      ctx.assert(
        (await ctx.text('[data-act="rem-select"][data-id="r2"] strong')) === '喝水与伸展',
        '清单名称应同步',
      );
      ctx.assert(await ctx.exists('#dirty'), '改名应计入未保存改动');
    },
  },
  {
    name: '打开提醒管理显示五条提醒与第一条锁屏编辑区',
    async run(ctx: CaseContext): Promise<void> {
      await openRemindersTab(ctx);
      ctx.assert((await ctx.count('.rem-item')) === 5, '默认应有五条提醒');
      ctx.assert(
        (await ctx.attr('.rem-item[aria-current="true"]', 'data-id')) === 'r1',
        '默认应选中第一条',
      );
      ctx.assert((await ctx.text('#rem-edit .type-badge')) === '锁屏提醒', '第一条应为锁屏提醒');
      ctx.assert(await ctx.exists('#rem-edit [data-field="advance"]'), '锁屏提醒应有提前时间');
      ctx.assert(!(await ctx.exists('#rem-edit [data-field="popupHold"]')), '锁屏提醒不该有弹出时长');
    },
  },
  {
    name: '切到弹窗提醒显示间隔与弹出时长',
    async run(ctx: CaseContext): Promise<void> {
      await openRemindersTab(ctx);
      await pickReminder(ctx, 'r2');
      ctx.assert(await ctx.exists('#rem-edit [data-field="popupHold"]'), '弹窗提醒应有弹出时长');
      ctx.assert(!(await ctx.exists('#rem-edit [data-field="advance"]')), '弹窗提醒不该有提前时间');
      ctx.assert(await ctx.exists('#rem-edit [data-field="gap"]'), '弹窗提醒应有提醒间隔');
    },
  },
  {
    name: '提醒间隔在失焦后夹在 5 到 180 分钟',
    async run(ctx: CaseContext): Promise<void> {
      await openRemindersTab(ctx);
      await pickReminder(ctx, 'r2');
      await ctx.fill('#rem-edit [data-field="gap"] input', '200');
      await ctx.click('#rem-edit .type-badge');
      await ctx.wait(200);
      ctx.assert((await reminderField<number>(ctx, 'r2', 'gap')) === 180, '200 应被夹到 180');
      await ctx.fill('#rem-edit [data-field="gap"] input', '1');
      await ctx.click('#rem-edit .type-badge');
      await ctx.wait(200);
      ctx.assert((await reminderField<number>(ctx, 'r2', 'gap')) === 5, '1 应被夹到 5');
      ctx.assert(await ctx.exists('#dirty'), '改动后应出现未保存标记');
    },
  },
  {
    name: '取消把提醒清单退回上次保存的样子',
    async run(ctx: CaseContext): Promise<void> {
      await openRemindersTab(ctx);
      await pickReminder(ctx, 'r2');
      await ctx.fill('#rem-edit [data-field="gap"] input', '90');
      await ctx.click('#rem-edit .type-badge');
      await ctx.wait(200);
      ctx.assert((await reminderField<number>(ctx, 'r2', 'gap')) === 90, '应写入 90 分钟');
      ctx.assert(await ctx.exists('#dirty'), '改动后应有未保存标记');
      await ctx.click('[data-act="settings-cancel"]');
      await ctx.wait(300);
      ctx.assert((await reminderField<number>(ctx, 'r2', 'gap')) === 45, '取消后应回到 45 分钟');
      ctx.assert(!(await ctx.exists('#dirty')), '取消后不该再有未保存标记');
    },
  },
  {
    name: '单位换成小时时整小时换算、除不尽回落分钟',
    async run(ctx: CaseContext): Promise<void> {
      await openRemindersTab(ctx);
      await pickReminder(ctx, 'r3');
      await ctx.click('#rem-edit [data-field="gapUnit"] .el-select__wrapper');
      await chooseOption(ctx, '小时');
      ctx.assert((await reminderField<string>(ctx, 'r3', 'gapUnit')) === 'hour', '60 分钟应保留小时');
      ctx.assert(
        (await ctx.text('[data-act="rem-select"][data-id="r3"] .rem-meta')).includes('每 1 小时'),
        '清单说明应写成每 1 小时',
      );
      await pickReminder(ctx, 'r2');
      await ctx.click('#rem-edit [data-field="gapUnit"] .el-select__wrapper');
      await chooseOption(ctx, '小时');
      ctx.assert((await reminderField<string>(ctx, 'r2', 'gapUnit')) === 'min', '45 分钟应回落分钟');
    },
  },
  {
    name: '提醒标题最多 48 字并实时显示计数',
    async run(ctx: CaseContext): Promise<void> {
      await openRemindersTab(ctx);
      await ctx.fill('#rem-edit input[data-field="title"]', '休息'.repeat(30));
      await ctx.wait(250);
      ctx.assert((await reminderField<string>(ctx, 'r1', 'title')).length === 48, '标题应截断到 48 字');
      ctx.assert((await ctx.text('#rem-title-count')) === '48/48', '计数应显示 48/48');
    },
  },
  {
    name: '定时提醒可增删时间组并在删空后给出提示',
    async run(ctx: CaseContext): Promise<void> {
      await openRemindersTab(ctx);
      await ctx.click('[data-act="rem-time-add"]');
      await waitFor(ctx, "document.querySelectorAll('#rem-edit .time-grid .time-row').length === 2", '添加时间组');
      ctx.assert((await reminderField<string[]>(ctx, 'r1', 'times')).length === 2, '应有 2 组时间');
      await ctx.click('[data-act="rem-time-del"][data-index="1"]');
      await waitFor(ctx, "document.querySelectorAll('#rem-edit .time-grid .time-row').length === 1", '删除时间组');
      await ctx.click('[data-act="rem-time-del"][data-index="0"]');
      await waitFor(ctx, "document.querySelectorAll('#rem-edit .time-grid .time-row').length === 0", '删空时间组');
      ctx.assert(
        (await ctx.text('#rem-edit .time-grid')).includes('还没有时间点，先添加一组。'),
        '删空后应显示提示文字',
      );
    },
  },
  {
    name: '提醒类型新增时定死、编辑区不提供切换',
    async run(ctx: CaseContext): Promise<void> {
      await openRemindersTab(ctx);
      await pickReminder(ctx, 'r2');
      ctx.assert(
        (await ctx.count('#rem-edit [data-act="rem-seg"][data-field="mode"]')) === 2,
        '只有提醒方式两个分段',
      );
      ctx.assert(
        (await ctx.count('#rem-edit [data-field="kind"]')) === 0,
        '编辑区不该出现类型切换',
      );
      ctx.assert((await reminderField<string>(ctx, 'r2', 'kind')) === 'popup', '类型应保持弹窗');
    },
  },
  {
    name: '切换提醒方式清空或补回生效时段',
    async run(ctx: CaseContext): Promise<void> {
      await openRemindersTab(ctx);
      await pickReminder(ctx, 'r2');
      await ctx.click('[data-act="rem-seg"][data-value="fixed"]');
      await ctx.wait(200);
      ctx.assert((await reminderField<string>(ctx, 'r2', 'from')) === '', '定时提醒应清掉生效时段');
      await ctx.click('[data-act="rem-seg"][data-value="interval"]');
      await ctx.wait(200);
      ctx.assert((await reminderField<string>(ctx, 'r2', 'from')) === '09:00', '切回间隔应补回 09:00');
      ctx.assert((await reminderField<string>(ctx, 'r2', 'to')) === '18:00', '切回间隔应补回 18:00');
    },
  },
  {
    name: '新增锁屏提醒使用 60 分钟与提前 60 秒并给提示',
    async run(ctx: CaseContext): Promise<void> {
      await openRemindersTab(ctx);
      await ctx.click('[data-act="rem-add"][data-kind="lock"]');
      await waitFor(ctx, 'mock.state.reminders.length === 6', '新增一条锁屏提醒');
      const created = await readState<{ id: string; kind: string; gap: number; advance: number }>(
        ctx,
        '(() => { const list = mock.state.reminders; const last = list[list.length - 1]; return { id: last.id, kind: last.kind, gap: last.gap, advance: last.advance }; })()',
      );
      ctx.assert(created.kind === 'lock', '新增的应是锁屏提醒');
      ctx.assert(created.gap === 60, '默认间隔应为 60 分钟');
      ctx.assert(created.advance === 60, '默认提前时间应为 60 秒');
      ctx.assert((await lastToastTitle(ctx)) === '已新增锁屏提醒', '应有新增提示条');
      await waitFor(
        ctx,
        `document.querySelector('.rem-item[aria-current="true"]')?.dataset.id === '${created.id}'`,
        '新提醒选中态',
      );
      ctx.assert((await ctx.count('.rem-item[aria-current="true"]')) === 1, '只能有一条处于选中态');
    },
  },
  {
    name: '新增弹窗提醒使用 45 分钟与 30 秒弹出时长',
    async run(ctx: CaseContext): Promise<void> {
      await openRemindersTab(ctx);
      await ctx.click('[data-act="rem-add"][data-kind="popup"]');
      await waitFor(ctx, 'mock.state.reminders.length === 6', '新增一条弹窗提醒');
      const created = await readState<{ kind: string; gap: number; popupHold: number }>(
        ctx,
        '(() => { const list = mock.state.reminders; const last = list[list.length - 1]; return { kind: last.kind, gap: last.gap, popupHold: last.popupHold }; })()',
      );
      ctx.assert(created.kind === 'popup', '新增的应是弹窗提醒');
      ctx.assert(created.gap === 45, '默认间隔应为 45 分钟');
      ctx.assert(created.popupHold === 30, '默认弹出时长应为 30 秒');
      ctx.assert((await lastToastTitle(ctx)) === '已新增弹窗提醒', '应有新增提示条');
    },
  },
  {
    name: '删除先弹确认，取消后清单不变',
    async run(ctx: CaseContext): Promise<void> {
      await openRemindersTab(ctx);
      await ctx.click('[data-act="rem-del"]');
      await waitFor(ctx, confirmOpenExpr(), '删除确认框');
      await ctx.click('[data-act="confirm-no"]');
      await ctx.wait(250);
      ctx.assert((await readState<number>(ctx, 'mock.state.reminders.length')) === 5, '取消后不应删除');
      ctx.assert(
        (await ctx.page.eval<boolean>(`${confirmOpenExpr()}`)) === false,
        '取消后确认框应关闭',
      );
    },
  },
  {
    name: '确认删除后选中清单第一条',
    async run(ctx: CaseContext): Promise<void> {
      await openRemindersTab(ctx);
      await ctx.click('[data-act="rem-del"]');
      await waitFor(ctx, confirmOpenExpr(), '删除确认框');
      await ctx.click('[data-act="confirm-yes"]');
      await waitFor(ctx, 'mock.state.reminders.length === 4', '删除一条提醒');
      await waitFor(
        ctx,
        `document.querySelector('.rem-item[aria-current="true"]')?.dataset.id === 'r2'`,
        '选中新的第一条',
      );
      ctx.assert(
        (await ctx.attr('.rem-item[aria-current="true"]', 'data-id')) === 'r2',
        '删除后应选中新的第一条',
      );
    },
  },
  {
    name: '只剩一条时点删除给出提示且不删除',
    async run(ctx: CaseContext): Promise<void> {
      await openRemindersTab(ctx);
      for (let left = 5; left > 1; left -= 1) {
        await ctx.click('[data-act="rem-del"]');
        await waitFor(ctx, confirmOpenExpr(), '删除确认框');
        await ctx.click('[data-act="confirm-yes"]');
        await waitFor(ctx, `mock.state.reminders.length === ${left - 1}`, '删除一条提醒');
      }
      await ctx.click('[data-act="rem-del"]');
      await ctx.wait(300);
      ctx.assert(
        (await ctx.page.eval<boolean>(`${confirmOpenExpr()}`)) === false,
        '只剩一条时不该弹确认框',
      );
      ctx.assert((await readState<number>(ctx, 'mock.state.reminders.length')) === 1, '不该真的删除');
      ctx.assert((await lastToastTitle(ctx)) === '至少保留一条提醒', '应提示至少保留一条提醒');
    },
  },
  {
    name: '预览弹窗提醒打开弹窗页面',
    async run(ctx: CaseContext): Promise<void> {
      await openRemindersTab(ctx);
      await pickReminder(ctx, 'r2');
      await ctx.click('[data-act="rem-preview"]');
      await waitFor(ctx, 'mock.state.page.open === true && mock.state.page.variant === "popup"', '打开弹窗页面');
      ctx.assert((await lastToastTitle(ctx)) === '当前未保存', '预览应标注当前未保存');
    },
  },
  {
    name: '预览锁屏进入 60 秒播放器预览',
    async run(ctx: CaseContext): Promise<void> {
      await openRemindersTab(ctx);
      await ctx.click('[data-act="rem-lock-preview"]');
      await waitFor(ctx, 'mock.state.player.open === true && mock.state.player.preview === true', '进入锁屏预览');
    },
  },
  {
    name: '插入剩余时间写在光标位置',
    async run(ctx: CaseContext): Promise<void> {
      await openRemindersTab(ctx);
      await ctx.fill('#rem-preBody', 'ab');
      await ctx.wait(200);
      await ctx.page.eval(`(() => {
        const el = document.querySelector('#rem-preBody');
        if (el instanceof HTMLTextAreaElement) { el.focus(); el.setSelectionRange(1, 1); }
        return true;
      })()`);
      await ctx.click('[data-act="rem-var"]');
      await waitFor(ctx, "mock.state.reminders[0].preBody.includes('{remaining}')", '插入剩余时间');
      ctx.assert(
        (await reminderField<string>(ctx, 'r1', 'preBody')) === 'a{remaining}b',
        '应插在光标位置',
      );
    },
  },
];
