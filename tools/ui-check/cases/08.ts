#!/usr/bin/env bun
/**
 * @file 08 健康锁屏的界面用例：时长差异、两种暂停、全屏 Esc、完成层与任务面板。
 *
 * 用例只驱动真实界面：正式锁屏从托盘菜单进入，预览从设置中心「锁屏」页签进入。
 */

import type { CaseContext } from '../lib.ts';

/** 打开设置中心的锁屏页签并点「预览锁屏」。 */
async function openPreview(ctx: CaseContext): Promise<void> {
  await ctx.click('[data-act="settings-tab"][data-tab="lock"]');
  await ctx.waitFor('[data-act="lock-preview"]');
  await ctx.click('[data-act="lock-preview"]');
  await ctx.waitFor('#player');
}

/** 从托盘菜单点「开始健康锁屏」进入正式休息。 */
async function openFormal(ctx: CaseContext): Promise<void> {
  await ctx.rclick('#tray-btn');
  await ctx.waitFor('#tray-menu [data-item="lock"]');
  await ctx.click('#tray-menu [data-item="lock"]');
  await ctx.waitFor('#player');
}

/** 向当前聚焦元素派发一次按键；用例上下文没有 `key` 方法（键名被用例键占用）。 */
async function pressKey(ctx: CaseContext, key: string): Promise<void> {
  await ctx.page.eval(`(() => {
    const target = document.activeElement || document.body;
    const init = { key: ${JSON.stringify(key)}, bubbles: true, cancelable: true };
    target.dispatchEvent(new KeyboardEvent('keydown', init));
    target.dispatchEvent(new KeyboardEvent('keyup', init));
    return true;
  })()`);
}

/** 把休息计时跳到末尾，让这次休息立即进入完成层（进度条已移除，改走会话命令）。 */
async function dragToEnd(ctx: CaseContext): Promise<void> {
  await ctx.page.eval(`(async () => {
    const commands = await import('/src/api/commands.ts');
    const result = await commands.callCommand('session_lock_seek', { seconds: 999999 });
    if (result && result.ok === false) throw new Error(result.message);
    return true;
  })()`);
  await ctx.wait(120);
}

/** 读取今日清单的完成数与首条 id。 */
async function todaySnapshot(ctx: CaseContext): Promise<{ done: number; firstId: string; total: number }> {
  return ctx.page.eval(`(() => {
    const items = window.__jjMock.state.today.items;
    return {
      done: items.filter((item) => item.done).length,
      firstId: items[0] ? items[0].id : '',
      total: items.length,
    };
  })()`);
}

