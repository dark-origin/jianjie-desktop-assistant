/**
 * 01 托盘、任务栏与窗口的界面用例。
 *
 * 覆盖五条验收：三个入口互斥高亮、关闭窗口后收起且无高亮、退出后只剩退出卡片、
 * 重启回到设置中心、点暂停胶囊恢复提醒。每条用例使用独立页面，互不影响。
 */
import type { CaseContext } from '../lib.ts';

/** 单条用例的形状。 */
interface Case {
  /** 用例名，输出里显示。 */
  name: string;
  /** 执行函数。 */
  run: (ctx: CaseContext) => Promise<void>;
}

/** 读取 Mock 状态里的当前窗口，验证「收起」这种视图之外的状态。 */
async function currentWin(ctx: CaseContext): Promise<string | null> {
  return ctx.page.eval<string | null>('window.__jjMock?.state?.shell?.win ?? null');
}

/** 从托盘菜单退出到退出卡片。 */
async function quitToCard(ctx: CaseContext): Promise<void> {
  await ctx.rclick('#tray-btn');
  await ctx.click('[data-act="tray-item"][data-item="quit"]');
  await ctx.waitFor('#dlg-confirm');
  await ctx.click('#c-yes');
  await ctx.wait(150);
}

const shell: Case[] = [
  {
    name: '三个入口互斥高亮',
    async run(ctx) {
      await ctx.click('#dock-board');
      await ctx.wait(120);
      ctx.assert((await currentWin(ctx)) === 'board', '打开看板后 shell.win 应为 board');
      ctx.assert((await ctx.attr('#dock-board', 'aria-current')) === 'true', '计划看板入口应高亮');
      ctx.assert((await ctx.attr('#dock-settings', 'aria-current')) === 'false', '设置中心入口不应高亮');
      ctx.assert((await ctx.attr('#dock-tasks', 'aria-current')) === 'false', '今日任务入口不应高亮');

      await ctx.click('#dock-tasks');
      await ctx.wait(120);
      ctx.assert((await currentWin(ctx)) === 'today', '打开今日任务后 shell.win 应为 today');
      ctx.assert((await ctx.attr('#dock-tasks', 'aria-current')) === 'true', '今日任务入口应高亮');
      ctx.assert((await ctx.attr('#dock-board', 'aria-current')) === 'false', '计划看板入口应取消高亮');
      ctx.assert((await ctx.attr('#dock-settings', 'aria-current')) === 'false', '设置中心入口不应高亮');
    },
  },
  {
    name: '关闭窗口后收起且无入口高亮',
    async run(ctx) {
      await ctx.click('#win-settings [data-act="close-window"]');
      await ctx.wait(150);
      ctx.assert((await currentWin(ctx)) === null, '关闭后 shell.win 应为 null');
      ctx.assert(!(await ctx.exists('#win-settings')), '设置中心窗口应收起');
      ctx.assert((await ctx.attr('#dock-settings', 'aria-current')) === 'false', '设置中心入口不应高亮');
      ctx.assert((await ctx.attr('#dock-board', 'aria-current')) === 'false', '计划看板入口不应高亮');
      ctx.assert((await ctx.attr('#dock-tasks', 'aria-current')) === 'false', '今日任务入口不应高亮');
    },
  },
  {
    name: '退出后只剩退出卡片',
    async run(ctx) {
      await quitToCard(ctx);
      ctx.assert((await currentWin(ctx)) === null, '退出后不应有打开的窗口');
      ctx.assert(!(await ctx.exists('#dock')), '退出后任务栏应隐去');
      ctx.assert(await ctx.exists('#quit-card'), '退出后应只剩退出卡片');
      ctx.assert((await ctx.text('#quit-card h2')) === '简颉已在后台退出', '退出卡片标题应保持原型文案');
    },
  },
  {
    name: '重启回到设置中心',
    async run(ctx) {
      await quitToCard(ctx);
      await ctx.click('[data-act="restart-app"]');
      await ctx.wait(150);
      ctx.assert(await ctx.exists('#dock'), '重启后任务栏应恢复');
      ctx.assert(await ctx.exists('#win-settings'), '重启后应回到设置中心');
      ctx.assert((await ctx.attr('#dock-settings', 'aria-current')) === 'true', '设置中心入口应高亮');
      ctx.assert(!(await ctx.exists('#quit-card')), '重启后退出卡片应隐去');
      const toastText = await ctx.page.eval<string>(
        "JSON.stringify((window.__jjMock?.state?.toasts ?? []).map((t) => t.title))",
      );
      ctx.assert(toastText.includes('简颉已启动'), '重启后应提示「简颉已启动」');
    },
  },
  {
    name: '热键打开看板与今日任务',
    async run(ctx) {
      // 默认热键 Ctrl+Alt+B / Ctrl+Alt+T；页面内监听只认 KeyboardEvent，按真实组合键派发。
      const press = (key: string) => ctx.page.eval(`(() => {
        document.body.dispatchEvent(new KeyboardEvent('keydown', {
          key: ${JSON.stringify(key)},
          ctrlKey: true,
          altKey: true,
          bubbles: true,
          cancelable: true,
        }));
        return true;
      })()`);

      await press('b');
      await ctx.wait(150);
      ctx.assert((await currentWin(ctx)) === 'board', 'Ctrl+Alt+B 后 shell.win 应为 board');
      ctx.assert((await ctx.attr('#dock-board', 'aria-current')) === 'true', '热键打开看板后入口应高亮');

      await press('t');
      await ctx.wait(150);
      ctx.assert((await currentWin(ctx)) === 'today', 'Ctrl+Alt+T 后 shell.win 应为 today');
      ctx.assert((await ctx.attr('#dock-tasks', 'aria-current')) === 'true', '热键打开今日任务后入口应高亮');
    },
  },
  {
    name: '胶囊点击恢复提醒',
    async run(ctx) {
      await ctx.rclick('#tray-btn');
      await ctx.click('[data-act="tray-item"][data-item="pause"]');
      await ctx.wait(150);
      ctx.assert(await ctx.exists('#pause-pill'), '暂停后任务栏应出现暂停胶囊');
      ctx.assert((await ctx.attr('#tray-btn', 'data-state')) === 'paused', '暂停后托盘圆点应为暂停态');

      await ctx.click('#pause-pill');
      await ctx.wait(150);
      ctx.assert(!(await ctx.exists('#pause-pill')), '恢复后暂停胶囊应收起');
      ctx.assert((await ctx.attr('#tray-btn', 'data-state')) === 'normal', '恢复后托盘圆点应回到常态');
    },
  },
];

export default shell;
