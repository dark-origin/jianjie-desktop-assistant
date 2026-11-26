/**
 * @file 10 今日任务窗口的界面用例：日期、添加、层级、勾选、详情校验、子任务、
 * 清空已完成与 Markdown 视图。
 *
 * 每条用例都会新开页面，因此 Mock 状态都是基准数据（n1–n4，其中 n2 已完成）。
 * 任务栏相关断言已移到 windows.ts。
 */
import type { CaseContext } from '../lib.ts';

/** 打开今日任务窗口。 */
async function openToday(ctx: CaseContext): Promise<void> {
  await ctx.click('#dock-tasks');
  await ctx.waitFor('#today-list');
  await ctx.wait(120);
}

/** 进入正式健康锁屏。 */
async function openLock(ctx: CaseContext): Promise<void> {
  await ctx.page.eval(`(async () => {
    const entry = performance.getEntriesByType('resource')
      .map((item) => item.name)
      .find((name) => name.includes('/src/api/commands.ts'));
    const module = await import(entry ?? '/src/api/commands.ts');
    await module.callCommand('session_open_preview', { request: { kind: 'lock', reminderId: 'r1' } });
  })()`);
  await ctx.waitFor('#player', 3000);
}

/**
 * 向当前聚焦元素派发按键。
 *
 * `createCaseContext` 的 `key` 字段（用例键）遮蔽了会话的 `key()` 方法，
 * 因此用例里直接走页面脚本派发键盘事件。
 *
 * @param ctx 用例上下文
 * @param key 键名，如 `Enter`、`Tab`、空格
 * @param shift 是否按住 Shift
 */
async function pressKey(ctx: CaseContext, key: string, shift = false): Promise<void> {
  await ctx.page.eval(`(() => {
    const target = document.activeElement || document.body;
    const init = {
      key: ${JSON.stringify(key)},
      shiftKey: ${shift ? 'true' : 'false'},
      bubbles: true,
      cancelable: true,
    };
    target.dispatchEvent(new KeyboardEvent('keydown', init));
    target.dispatchEvent(new KeyboardEvent('keyup', init));
    return true;
  })()`);
}

