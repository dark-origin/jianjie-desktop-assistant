/**
 * 05 今日任务模板的界面用例。
 *
 * 覆盖五组验收：新建模板的默认内容、用今日清单生成模板的名称与条目、
 * 卡片与 Markdown 双向同步、追加弹窗里「今日已有」的禁勾与计数、
 * 追加之后今日清单与提示条的变化。每条用例使用独立页面，改动互不影响。
 */
import type { CaseContext } from '../lib.ts';

/** 从 Mock 状态里读一个表达式，页面未挂 Mock 时抛错。 */
async function readState<T>(ctx: CaseContext, expr: string): Promise<T> {
  const value = await ctx.page.eval<T | null>(`(() => {
    const mock = window.__jjMock;
    return mock ? (${expr}) : null;
  })()`);
  if (value === null) throw new Error('Mock 调试接口不可用：window.__jjMock 缺失');
  return value;
}

/** 打开设置中心的今日任务模板页签。 */
async function openTemplates(ctx: CaseContext): Promise<void> {
  await ctx.waitFor('#set-nav');
  await ctx.click('#set-nav [data-tab="today"]');
  await ctx.waitFor('#tpl-list');
}

/** 打开今日任务窗口。 */
async function openToday(ctx: CaseContext): Promise<void> {
  await ctx.click('#dock-tasks');
  await ctx.waitFor('#today-list', 5000);
  await ctx.wait(120);
}

/** 打开追加模板弹窗并等条目渲染完成。 */
async function openAppend(ctx: CaseContext): Promise<void> {
  await openToday(ctx);
  await ctx.click('[data-act="tpl-append-open"]');
  await ctx.waitFor('#dlg-tpl-append .tp-item');
}

/** 在聚焦的条目行上派发一次 Tab；Shift 为反向（升级）。 */
async function pressTabOnRow(ctx: CaseContext, taskId: string, shift = false): Promise<void> {
  await ctx.page.eval(`(() => {
    const row = document.querySelector('.task[data-task="${taskId}"]');
    if (!row) return false;
    row.focus();
    row.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', shiftKey: ${shift}, bubbles: true, cancelable: true }));
    return true;
  })()`);
  await ctx.wait(200);
}

