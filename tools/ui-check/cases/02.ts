/**
 * @file 02 设置中心界面用例：页签、脏标记、保存/应用/取消、热键录入与稍后选项。
 *
 * 断言口径只来自页面可见状态与 Mock 状态：界面文字与按钮可用性必须由命令算好，
 * 用例不替界面做判断。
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

/** 读设置草稿里的单个取值。 */
function draftValue<T>(ctx: CaseContext, key: string): Promise<T> {
  return readState<T>(ctx, `mock.state.configDraft.${key}`);
}

/** 读已生效设置里的单个取值。 */
function appliedValue<T>(ctx: CaseContext, key: string): Promise<T> {
  return readState<T>(ctx, `mock.state.configApplied.${key}`);
}

/** 读上次保存设置里的单个取值。 */
function savedValue<T>(ctx: CaseContext, key: string): Promise<T> {
  return readState<T>(ctx, `mock.state.configSaved.${key}`);
}

/** 切到锁屏页签并等热量开关渲染。 */
async function openCueSwitch(ctx: CaseContext): Promise<void> {
  await ctx.click('#set-nav [data-tab="lock"]');
  await ctx.waitFor('[data-key="cueStart"]');
}

export default [
  {
    name: '默认页签为常规且五个分区齐全',
    async run(ctx: CaseContext): Promise<void> {
      await ctx.waitFor('#set-nav [data-tab="general"][aria-current="true"]');
      ctx.assert((await ctx.count('#set-scroll .panel')) === 5, '常规页应有 5 个分区');
      ctx.assert(await ctx.exists('#pause-status'), '缺少暂停状态文字');
    },
  },
  {
    name: '无改动时保存与应用双禁用',
    async run(ctx: CaseContext): Promise<void> {
      await ctx.waitFor('.set-actions [data-act="settings-save"]');
      ctx.assert((await ctx.attr('[data-act="settings-save"]', 'disabled')) !== null, '保存应禁用');
      ctx.assert((await ctx.attr('[data-act="settings-apply"]', 'disabled')) !== null, '应用应禁用');
      ctx.assert(!(await ctx.exists('#dirty')), '无改动时不该出现未保存提示');
    },
  },
  {
    name: '改开关后出现黄点且按钮可点',
    async run(ctx: CaseContext): Promise<void> {
      await openCueSwitch(ctx);
      await ctx.click('[data-key="cueStart"]');
      await ctx.waitFor('#dirty');
      ctx.assert((await draftValue<boolean>(ctx, 'cueStart')) === false, '草稿应已改为关闭');
      ctx.assert((await ctx.attr('[data-act="settings-save"]', 'disabled')) === null, '保存应可点');
    },
  },
  {
    name: '应用后黄点仍在且已生效值更新',
    async run(ctx: CaseContext): Promise<void> {
      await openCueSwitch(ctx);
      await ctx.click('[data-key="cueStart"]');
      await ctx.waitFor('#dirty');
      await ctx.click('[data-act="settings-apply"]');
      await ctx.wait(200);
      ctx.assert(await ctx.exists('#dirty'), '应用不该清掉未保存标记');
      ctx.assert((await appliedValue<boolean>(ctx, 'cueStart')) === false, '应用后已生效值应更新');
      ctx.assert((await savedValue<boolean>(ctx, 'cueStart')) === true, '应用不该改保存基线');
    },
  },
  {
    name: '取消回滚取值并清掉黄点',
    async run(ctx: CaseContext): Promise<void> {
      await openCueSwitch(ctx);
      await ctx.click('[data-key="cueStart"]');
      await ctx.waitFor('#dirty');
      await ctx.click('[data-act="settings-cancel"]');
      await ctx.wait(200);
      ctx.assert(!(await ctx.exists('#dirty')), '取消后不该再有未保存标记');
      ctx.assert((await draftValue<boolean>(ctx, 'cueStart')) === true, '取消后草稿应回到保存值');
      ctx.assert((await appliedValue<boolean>(ctx, 'cueStart')) === true, '取消后已生效值应回到保存值');
      ctx.assert((await ctx.attr('[data-act="settings-save"]', 'disabled')) !== null, '取消后保存应禁用');
    },
  },
  {
    name: '保存刷新基线并清掉黄点',
    async run(ctx: CaseContext): Promise<void> {
      await openCueSwitch(ctx);
      await ctx.click('[data-key="cueStart"]');
      await ctx.waitFor('#dirty');
      await ctx.click('[data-act="settings-save"]');
      await ctx.wait(200);
      ctx.assert(!(await ctx.exists('#dirty')), '保存后不该再有未保存标记');
      ctx.assert((await savedValue<boolean>(ctx, 'cueStart')) === false, '保存应更新基线');
      ctx.assert((await ctx.attr('[data-act="settings-apply"]', 'disabled')) !== null, '保存后应用应禁用');
    },
  },
  {
    name: '热键录入态可用 Esc 取消',
    async run(ctx: CaseContext): Promise<void> {
      await ctx.click('[data-act="hotkey"][data-key="lockHotkey"]');
      await ctx.waitFor('[data-act="hotkey"][data-key="lockHotkey"][data-capturing="true"]');
      await ctx.steps([{ t: 'key', key: 'Escape' }]);
      await ctx.wait(200);
      ctx.assert(
        (await ctx.attr('[data-act="hotkey"][data-key="lockHotkey"]', 'data-capturing')) === 'false',
        'Esc 后应退出录入态',
      );
    },
  },
  {
    name: '锁屏页的稍后选项增删与上限',
    async run(ctx: CaseContext): Promise<void> {
      await ctx.click('#set-nav [data-tab="lock"]');
      await ctx.waitFor('.set-actions');
      await ctx.wait(200);
      const before = await readState<number[]>(ctx, '[...mock.state.configDraft.snooze]');
      ctx.assert(before.length === 5, '默认应有 5 个稍后选项');
      await ctx.click('[data-act="snooze-add"]');
      await ctx.wait(200);
      ctx.assert((await draftValue<number[]>(ctx, 'snooze')).length === 6, '添加后应有 6 个选项');
      await ctx.click('[data-act="snooze-add"]');
      await ctx.wait(200);
      ctx.assert((await draftValue<number[]>(ctx, 'snooze')).length === 6, '上限 6 个，再点不应增加');
      await ctx.click('[data-act="snooze-del"][data-index="0"]');
      await ctx.wait(200);
      ctx.assert((await draftValue<number[]>(ctx, 'snooze')).length === 5, '删除后应剩 5 个');
    },
  },
  {
    name: '切换深色配色立即落到 body',
    async run(ctx: CaseContext): Promise<void> {
      await ctx.click('[data-act="value-press"][data-key="themeMode"][data-value="dark"]');
      await ctx.wait(300);
      const theme = await ctx.page.eval<string | null>('document.body.dataset.theme ?? null');
      ctx.assert(theme === 'dark', `body[data-theme] 应为 dark，实际 ${String(theme)}`);
      ctx.assert((await ctx.attr('[data-value="dark"]', 'aria-pressed')) === 'true', '深色分段应处于选中态');
    },
  },
  {
    name: '提示音试听不点亮未保存标记',
    async run(ctx: CaseContext): Promise<void> {
      await ctx.click('#set-nav [data-tab="lock"]');
      await ctx.waitFor('[data-act="cue-play"][data-kind="start"]');
      await ctx.click('[data-act="cue-play"][data-kind="start"]');
      await ctx.wait(200);
      ctx.assert((await draftValue<boolean>(ctx, 'cueStart')) === true, '试听不该改设置取值');
      ctx.assert(!(await ctx.exists('#dirty')), '试听不该点亮未保存标记');
    },
  },
  {
    name: '导入示例配置需确认并计入未保存',
    async run(ctx: CaseContext): Promise<void> {
      await ctx.click('#set-nav [data-tab="data"]');
      await ctx.waitFor('[data-act="cfg-import"]');
      await ctx.click('[data-act="cfg-import"]');
      await ctx.waitFor('#dlg-confirm');
      await ctx.click('[data-act="confirm-yes"]');
      await ctx.wait(300);
      ctx.assert((await draftValue<number>(ctx, 'duration')) === 25, '示例配置应把休息时长改成 25 分钟');
      ctx.assert(await ctx.exists('#dirty'), '导入后应出现未保存标记');
    },
  },
  {
    name: '导航底部可打开计划看板',
    async run(ctx: CaseContext): Promise<void> {
      await ctx.waitFor('#set-nav [data-win="board"]');
      await ctx.click('#set-nav [data-win="board"]');
      await ctx.waitFor('#win-board', 3000);
      ctx.assert(await ctx.exists('#win-board'), '点击计划看板入口后应显示看板窗口');
      ctx.assert((await ctx.attr('#win-board', 'aria-label')) === '计划任务看板', '看板窗口无障碍名称不符');
    },
  },
  {
    name: '暂停时段随自动暂停开关显隐',
    async run(ctx: CaseContext): Promise<void> {
      await ctx.waitFor('[data-key="pauseWindow"]');
      ctx.assert(!(await ctx.exists('[data-row="pause-window"]')), '开关关闭时不应显示暂停时段');
      await ctx.click('[data-key="pauseWindow"]');
      await ctx.waitFor('[data-row="pause-window"]', 3000);
      ctx.assert(await ctx.exists('[data-row="pause-window"] [data-key="pauseFrom"]'), '开启后应可编辑暂停起始时间');
      ctx.assert(await ctx.exists('[data-row="pause-window"] [data-key="pauseTo"]'), '开启后应可编辑暂停结束时间');
      await ctx.click('[data-key="pauseWindow"]');
      await ctx.wait(250);
      ctx.assert(!(await ctx.exists('[data-row="pause-window"]')), '开关再次关闭后应隐藏暂停时段');
    },
  },
];
