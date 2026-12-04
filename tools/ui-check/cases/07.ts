/**
 * @file 07 提醒页面与提示条的界面用例。
 *
 * 覆盖需求第 6 节检查清单里能在前端验证的条目：弹窗页五条关闭路径、自动收起按
 * 「弹出时长」、预提醒页倒计时与 `{remaining}` 同步、稍后与取消后的提示条、
 * 角落卡同一时间只显示一张、缩略条打开视频弹窗、提示条两个驻留时限。
 */
import type { CaseContext } from '../lib.ts';

/** 用例定义，字段由 cases.ts 的 `run` 形态约定。 */
interface Case {
  /** 用例名，日志里会带上模块前缀。 */
  name: string;
  /** 用例体。 */
  run: (ctx: CaseContext) => Promise<void>;
}

/**
 * 通过任务栏「页面预览」打开一种提醒页。
 *
 * @param ctx 用例上下文
 * @param act 菜单项动作名
 */
async function openPage(ctx: CaseContext, act: 'page-popup' | 'page-prelock'): Promise<void> {
  await ctx.click('#dock-preview');
  const item = `#dock-preview-menu [data-act="${act}"]`;
  await ctx.waitFor(item, 3000);
  await ctx.click(item);
  await ctx.waitFor('#ps-card', 3000);
}

/** 判断提醒页是否已收起。 */
async function pageClosed(ctx: CaseContext): Promise<boolean> {
  return !(await ctx.exists('#page-scene'));
}

/** 弹窗页卡片是否可见。 */
async function popupOpen(ctx: CaseContext): Promise<boolean> {
  return ctx.exists('#ps-card[data-variant="popup"]');
}

/** 改一条提醒的弹出时长，供自动收起用例使用。 */
async function setPopupHold(ctx: CaseContext, id: string, hold: number): Promise<void> {
  await ctx.page.eval(
    `(() => {
      const api = window.__jjMock;
      if (!api) throw new Error('Mock 调试接口未挂载');
      const reminder = api.state.reminders.find((item) => item.id === ${JSON.stringify(id)});
      if (!reminder) throw new Error('找不到提醒 ${id}');
      reminder.popupHold = ${hold};
      return true;
    })()`,
  );
}

/** 把 `mm:ss` 换算成秒。 */
function secondsOf(text: string): number {
  const matched = /^(\d{2}):(\d{2})$/.exec(text.trim());
  if (!matched) throw new Error(`倒计时格式不对：${text}`);
  return Number(matched[1]) * 60 + Number(matched[2]);
}

/** 按秒数拼出预提醒信息里的剩余时间文案，与 Mock 的 `fmtSpan()` 一致。 */
function spanOf(seconds: number): string {
  const minutes = Math.floor(seconds / 60);
  const rest = seconds % 60;
  if (!minutes) return `${rest} 秒`;
  return `${minutes} 分${rest ? ` ${rest} 秒` : '钟'}`;
}