export default [
  {
    name: '新增模板得到「新模板」与一条「第一件事」并选中',
    async run(ctx: CaseContext): Promise<void> {
      await openTemplates(ctx);
      await ctx.click('[data-act="tpl-add"]');
      await ctx.wait(250);

      const count = await readState<number>(ctx, 'mock.state.templates.length');
      ctx.assert(count === 4, `应有 4 个模板，实际 ${count}`);
      const last = await readState<{ id: string; name: string; items: { title: string; level: number }[] }>(
        ctx,
        'mock.state.templates[3]',
      );
      ctx.assert(last.name === '新模板', `新模板名称应为「新模板」，实际「${last.name}」`);
      ctx.assert(last.items.length === 1 && last.items[0].title === '第一件事', '新模板应含一条「第一件事」');
      ctx.assert(last.items[0].level === 1, '第一条应是一级');
      ctx.assert(
        (await ctx.attr(`#tpl-list .rem-item[data-id="${last.id}"]`, 'aria-current')) === 'true',
        '新模板应立即选中',
      );
      ctx.assert((await ctx.text('#tpl-list .rem-item:last-child strong')) === '新模板', '列表末行应显示新模板');
    },
  },
  {
    name: '用今天清单生成模板：名称带条数、条目复制标题与层级',
    async run(ctx: CaseContext): Promise<void> {
      await openTemplates(ctx);
      await ctx.click('[data-act="tpl-capture"]');
      await ctx.wait(250);

      const last = await readState<{ name: string; items: { title: string; level: number; done: boolean }[] }>(
        ctx,
        'mock.state.templates[mock.state.templates.length - 1]',
      );
      ctx.assert(last.name === '今日清单 4 条', `模板名应为「今日清单 4 条」，实际「${last.name}」`);
      const today = await readState<{ title: string; level: number }[]>(ctx, 'mock.state.today.items');
      ctx.assert(last.items.length === today.length, '条目数应与今日清单一致');
      ctx.assert(
        last.items.every((item, index) => item.title === today[index].title && item.level === today[index].level),
        '条目应复制今日清单的标题与层级',
      );
      ctx.assert(last.items.every((item) => !item.done), '生成模板不应复制完成状态');
      ctx.assert((await ctx.count('#tpl-list .rem-item')) === 4, '列表应有 4 个模板');
    },
  },
  {
    name: 'Markdown 与卡片双向同步',
    async run(ctx: CaseContext): Promise<void> {
      await openTemplates(ctx);
      await ctx.click('[data-act="tpl-md"]');
      await ctx.waitFor('[data-tpl-md="tp1"]');

      await ctx.fill('[data-tpl-md="tp1"]', '- [ ] 重新整理清单\n  - [x] 子项已完成');
      await ctx.wait(250);
      await ctx.click('[data-act="tpl-md"]');
      await ctx.waitFor('#tpl-todo .task');

      ctx.assert((await ctx.count('#tpl-todo .task')) === 2, '切回卡片后应有 2 条条目');
      ctx.assert((await ctx.attr('#tpl-todo .task:nth-child(2)', 'data-level')) === '2', '缩进两格的条目应为二级');
      ctx.assert(
        (await ctx.attr('#tpl-todo .task:nth-child(2)', 'class'))?.includes('is-done') === true,
        '`- [x]` 的条目应显示为已完成',
      );
    },
  },
  {
    name: 'Tab 调整模板条目层级并带整棵子树',
    async run(ctx: CaseContext): Promise<void> {
      await openTemplates(ctx);
      await ctx.waitFor('#tpl-todo .task[data-task="tp1-i1"]');
      await pressTabOnRow(ctx, 'tp1-i1');
      ctx.assert(
        (await ctx.attr('#tpl-todo .task[data-task="tp1-i1"]', 'data-level')) === '2',
        'Tab 后条目应降为二级',
      );
      await pressTabOnRow(ctx, 'tp1-i1', true);
      ctx.assert(
        (await ctx.attr('#tpl-todo .task[data-task="tp1-i1"]', 'data-level')) === '1',
        'Shift+Tab 后应回到一级',
      );
    },
  },
  {
    name: '追加弹窗把今日已有条目禁勾且计数为 0',
    async run(ctx: CaseContext): Promise<void> {
      await openTemplates(ctx);
      await ctx.click('[data-act="tpl-capture"]');
      await ctx.wait(250);
      await openAppend(ctx);

      ctx.assert((await ctx.count('#dlg-tpl-append .tp-item.is-dup')) === 4, '4 条都应与今日同名');
      ctx.assert((await ctx.text('#tpl-append-count')) === '已选 0 / 4', '计数应为「已选 0 / 4」');
      ctx.assert((await ctx.attr('#tpl-append-ok', 'disabled')) !== null, '没有可追加条目时追加按钮应禁用');
    },
  },
  {
    name: '追加模板把条目接到今日清单末尾并给出提示',
    async run(ctx: CaseContext): Promise<void> {
      await openAppend(ctx);
      ctx.assert((await ctx.text('#tpl-append-count')) === '已选 3 / 3', '默认应在「已选 3 / 3」');

      await ctx.click('#tpl-append-ok');
      await ctx.wait(400);
      const total = await readState<number>(ctx, 'mock.state.today.items.length');
      ctx.assert(total === 7, `今日清单应增加到 7 条，实际 ${total}`);
      const appended = await readState<{ title: string }[]>(ctx, 'mock.state.today.items.slice(4)');
      ctx.assert(appended.length === 3, '末尾应接上 3 条模板条目');
      ctx.assert(
        (await ctx.text('#toast-stack .toast:last-child strong')).includes('已追加 3 条'),
        '提示条应显示「已追加 3 条」',
      );
      ctx.assert(
        (await ctx.text('#toast-stack .toast:last-child')).includes('专注三件事'),
        '提示条正文应带模板名',
      );
      ctx.assert(
        (await ctx.text('#today-progress')).includes('完成 1 / 7'),
        '今日完成数应变成 1 / 7',
      );
    },
  },
  {
    name: '模板改名清空后变成「未命名模板」',
    async run(ctx: CaseContext): Promise<void> {
      await openTemplates(ctx);
      await ctx.fill('[data-act="tpl-name"]', '');
      await ctx.wait(250);
      ctx.assert(
        (await ctx.text('#tpl-list .rem-item[data-id="tp1"] strong')) === '未命名模板',
        '清空名称后列表应显示「未命名模板」',
      );
    },
  },
  {
    name: '删除模板先确认，删后选中剩下的第一条',
    async run(ctx: CaseContext): Promise<void> {
      await openTemplates(ctx);
      await ctx.click('[data-act="tpl-del"]');
      await ctx.waitFor('#dlg-confirm');
      ctx.assert((await ctx.text('#c-title')) === '删除模板', '确认框标题应为「删除模板」');
      ctx.assert((await ctx.text('#c-body')).includes('删除后不再出现在套用列表里'), '确认框应说明删除后果');
      await ctx.click('[data-act="confirm-yes"]');
      await ctx.wait(300);

      const left = await readState<{ id: string }[]>(ctx, 'mock.state.templates');
      ctx.assert(left.length === 2, `删除后应剩 2 个模板，实际 ${left.length}`);
      ctx.assert(
        (await ctx.attr(`#tpl-list .rem-item[data-id="${left[0].id}"]`, 'aria-current')) === 'true',
        '应自动选中剩下的第一条',
      );
    },
  },
];