/** 用例列表。 */
export default [
  {
    name: '日期按当天生成',
    async run(ctx: CaseContext): Promise<void> {
      await openToday(ctx);
      const shown = await ctx.text('#today-date');
      const expected = await ctx.page.eval<string>(`(() => {
        const now = new Date();
        const week = ['周日', '周一', '周二', '周三', '周四', '周五', '周六'];
        return now.getMonth() + 1 + ' 月 ' + now.getDate() + ' 日 · ' + week[now.getDay()];
      })()`);
      ctx.assert(shown === expected, `日期应为「${expected}」，实际「${shown}」`);
    },
  },
  {
    name: '回车添加任务',
    async run(ctx: CaseContext): Promise<void> {
      await openToday(ctx);
      const before = await ctx.count('#today-list .task');
      await ctx.fill('#today-input', '回车加一件');
      await pressKey(ctx, 'Enter');
      await ctx.wait(150);
      const after = await ctx.count('#today-list .task');
      ctx.assert(after === before + 1, `回车后任务数应从 ${before} 变为 ${before + 1}，实际 ${after}`);
      const inputValue = await ctx.page.eval<string>(
        `document.querySelector('#today-input').value`,
      );
      ctx.assert(inputValue === '', '添加后输入框应清空');
    },
  },
  {
    name: 'Tab 降级与 Shift+Tab 升级',
    async run(ctx: CaseContext): Promise<void> {
      await openToday(ctx);
      await ctx.focus('.task[data-task="n4"]');
      await pressKey(ctx, 'Tab');
      await ctx.wait(150);
      ctx.assert(
        await ctx.exists('.task[data-task="n4"][data-level="2"]'),
        'Tab 后 n4 应降到第 2 级',
      );
      await ctx.focus('.task[data-task="n4"]');
      await pressKey(ctx, 'Tab', true);
      await ctx.wait(150);
      ctx.assert(
        await ctx.exists('.task[data-task="n4"][data-level="1"]'),
        'Shift+Tab 后 n4 应升回第 1 级',
      );
    },
  },
  {
    name: '空格勾选任务',
    async run(ctx: CaseContext): Promise<void> {
      await openToday(ctx);
      const before = await ctx.text('#today-progress');
      await ctx.focus('.task[data-task="n4"]');
      await pressKey(ctx, ' ');
      await ctx.wait(150);
      ctx.assert(
        await ctx.exists('.task[data-task="n4"].is-done'),
        '空格后 n4 应变为已完成',
      );
      const after = await ctx.text('#today-progress');
      ctx.assert(after !== before, `完成数应变化，之前「${before}」，之后「${after}」`);
    },
  },
  {
    name: '空标题保存被拦截',
    async run(ctx: CaseContext): Promise<void> {
      await openToday(ctx);
      await ctx.click('.task[data-task="n4"] .task-more');
      await ctx.waitFor('#dlg-today[open]');
      await ctx.fill('#td-title', '   ');
      await ctx.click('#dlg-today [data-act="today-task-save"]');
      await ctx.wait(200);
      const stillOpen = await ctx.page.eval<boolean>(
        `document.querySelector('#dlg-today').open === true`,
      );
      ctx.assert(stillOpen, '空标题保存后弹窗应保持打开');
      ctx.assert(
        (await ctx.text('.task[data-task="n4"] .task-title')) === '晚上跑步 40 分钟',
        '空标题不应改写原任务',
      );
      await ctx.click('#dlg-today .dlg-head [data-act="dlg-close"]');
    },
  },
  {
    name: '添加子任务降一级',
    async run(ctx: CaseContext): Promise<void> {
      await openToday(ctx);
      await ctx.click('.task[data-task="n1"] .task-more');
      await ctx.waitFor('#dlg-today[open]');
      await ctx.click('#dlg-today [data-act="today-child"]');
      await ctx.wait(200);
      const row = await ctx.page.eval<string | null>(`(() => {
        const rows = Array.from(document.querySelectorAll('#today-list .task'));
        const found = rows.find((row) => row.querySelector('.task-title')?.textContent?.trim() === '新子任务');
        return found ? found.getAttribute('data-level') : null;
      })()`);
      ctx.assert(row === '2', `新子任务应为第 2 级，实际 ${row}`);
      const closed = await ctx.page.eval<boolean>(`document.querySelector('#dlg-today').open === false`);
      ctx.assert(closed, '添加子任务后详情弹窗应关闭');
    },
  },
  {
    name: '清空已完成不确认',
    async run(ctx: CaseContext): Promise<void> {
      await openToday(ctx);
      const before = await ctx.count('#today-list .task');
      await ctx.click('[data-act="today-clear"]');
      await ctx.wait(150);
      const after = await ctx.count('#today-list .task');
      ctx.assert(after === before - 1, `清空后应只剩 ${before - 1} 条，实际 ${after}`);
      ctx.assert(!(await ctx.exists('#dlg-confirm[open]')), '清空已完成不应弹确认框');
    },
  },
  {
    name: 'Markdown 视图切换与回写',
    async run(ctx: CaseContext): Promise<void> {
      await openToday(ctx);
      await ctx.click('#today-md-btn');
      await ctx.waitFor('[data-today-md]', 3000);
      ctx.assert(await ctx.exists('[data-today-md]'), '切换后应出现 Markdown 文本域');
      const label = await ctx.text('#today-md-btn');
      ctx.assert(label === '卡片视图', `按钮应变为「卡片视图」，实际「${label}」`);
      await ctx.fill('[data-today-md]', '- [ ] 只用一行');
      await ctx.wait(150);
      await ctx.click('#today-md-btn');
      await ctx.wait(150);
      const count = await ctx.count('#today-list .task');
      ctx.assert(count === 1, `Markdown 回写后应只有 1 条任务，实际 ${count}`);
      ctx.assert(
        (await ctx.text('.task[data-task] .task-title')) === '只用一行',
        'Markdown 回写后标题应为「只用一行」',
      );
    },
  },
  {
    name: '锁屏面板勾选后今日仍保持 Markdown 视图',
    async run(ctx: CaseContext): Promise<void> {
      await openToday(ctx);
      await ctx.click('#today-md-btn');
      await ctx.waitFor('[data-today-md]', 3000);
      await openLock(ctx);
      if ((await ctx.attr('#p-tasks', 'data-open')) === 'false') {
        await ctx.click('#p-tasks-btn');
        await ctx.wait(200);
      }
      await ctx.click('#p-tasks-list .pl-task .check');
      await ctx.wait(200);
      const mode = await ctx.page.eval<boolean>('window.__jjMock.state.today.markdownMode === true');
      ctx.assert(mode, '从锁屏面板勾选后 state.today.markdownMode 应仍为 true');
      ctx.assert(await ctx.exists('[data-today-md]'), '今日窗口应仍在 Markdown 视图');
    },
  },
  {
    name: '任务详情弹窗点遮罩关闭、点内容不关闭',
    async run(ctx: CaseContext): Promise<void> {
      await openToday(ctx);
      await ctx.click('#today-list .task');
      await ctx.waitFor('#dlg-today[open]', 3000);
      await ctx.page.eval(`document.querySelector('#dlg-today').dispatchEvent(
        new PointerEvent('pointerdown', { bubbles: true, button: 0 }),
      )`);
      await ctx.wait(200);
      ctx.assert(
        !(await ctx.page.eval<boolean>("document.querySelector('#dlg-today').open")),
        '点击遮罩应关闭弹窗',
      );
      await ctx.click('#today-list .task');
      await ctx.waitFor('#dlg-today[open]', 3000);
      await ctx.page.eval(`document.querySelector('#dlg-today .dlg-head').dispatchEvent(
        new PointerEvent('pointerdown', { bubbles: true, button: 0 }),
      )`);
      await ctx.wait(200);
      ctx.assert(
        await ctx.page.eval<boolean>("document.querySelector('#dlg-today').open"),
        '点击弹窗内容不应关闭',
      );
      await ctx.click('#dlg-today [data-act="dlg-close"]');
      await ctx.wait(150);
      ctx.assert(
        !(await ctx.page.eval<boolean>("document.querySelector('#dlg-today').open")),
        '右上角关闭按钮仍可用',
      );
    },
  },
];