const cases: Case[] = [
  {
    name: '弹窗页五条关闭路径',
    async run(ctx) {
      const closes = [
        {
          label: '返回设置',
          act: async () => ctx.click('#page-scene .ps-top [data-act="page-back"]'),
        },
        { label: '卡片叉', act: async () => ctx.click('#ps-card .ps-close') },
        { label: '点卡片外空白', act: async () => ctx.click('#page-scene') },
        { label: 'Esc', act: async () => ctx.steps([{ t: 'key', key: 'Escape' }]) },
      ];

      await openPage(ctx, 'page-popup');
      ctx.assert(await popupOpen(ctx), '弹窗页应当打开卡片');
      const tag = await ctx.text('#ps-tag');
      ctx.assert(tag.startsWith('弹窗页面 · '), `左上角标签应写明页面形态与位置，实际「${tag}」`);
      await ctx.click('#ps-card [data-act="page-back"]');
      ctx.assert(await pageClosed(ctx), '点「知道了」应关闭弹窗页');

      for (const item of closes) {
        await openPage(ctx, 'page-popup');
        ctx.assert(await popupOpen(ctx), `${item.label}：弹窗页应重新打开`);
        await item.act();
        ctx.assert(await pageClosed(ctx), `${item.label} 应关闭弹窗页`);
      }
    },
  },
  {
    name: '弹窗页自动收起按弹出时长',
    async run(ctx) {
      await setPopupHold(ctx, 'r2', 3);
      await openPage(ctx, 'page-popup');
      const hold = await ctx.text('#ps-hold');
      ctx.assert(/^\d 秒后自动收起$/.test(hold), `弹出时长 3 秒时应显示倒计时，实际「${hold}」`);
      await ctx.wait(3600);
      ctx.assert(await pageClosed(ctx), '倒计时归零后弹窗页应自动关闭');

      await setPopupHold(ctx, 'r2', 0);
      await openPage(ctx, 'page-popup');
      const forever = await ctx.text('#ps-hold');
      ctx.assert(forever === '不自动收起', `弹出时长 0 时应显示「不自动收起」，实际「${forever}」`);
      await ctx.wait(1300);
      ctx.assert(await popupOpen(ctx), '选了「不自动收起」时页面应一直留着');
    },
  },
  {
    name: '预提醒页倒计时与剩余时间同步',
    async run(ctx) {
      await openPage(ctx, 'page-prelock');
      const chips = await ctx.count('#ps-chips .ps-chip');
      ctx.assert(chips === 5, `稍后选项应为 5 个，实际 ${chips} 个`);
      ctx.assert(await ctx.exists('#ps-card [data-act="pa-cancel"]'), '预提醒页应有「取消锁屏」');
      ctx.assert(await ctx.exists('#ps-card [data-act="pa-lock"]'), '预提醒页应有「现在锁屏」');

      const countText = await ctx.text('#ps-count-num');
      const seconds = secondsOf(countText);
      ctx.assert(seconds > 290 && seconds <= 300, `初始倒计时应接近 05:00，实际 ${countText}`);
      const body = await ctx.text('#ps-text');
      ctx.assert(
        body.includes(spanOf(seconds)),
        `预提醒信息里的剩余时间应与倒计时一致：倒计时 ${countText}，正文「${body}」`,
      );
    },
  },
  {
    name: '倒计时剩五秒转警示色并进入锁屏',
    async run(ctx) {
      await ctx.page.eval("window.__jjMock?.setAdvance('r1', 6)");
      await openPage(ctx, 'page-prelock');
      await ctx.wait(1600);
      const remaining = secondsOf(await ctx.text('#ps-count-num'));
      ctx.assert(remaining > 0 && remaining <= 5, `两秒后倒计时应进入最后五秒，实际剩 ${remaining} 秒`);
      const cls = await ctx.attr('#ps-count-num', 'class');
      ctx.assert((cls ?? '').includes('is-urgent'), `最后五秒应带警示色，实际 class「${cls ?? ''}」`);
      await ctx.wait(6000);
      ctx.assert(await pageClosed(ctx), '倒计时归零后应关闭页面');
      ctx.assert(await ctx.exists('#player'), '倒计时归零后应进入健康锁屏');
    },
  },
  {
    name: '稍后与取消留下的提示条',
    async run(ctx) {
      await openPage(ctx, 'page-prelock');
      await ctx.click('#ps-chips .ps-chip:nth-child(3)');
      ctx.assert(await pageClosed(ctx), '点稍后选项后页面应关闭');
      const snoozeTitle = await ctx.text('#toast-stack .toast strong');
      ctx.assert(snoozeTitle === '已稍后 5 分钟', `稍后提示条标题应为「已稍后 5 分钟」，实际「${snoozeTitle}」`);

      await openPage(ctx, 'page-prelock');
      await ctx.click('#ps-card [data-act="pa-cancel"]');
      ctx.assert(await pageClosed(ctx), '点「取消锁屏」后页面应关闭');
      const cancelTitle = await ctx.text('#toast-stack .toast:last-child strong');
      ctx.assert(
        cancelTitle === '本次锁屏已取消',
        `取消提示条标题应为「本次锁屏已取消」，实际「${cancelTitle}」`,
      );
    },
  },
  {
    name: '角落卡同一时间只显示一张',
    async run(ctx) {
      await ctx.page.eval("window.__jjMock?.showCornerCard('r1')");
      await ctx.waitFor('#corner .prealert', 3000);
      const prelockKind = await ctx.text('.pa-kind');
      ctx.assert(prelockKind === '锁屏预提醒', `r1 应显示锁屏预提醒卡，实际「${prelockKind}」`);

      await ctx.page.eval("window.__jjMock?.showCornerCard('r2')");
      await ctx.wait(200);
      const count = await ctx.count('#corner .prealert');
      ctx.assert(count === 1, `同一时间只应有一张角落卡，实际 ${count} 张`);
      const popupKind = await ctx.text('.pa-kind');
      ctx.assert(popupKind === '弹窗提醒', `r2 应显示弹窗提醒卡，实际「${popupKind}」`);
      ctx.assert(await ctx.exists('.pa-reel .pa-video'), '弹窗提醒卡上应出现视频缩略条');

      await ctx.click('.pa-close');
      ctx.assert(!(await ctx.exists('#corner .prealert')), '点关闭叉应收起角落卡');
      const title = await ctx.text('#toast-stack .toast strong');
      ctx.assert(title === '提示已关闭', `关闭角落卡应提示「提示已关闭」，实际「${title}」`);
    },
  },
  {
    name: '缩略条打开视频弹窗',
    async run(ctx) {
      await ctx.page.eval("window.__jjMock?.showCornerCard('r2')");
      await ctx.waitFor('.pa-reel .pa-video', 3000);
      await ctx.click('.pa-reel .pa-video');
      await ctx.waitFor('#video-modal', 3000);
      ctx.assert(await ctx.exists('#vm-card'), '点缩略条后应打开视频弹窗');
      ctx.assert(await ctx.exists('#vm-play'), '视频弹窗应有播放按钮');

      ctx.assert((await ctx.attr('#vm-card', 'data-max')) === 'false', '视频弹窗默认不是最大化');
      await ctx.click('[data-act="vm-max"]');
      ctx.assert((await ctx.attr('#vm-card', 'data-max')) === 'true', '点最大化后卡片应铺开');
      await ctx.click('[data-act="vm-max"]');
      ctx.assert((await ctx.attr('#vm-card', 'data-max')) === 'false', '再点应还原');

      await ctx.steps([{ t: 'key', key: 'Escape' }]);
      ctx.assert(!(await ctx.exists('#video-modal')), 'Esc 应关闭视频弹窗');
    },
  },
  {
    name: '提示条两个驻留时限',
    async run(ctx) {
      await ctx.page.eval("window.__jjMock?.toast({ title: '普通提示', body: '五秒后消失' })");
      await ctx.waitFor('#toast-stack .toast', 2000);
      ctx.assert((await ctx.count('#toast-stack .toast')) === 1, '应出现一条普通提示条');
      await ctx.wait(5600);
      ctx.assert((await ctx.count('#toast-stack .toast')) === 0, '普通提示条应在 5.2 秒后消失');

      await ctx.page.eval("window.__jjMock?.toast({ title: '常驻提示', body: '九秒后消失', sticky: true })");
      await ctx.waitFor('#toast-stack .toast', 2000);
      await ctx.wait(6000);
      ctx.assert((await ctx.count('#toast-stack .toast')) === 1, '常驻提示条 6 秒时仍应在');
      await ctx.wait(3400);
      ctx.assert((await ctx.count('#toast-stack .toast')) === 0, '常驻提示条应在 9 秒后消失');
    },
  },
  {
    name: '提示条叉立即关闭',
    async run(ctx) {
      await ctx.page.eval(
        "window.__jjMock?.toast({ title: '第一条' }); window.__jjMock?.toast({ title: '第二条' })",
      );
      await ctx.waitFor('#toast-stack .toast', 2000);
      ctx.assert((await ctx.count('#toast-stack .toast')) === 2, '应出现两条提示条');
      await ctx.click('#toast-stack .toast:first-child .icon-btn[data-act="toast-dismiss"]');
      await ctx.wait(120);
      ctx.assert((await ctx.count('#toast-stack .toast')) === 1, '点叉只应关掉那一条');
      ctx.assert((await ctx.text('#toast-stack .toast strong')) === '第二条', '剩下的应是第二条');
    },
  },
];

export default cases;