export default [
  {
    name: '正式休息时长取设置默认值且可退出',
    async run(ctx: CaseContext): Promise<void> {
      await openFormal(ctx);
      ctx.assert((await ctx.text('#p-time')).endsWith('/ 20:00'), `正式休息总时长应为 20:00，实际 ${await ctx.text('#p-time')}`);
      ctx.assert((await ctx.text('#p-exit')) === '退出', '正式休息的退出按钮应写「退出」');
      ctx.assert(!(await ctx.exists('#p-preview')), '正式休息不应显示预览标记');
      await ctx.click('#p-exit');
      ctx.assert(!(await ctx.exists('#player')), '退出后锁屏应关闭');
    },
  },
  {
    name: '预览模式总时长 60 秒且退出按钮改写',
    async run(ctx: CaseContext): Promise<void> {
      await openPreview(ctx);
      ctx.assert((await ctx.text('#p-time')).endsWith('/ 01:00'), `预览总时长应为 01:00，实际 ${await ctx.text('#p-time')}`);
      ctx.assert(await ctx.exists('#p-preview'), '预览应显示「预览模式」标记');
      ctx.assert((await ctx.text('#p-exit')) === '退出预览', '预览的退出按钮应写「退出预览」');
      await pressKey(ctx, 'Escape');
      ctx.assert(!(await ctx.exists('#player')), '预览里 Esc 应关闭锁屏');
    },
  },
  {
    name: '休息计时与视频播放各自暂停',
    async run(ctx: CaseContext): Promise<void> {
      await openPreview(ctx);
      await ctx.wait(2500);
      ctx.assert((await ctx.text('#p-time')) !== '00:00 / 01:00', '计时应已开始推进');
      await ctx.click('#p-play');
      const paused = await ctx.text('#p-time');
      await ctx.wait(1500);
      ctx.assert((await ctx.text('#p-time')) === paused, '暂停休息计时后时间不应变化');
      await ctx.click('#p-vplay');
      ctx.assert((await ctx.attr('#p-stage', 'data-playing')) === 'false', '视频应单独暂停');
      await ctx.wait(1200);
      ctx.assert((await ctx.text('#p-time')) === paused, '视频暂停不应影响休息计时');
      await ctx.click('#p-play');
      await ctx.wait(2000);
      ctx.assert((await ctx.text('#p-time')) !== paused, '恢复后休息计时应继续推进');
    },
  },
  {
    name: '舞台全屏后 Esc 先退全屏',
    async run(ctx: CaseContext): Promise<void> {
      await openPreview(ctx);
      await ctx.click('#p-full');
      ctx.assert((await ctx.attr('#p-stage', 'data-fs')) === 'true', '点全屏后舞台应进入全屏');
      ctx.assert(await ctx.exists('#player'), '进入全屏时锁屏仍应存在');
      await pressKey(ctx, 'Escape');
      ctx.assert((await ctx.attr('#p-stage', 'data-fs')) === 'false', 'Esc 应只退出全屏');
      ctx.assert(await ctx.exists('#player'), '退出全屏后锁屏不应关闭');
    },
  },
  {
    name: '拖到最右立刻结束预览且不自动关闭',
    async run(ctx: CaseContext): Promise<void> {
      await openPreview(ctx);
      await dragToEnd(ctx);
      ctx.assert(await ctx.exists('#p-complete'), '拖到最右应立刻出现完成层');
      ctx.assert((await ctx.text('#pc-title')) === '预览结束', '预览完成层标题应为「预览结束」');
      ctx.assert(!(await ctx.exists('#pc-auto')), '预览完成层不应显示自动关闭倒计时');
      await ctx.wait(2200);
      ctx.assert(await ctx.exists('#p-complete'), '预览完成层不应自动关闭');
    },
  },
  {
    name: '正式完成层 15 秒自动关闭并提示休息结束',
    async run(ctx: CaseContext): Promise<void> {
      await openFormal(ctx);
      await dragToEnd(ctx);
      ctx.assert(await ctx.exists('#p-complete'), '拖到最右应立刻出现完成层');
      ctx.assert((await ctx.text('#pc-title')) === '休息完成', '正式完成层标题应为「休息完成」');
      ctx.assert((await ctx.text('#pc-auto')).includes('15 秒后自动关闭'), '正式完成层应显示 15 秒倒计时');
      await ctx.wait(10_000);
      await ctx.wait(7000);
      ctx.assert(!(await ctx.exists('#player')), '完成层应在 15 秒后自动关闭');
      ctx.assert((await ctx.text('#toast-stack')).includes('休息结束'), '自动关闭后应提示休息结束');
    },
  },
  {
    name: '面板勾选连带子任务并写回今日清单',
    async run(ctx: CaseContext): Promise<void> {
      await openPreview(ctx);
      const before = await todaySnapshot(ctx);
      ctx.assert(before.done === 1, `种子今日清单应有 1 条已完成，实际 ${before.done}`);
      await ctx.click('#p-tasks-list .pl-task .check');
      const after = await todaySnapshot(ctx);
      ctx.assert(after.done === 3, `勾选父任务应连带两条子任务，实际完成 ${after.done}`);
      ctx.assert(after.firstId === 'n4', '已完成的条目应排到末尾');
      ctx.assert((await ctx.text('#p-tasks-count')) === '3 / 4', '面板计数应同步更新');
      await ctx.click('#p-tasks-btn');
      ctx.assert((await ctx.attr('#p-tasks', 'data-open')) === 'false', '收起后面板应只剩标题行');
    },
  },
  {
    name: '面板添加任务写回今日清单',
    async run(ctx: CaseContext): Promise<void> {
      await openPreview(ctx);
      await ctx.fill('#p-task-input', '锁屏里加的一件事');
      await ctx.click('[data-act="p-task-add"]');
      const snapshot = await todaySnapshot(ctx);
      ctx.assert(snapshot.total === 5, `添加后今日清单应为 5 条，实际 ${snapshot.total}`);
      const title = await ctx.page.eval(`window.__jjMock.state.today.items[4].title`);
      ctx.assert(title === '锁屏里加的一件事', `新任务标题不对：${title}`);
    },
  },
  {
    name: '锁屏底部整段进度条已移除',
    async run(ctx: CaseContext): Promise<void> {
      await openPreview(ctx);
      ctx.assert(!(await ctx.exists('#p-progress')), '底部整段休息进度条应已移除');
      ctx.assert(!(await ctx.exists('#p-fill')), '进度条填充块应已移除');
      ctx.assert(await ctx.exists('#p-seek'), '视频舞台的单视频进度条应保留');
      ctx.assert(await ctx.exists('#p-time'), '已休息时长文案应保留');
    },
  },
  {
    name: '拖动视频进度不卸载画面且真的跳转',
    async run(ctx: CaseContext): Promise<void> {
      await openPreview(ctx);
      const before = await ctx.page.eval<number>(`document.querySelector('#p-video')?.currentTime ?? -1`);
      await ctx.page.eval(`(() => {
        const seek = document.querySelector('#p-seek');
        seek.value = '60';
        seek.dispatchEvent(new Event('input', { bubbles: true }));
        return true;
      })()`);
      await ctx.wait(400);
      ctx.assert(await ctx.exists('#p-media'), '拖动后视频舞台应仍在');
      const after = await ctx.page.eval<number>(`document.querySelector('#p-video')?.currentTime ?? -1`);
      ctx.assert(after > before, `拖动后播放位置应前移：${before} → ${after}`);
    },
  },
];
