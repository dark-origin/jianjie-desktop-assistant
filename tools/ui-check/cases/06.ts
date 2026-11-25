/**
 * @file 06 提醒调度的界面用例。
 *
 * 调度算法在 `src/mock/scheduler.ts`，本用例通过真实命令通道（`scheduler-tick`）驱动判定，
 * 并同时断言页面状态（`window.__jjMock.state`）与角落卡的 DOM。每条用例都先 `seed()` 复位，
 * 再只启用目标提醒，避免当前时刻与种子时间点相互干扰。
 */
import type { CaseContext } from '../lib.ts';
import {
  command,
  markDue,
  patchReminder,
  schedulerCall,
  setup,
  snapshot,
  waitCornerDom,
} from './_06-helpers.ts';

export default [
  {
    name: '间隔提醒改短间隔后到点弹角落卡',
    async run(ctx: CaseContext): Promise<void> {
      await setup(ctx, ['r2']);
      await patchReminder(ctx, 'r2', { gap: 1 });
      await markDue(ctx, 'r2');
      // 已到期的提醒改短间隔后，一次判定就会重排到当下并触发。
      await command(ctx, 'scheduler-tick');
      const fired = await snapshot(ctx);
      ctx.assert(fired.corner.open, '间隔到点后角落卡应打开');
      ctx.assert(fired.corner.reminderId === 'r2', `角落卡应属于 r2，实际 ${fired.corner.reminderId}`);
      ctx.assert(fired.corner.kind === 'popup', `弹窗型提醒应为 popup，实际 ${fired.corner.kind}`);
      ctx.assert(!fired.playerOpen, '弹窗型提醒不应进入锁屏');
      const dom = await waitCornerDom(ctx, 1);
      ctx.assert(dom.count === 1, `角落卡应渲染一张 .prealert，实际 ${dom.count} 张`);
      ctx.assert(dom.text.includes('喝口水吧'), `角落卡应显示提醒标题，实际「${dom.text.slice(0, 40)}」`);
      ctx.assert(
        (fired.nextFireAt.r2 ?? 0) > Date.now(),
        '触发后应把 r2 的下次触发排到未来',
      );
    },
  },
  {
    name: '定时提醒多组时间点取最近的更早者',
    async run(ctx: CaseContext): Promise<void> {
      await setup(ctx, ['r5']);
      const times = await ctx.page.eval<{ early: string; late: string; expected: number }>(`(() => {
        const state = window.__jjMock.state;
        const reminder = state.reminders.find((item) => item.id === 'r5');
        const now = new Date();
        const format = (date) => String(date.getHours()).padStart(2, '0') + ':' + String(date.getMinutes()).padStart(2, '0');
        const early = new Date(now.getTime() + 3 * 60_000);
        const late = new Date(now.getTime() + 8 * 60_000);
        reminder.times = [format(late), format(early)];
        const expected = new Date(early);
        expected.setSeconds(0, 0);
        return { early: format(early), late: format(late), expected: expected.getTime() };
      })()`);
      await command(ctx, 'scheduler-tick');
      const fired = await snapshot(ctx);
      ctx.assert(!fired.corner.open, '两个时间点都在未来时不应提前弹卡');
      const next = fired.nextFireAt.r5;
      ctx.assert(typeof next === 'number', 'r5 应有下次触发时间');
      const delta = Math.abs(next - times.expected);
      ctx.assert(
        delta < 1000,
        `下次触发应取更早的 ${times.early}（期望 ${String(times.expected)}，实际 ${String(next)}）`,
      );
    },
  },
  {
    name: '关闭的提醒到点不触发且不残留时间表',
    async run(ctx: CaseContext): Promise<void> {
      await setup(ctx, []);
      await patchReminder(ctx, 'r3', { enabled: false });
      await markDue(ctx, 'r3');
      await command(ctx, 'scheduler-tick');
      const fired = await snapshot(ctx);
      ctx.assert(!fired.corner.open, '停用的提醒不应弹角落卡');
      ctx.assert(!fired.playerOpen, '停用的提醒不应进入锁屏');
      ctx.assert(!fired.pageOpen, '停用的提醒不应打开整屏页');
      ctx.assert(
        fired.nextFireAt.r3 === undefined,
        `停用提醒不应留在时间表里，实际 ${String(fired.nextFireAt.r3)}`,
      );
    },
  },
  {
    name: '锁屏提醒提前量大于零先弹预提醒再进锁屏',
    async run(ctx: CaseContext): Promise<void> {
      await setup(ctx, ['r1']);
      await patchReminder(ctx, 'r1', { advance: 3 });
      await markDue(ctx, 'r1');
      await command(ctx, 'scheduler-tick');
      const prelock = await snapshot(ctx);
      ctx.assert(prelock.corner.open, '提前量大于零应先弹角落预提醒卡');
      ctx.assert(prelock.corner.reminderId === 'r1', `预提醒卡应属于 r1，实际 ${prelock.corner.reminderId}`);
      ctx.assert(prelock.corner.kind === 'lock', `预提醒卡类型应为 lock，实际 ${prelock.corner.kind}`);
      ctx.assert(prelock.corner.countdownSec === 3, `倒计时应从 3 开始，实际 ${prelock.corner.countdownSec}`);
      ctx.assert(!prelock.playerOpen, '倒计时未归零时不应进入锁屏');
      const prelockDom = await waitCornerDom(ctx, 1);
      ctx.assert(prelockDom.count === 1, `预提醒应渲染一张 .prealert，实际 ${prelockDom.count} 张`);
      ctx.assert(
        prelockDom.text.includes('该起来活动一下了'),
        `预提醒卡应显示锁屏提醒标题，实际「${prelockDom.text.slice(0, 40)}」`,
      );

      const counts: number[] = [prelock.corner.countdownSec];
      let locked = false;
      for (let step = 0; step < 3; step += 1) {
        await command(ctx, 'scheduler-tick');
        const current = await snapshot(ctx);
        counts.push(current.corner.open ? current.corner.countdownSec : 0);
        locked = current.playerOpen;
        if (locked) break;
      }
      ctx.assert(
        counts.join(',') === '3,2,1,0',
        `倒计时应逐秒递减到 0，实际 ${counts.join(',')}`,
      );
      ctx.assert(locked, '倒计时归零后应进入正式锁屏');
      const finalState = await snapshot(ctx);
      ctx.assert(!finalState.corner.open, '进入锁屏后角落卡应收起');
    },
  },
  {
    name: '锁屏提醒提前量为零直接进锁屏',
    async run(ctx: CaseContext): Promise<void> {
      await setup(ctx, ['r1']);
      await patchReminder(ctx, 'r1', { advance: 0 });
      await markDue(ctx, 'r1');
      await command(ctx, 'scheduler-tick');
      const fired = await snapshot(ctx);
      ctx.assert(!fired.corner.open, '提前量为零不应弹预提醒卡');
      ctx.assert(fired.playerOpen, '提前量为零应直接进入锁屏');
      const player = await ctx.page.eval<{ preview: boolean; durationSec: number }>(`(() => {
        const state = window.__jjMock.state.player;
        return { preview: state.preview, durationSec: state.durationSec };
      })()`);
      ctx.assert(!player.preview, '到点锁屏应为正式模式');
      ctx.assert(player.durationSec === 20 * 60, `正式时长应为 20 分钟，实际 ${player.durationSec} 秒`);
    },
  },
  {
    name: '锁屏提醒的下次触发提前 advance 秒',
    async run(ctx: CaseContext): Promise<void> {
      await setup(ctx, ['r1']);
      const planned = await ctx.page.eval<{ rule: number; expected: number }>(`(() => {
        const reminder = window.__jjMock.state.reminders.find((item) => item.id === 'r1');
        const rule = new Date(Date.now() + 10 * 60_000);
        rule.setSeconds(0, 0);
        const format = String(rule.getHours()).padStart(2, '0') + ':' + String(rule.getMinutes()).padStart(2, '0');
        reminder.times = [format];
        reminder.advance = 300;
        return { rule: rule.getTime(), expected: rule.getTime() - 300_000 };
      })()`);
      await command(ctx, 'scheduler-tick');
      const fired = await snapshot(ctx);
      const next = fired.nextFireAt.r1;
      ctx.assert(typeof next === 'number', 'r1 应有下次触发时间');
      ctx.assert(
        Math.abs(next - planned.expected) < 1000,
        `r1 下次触发应为规则时间减 300 秒（规则 ${String(planned.rule)}，期望 ${String(planned.expected)}，实际 ${String(next)}）`,
      );
      ctx.assert(!fired.corner.open, '预提醒时刻在未来时不应提前弹卡');
    },
  },
  {
    name: '暂停期间到点不触发恢复后重新计时',
    async run(ctx: CaseContext): Promise<void> {
      await setup(ctx, ['r2']);
      await patchReminder(ctx, 'r2', { gap: 1 });
      await markDue(ctx, 'r2');
      await schedulerCall(ctx, 'pauseAll');
      await command(ctx, 'scheduler-tick');
      await command(ctx, 'scheduler-tick');
      const paused = await snapshot(ctx);
      ctx.assert(paused.pauseReason === 'manual', `应处于手动暂停，实际 ${String(paused.pauseReason)}`);
      ctx.assert(!paused.corner.open, '暂停期间不应弹角落卡');
      ctx.assert(!paused.playerOpen, '暂停期间不应进入锁屏');
      const pausedDom = await waitCornerDom(ctx, 0, 600);
      ctx.assert(pausedDom.count === 0, `暂停期间角落卡不应渲染，实际 ${pausedDom.count} 张`);

      await schedulerCall(ctx, 'resumeAll');
      const resumed = await snapshot(ctx);
      ctx.assert(resumed.pauseReason === null, '恢复后不应残留暂停原因');
      ctx.assert(!resumed.corner.open, '恢复的瞬间不应补弹暂停期间的提醒');
      ctx.assert(
        (resumed.nextFireAt.r2 ?? 0) > Date.now(),
        `恢复后应从当下重新计时，实际 ${String(resumed.nextFireAt.r2)}`,
      );
    },
  },
];
