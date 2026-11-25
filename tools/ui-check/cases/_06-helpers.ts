/**
 * @file 06 调度用例的共享工具。
 *
 * 文件名以下划线开头，不匹配 `cases.ts` 的用例文件名规则，因此不会被当成一条用例执行；
 * 只由 `06.ts` 静态导入。页面里的命令调用一律从资源时间线取应用实际加载的模块地址，
 * 避免 Vite 的 HMR 时间戳让测试拿到另一个未注入 Mock 传输的模块实例。
 */
import type { CaseContext } from '../lib.ts';

/** 页面里一条提醒的调度快照，字段都是用例关心的最小集合。 */
export interface SchedulerSnapshot {
  corner: { open: boolean; reminderId: string; kind: string; countdownSec: number };
  playerOpen: boolean;
  pageOpen: boolean;
  pauseReason: string | null;
  nextFireAt: Record<string, number>;
}

/** 在页面上下文里取一次调度快照。 */
const SNAPSHOT_JS = `(() => {
  const state = window.__jjMock.state;
  return {
    corner: {
      open: state.corner.open,
      reminderId: state.corner.reminderId,
      kind: state.corner.kind,
      countdownSec: state.corner.countdownSec,
    },
    playerOpen: state.player.open,
    pageOpen: state.page.open,
    pauseReason: state.scheduler.pauseReason,
    nextFireAt: { ...state.scheduler.nextFireAt },
  };
})()`;

/**
 * 复位 Mock 并只启用指定提醒，把生效时段放宽到全天。
 *
 * @param ctx 用例上下文
 * @param enabledIds 需要启用的提醒 id；其余一律停用
 * @returns 无
 */
export async function setup(ctx: CaseContext, enabledIds: readonly string[]): Promise<void> {
  await ctx.page.eval(`(() => {
    const mock = window.__jjMock;
    if (!mock) throw new Error('window.__jjMock 不存在，Mock 未装配');
    mock.seed();
    const state = mock.state;
    for (const reminder of state.reminders) {
      reminder.enabled = ${JSON.stringify(enabledIds)}.includes(reminder.id);
      reminder.from = '00:00';
      reminder.to = '23:59';
    }
    state.configApplied.pauseWindow = false;
    state.scheduler.pauseReason = null;
    state.scheduler.pausedUntil = null;
    state.scheduler.nextFireAt = {};
    state.scheduler.lastFiredAt = {};
  })()`);
}

/**
 * 走页面里的真实命令通道执行一条 Mock 命令。
 *
 * @param ctx 用例上下文
 * @param name 命令 id
 * @returns 命令返回值
 */
export async function command(ctx: CaseContext, name: string): Promise<unknown> {
  return ctx.page.eval(`(async () => {
    const entry = performance.getEntriesByType('resource')
      .map((item) => item.name)
      .find((itemName) => itemName.includes('/src/api/commands.ts'));
    const module = await import(entry ?? '/src/api/commands.ts');
    return await module.callCommand(${JSON.stringify(name)});
  })()`);
}

/**
 * 调用页面里应用实际持有的调度模块，用于暂停与恢复。
 *
 * @param ctx 用例上下文
 * @param action `pauseAll` 或 `resumeAll`
 * @returns 无
 */
export async function schedulerCall(
  ctx: CaseContext,
  action: 'pauseAll' | 'resumeAll',
): Promise<void> {
  await ctx.page.eval(`(async () => {
    const entry = performance.getEntriesByType('resource')
      .map((item) => item.name)
      .find((itemName) => itemName.includes('/src/mock/scheduler.ts'));
    const module = await import(entry ?? '/src/mock/scheduler.ts');
    module[${JSON.stringify(action)}]('manual');
  })()`);
}

/**
 * 读取一次调度快照。
 *
 * @param ctx 用例上下文
 * @returns 当前角落卡、播放器、页面与下次触发时间
 */
export async function snapshot(ctx: CaseContext): Promise<SchedulerSnapshot> {
  return ctx.page.eval<SchedulerSnapshot>(SNAPSHOT_JS);
}

/**
 * 修改一条提醒的字段。
 *
 * @param ctx 用例上下文
 * @param id 提醒 id
 * @param patch 需要覆盖的字段，序列化后写进页面
 * @returns 无
 */
export async function patchReminder(
  ctx: CaseContext,
  id: string,
  patch: Record<string, unknown>,
): Promise<void> {
  await ctx.page.eval(`(() => {
    const reminder = window.__jjMock.state.reminders.find((item) => item.id === ${JSON.stringify(id)});
    if (!reminder) throw new Error('找不到提醒：${id}');
    Object.assign(reminder, ${JSON.stringify(patch)});
  })()`);
}

/**
 * 把某条提醒的下次触发改成已到期，模拟时间已到。
 *
 * @param ctx 用例上下文
 * @param id 提醒 id
 * @returns 无
 */
export async function markDue(ctx: CaseContext, id: string): Promise<void> {
  await ctx.page.eval(`(() => {
    window.__jjMock.state.scheduler.nextFireAt[${JSON.stringify(id)}] = Date.now() - 500;
  })()`);
}

/**
 * 读取角落卡区域的实际 DOM 数量与文本，验证事件到界面的链路。
 *
 * @param ctx 用例上下文
 * @returns `.prealert` 节点数量与文本内容
 */
export async function cornerDom(ctx: CaseContext): Promise<{ count: number; text: string }> {
  return ctx.page.eval<{ count: number; text: string }>(`(() => {
    const cards = document.querySelectorAll('#corner .prealert');
    return { count: cards.length, text: cards[0]?.textContent ?? '' };
  })()`);
}

/**
 * 等待角落卡区域渲染出指定数量的卡片。
 *
 * 事件到 store 再到组件跨了一个 Vue 刷新周期，固定等待在慢机器上会误判；
 * 这里按 100 毫秒轮询到截止时间，再返回最后一次读数供断言。
 *
 * @param ctx 用例上下文
 * @param expected 期望的 `.prealert` 数量
 * @param timeoutMs 最长等待毫秒数
 * @returns 截止时的实际数量与文本
 */
export async function waitCornerDom(
  ctx: CaseContext,
  expected: number,
  timeoutMs = 2000,
): Promise<{ count: number; text: string }> {
  const deadline = Date.now() + timeoutMs;
  let last = await cornerDom(ctx);
  while (last.count !== expected && Date.now() < deadline) {
    await ctx.wait(100);
    last = await cornerDom(ctx);
  }
  return last;
}
