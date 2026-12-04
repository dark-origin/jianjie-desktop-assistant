/**
 * @file 04 内容库的界面用例：两个页签的独立搜索、锁屏角标与绑定、删除改绑、
 * 演示导入与试播。
 *
 * 断言以页面可见状态为主，需要确认全局绑定时再读 `window.__jjMock.state`。
 * 每条用例使用独立页面，基准数据都是 v1–v5 与 b1–b5，其中 v1 是默认锁屏视频。
 */
import type { CaseContext } from '../lib.ts';

/** 单条用例的形状。 */
interface Case {
  /** 用例名。 */
  name: string;
  /** 执行函数。 */
  run: (ctx: CaseContext) => Promise<void>;
}

/** 切换到视频管理页签并等卡片出现。 */
async function openVideo(ctx: CaseContext): Promise<void> {
  await ctx.waitFor('#set-nav');
  await ctx.click('[data-act="settings-tab"][data-tab="video"]');
  await ctx.waitFor('#lib-grid .cc');
  await ctx.wait(120);
}

/** 切换到背景管理页签并等卡片出现。 */
async function openImage(ctx: CaseContext): Promise<void> {
  await ctx.waitFor('#set-nav');
  await ctx.click('[data-act="settings-tab"][data-tab="image"]');
  await ctx.waitFor('#lib-grid .cc');
  await ctx.wait(120);
}

/** 点详情里的垃圾桶并确认删除。 */
async function deleteSelected(ctx: CaseContext): Promise<void> {
  await ctx.click('[data-act="lib-delete"]');
  await ctx.waitFor('#dlg-confirm[open]');
  await ctx.click('#dlg-confirm [data-act="confirm-yes"]');
  await ctx.wait(220);
}

/** 读内容库状态里的默认视频 id。 */
async function defaultVideoId(ctx: CaseContext): Promise<string | null> {
  return ctx.page.eval<string | null>(
    `(() => {
      const mock = window.__jjMock;
      return mock ? mock.state.library.defaultVideoId : null;
    })()`,
  );
}

/** 读已生效设置里的默认视频 id，确认绑定同步到设置。 */
async function appliedVideoId(ctx: CaseContext): Promise<string> {
  return ctx.page.eval<string>(
    `(() => {
      const mock = window.__jjMock;
      return mock ? mock.state.configApplied.videoId : '';
    })()`,
  );
}

/** 用例列表。 */
const cases: Case[] = [
  {
    name: '视频页签显示五条内容且默认视频带锁屏角标',
    async run(ctx: CaseContext): Promise<void> {
      await openVideo(ctx);
      ctx.assert((await ctx.count('#lib-grid .cc')) === 5, '视频页应显示 5 张卡片');
      ctx.assert((await ctx.text('#lib-count')) === '5 条内容', '条数应为「5 条内容」');
      ctx.assert(await ctx.exists('#lib-grid .cc[data-id="v1"] .cc-badge'), 'v1 应带锁屏角标');
      ctx.assert((await ctx.count('.cc-badge')) === 1, '锁屏角标只应出现一次');
      ctx.assert(
        (await ctx.text('#lib-groups')).includes('工位肩颈拉伸'),
        '说明行应写出当前锁屏视频名称',
      );
    },
  },
  {
    name: '切换页签清空搜索并换成第一条背景图',
    async run(ctx: CaseContext): Promise<void> {
      await openVideo(ctx);
      await ctx.fill('#lib-search', '拉伸');
      await ctx.wait(160);
      ctx.assert((await ctx.count('#lib-grid .cc')) === 1, '视频搜索「拉伸」应剩 1 条');
      await openImage(ctx);
      const imageQuery = await ctx.page.eval<string>(`document.querySelector('#lib-search').value`);
      ctx.assert(imageQuery === '', '切到背景页后搜索框应清空');
      ctx.assert((await ctx.count('#lib-grid .cc')) === 5, '背景页应显示完整 5 条');
      ctx.assert(
        (await ctx.attr('#lib-grid .cc', 'data-id')) === 'b1',
        '切页签后详情应回到背景页第一条',
      );
      ctx.assert(
        (await ctx.attr('#lib-detail [data-act="lib-preview"]', 'data-id')) === 'b1',
        '详情区应显示第一条背景图',
      );
    },
  },
  {
    name: '搜索无结果时显示空态与 0 条内容',
    async run(ctx: CaseContext): Promise<void> {
      await openImage(ctx);
      await ctx.fill('#lib-search', 'zzz');
      await ctx.wait(160);
      ctx.assert((await ctx.count('#lib-grid .cc')) === 0, '无匹配时不应有卡片');
      ctx.assert(await ctx.exists('#lib-grid .lib-empty'), '应出现空态说明');
      ctx.assert((await ctx.text('#lib-count')) === '0 条内容', '条数应变成 0');
      ctx.assert(await ctx.exists('#lib-detail'), '详情区仍在');
    },
  },
  {
    name: '设为锁屏视频后角标与说明行一起转移',
    async run(ctx: CaseContext): Promise<void> {
      await openVideo(ctx);
      await ctx.click('[data-act="lib-select"][data-id="v2"]');
      await ctx.wait(120);
      await ctx.click('[data-act="lib-bind"]');
      await ctx.wait(220);
      ctx.assert(await ctx.exists('#lib-grid .cc[data-id="v2"] .cc-badge'), 'v2 应出现锁屏角标');
      ctx.assert(!(await ctx.exists('#lib-grid .cc[data-id="v1"] .cc-badge')), 'v1 角标应消失');
      ctx.assert(
        (await ctx.text('#lib-groups')).includes('久坐信号自查'),
        '说明行应换成新锁屏视频',
      );
      ctx.assert((await defaultVideoId(ctx)) === 'v2', '默认视频应改为 v2');
      ctx.assert((await appliedVideoId(ctx)) === 'v2', '已生效设置里的 videoId 也应同步');
      ctx.assert(await ctx.exists('#toast-stack'), '绑定后应有提示条');
    },
  },
  {
    name: '已绑定视频的按钮禁用并显示已用于锁屏',
    async run(ctx: CaseContext): Promise<void> {
      await openVideo(ctx);
      const disabled = await ctx.page.eval<boolean>(
        `(() => {
          const button = document.querySelector('#lib-detail .detail-actions button[disabled]');
          return Boolean(button && button.textContent.includes('已用于锁屏'));
        })()`,
      );
      ctx.assert(disabled, '当前锁屏视频的绑定按钮应禁用并写「已用于锁屏」');
      ctx.assert(!(await ctx.exists('#lib-detail [data-act="lib-bind"]')), '已绑定时不该再有可点按钮');
    },
  },
  {
    name: '删除当前锁屏视频后改绑剩余第一条',
    async run(ctx: CaseContext): Promise<void> {
      await openVideo(ctx);
      await deleteSelected(ctx);
      ctx.assert(!(await ctx.exists('#lib-grid .cc[data-id="v1"]')), 'v1 应已删除');
      ctx.assert((await ctx.count('#lib-grid .cc')) === 4, '删除后应剩 4 条');
      ctx.assert(await ctx.exists('#lib-grid .cc[data-id="v2"] .cc-badge'), 'v2 应接替锁屏角标');
      ctx.assert((await defaultVideoId(ctx)) === 'v2', '默认视频应自动改成 v2');
      ctx.assert(
        (await ctx.text('#lib-groups')).includes('久坐信号自查'),
        '说明行应显示新默认视频',
      );
    },
  },
  {
    name: '删除全部视频后说明行显示未指定',
    async run(ctx: CaseContext): Promise<void> {
      await openVideo(ctx);
      for (let index = 0; index < 5; index += 1) {
        await deleteSelected(ctx);
      }
      ctx.assert((await ctx.count('#lib-grid .cc')) === 0, '视频应全部删除');
      ctx.assert((await ctx.text('#lib-count')) === '0 条内容', '条数应变 0');
      ctx.assert(
        (await ctx.text('#lib-groups')).includes('未指定'),
        '说明行应写「未指定」',
      );
      ctx.assert((await defaultVideoId(ctx)) === null, '默认视频应为 null');
      ctx.assert((await appliedVideoId(ctx)) === '', '设置里的 videoId 应清空');
    },
  },
  {
    name: '演示导入让条数加一并自动选中新内容',
    async run(ctx: CaseContext): Promise<void> {
      await openVideo(ctx);
      await ctx.click('[data-act="lib-import"]');
      await ctx.waitFor('[data-act="lib-import-done"]', 3000);
      await ctx.click('[data-act="lib-import-done"]');
      await ctx.wait(260);
      ctx.assert((await ctx.count('#lib-grid .cc')) === 6, '导入后应有 6 条内容');
      ctx.assert((await ctx.text('#lib-count')) === '6 条内容', '条数应变为 6');
      const firstTitle = await ctx.text('#lib-grid .cc:first-child .cc-title');
      ctx.assert(firstTitle === '新导入的视频', `第一条应为新导入的视频，实际「${firstTitle}」`);
      const selected = await ctx.attr('#lib-grid .cc', 'aria-selected');
      ctx.assert(selected === 'true', '新导入的内容应自动选中');
      ctx.assert(
        (await ctx.text('#lib-detail .detail-title')) === '新导入的视频',
        '详情区应显示新导入的视频',
      );
    },
  },
  {
    name: '试播以预览模式打开锁屏并带上内容参数',
    async run(ctx: CaseContext): Promise<void> {
      await openVideo(ctx);
      await ctx.click('[data-act="lib-select"][data-id="v2"]');
      await ctx.wait(120);
      await ctx.click('#lib-detail [data-act="lib-preview"]');
      await ctx.waitFor('#p-preview', 3000);
      ctx.assert(await ctx.exists('#p-preview'), '应出现预览模式标记');
      const state = await ctx.page.eval<{ open: boolean; preview: boolean; title: string }>(
        `(() => {
          const mock = window.__jjMock;
          const player = mock ? mock.state.player : null;
          return player
            ? { open: player.open, preview: player.preview, title: player.title }
            : { open: false, preview: false, title: '' };
        })()`,
      );
      ctx.assert(state.open && state.preview, '播放器应以 preview:true 打开');
      ctx.assert(state.title === '久坐信号自查', `播放器标题应为 v2，实际「${state.title}」`);
      ctx.assert((await ctx.text('#p-exit')) === '退出预览', '退出按钮应写「退出预览」');
    },
  },
  {
    name: '改标题即时生效且不点亮未保存标记',
    async run(ctx: CaseContext): Promise<void> {
      await openVideo(ctx);
      await ctx.fill('#d-title', '拉伸改良版');
      await ctx.wait(220);
      ctx.assert(
        (await ctx.text('#lib-grid .cc[data-id="v1"] .cc-title')) === '拉伸改良版',
        '卡片标题应即时更新',
      );
      ctx.assert(!(await ctx.exists('#dirty')), '内容库改动不应点亮未保存标记');
      await ctx.click('[data-act="settings-tab"][data-tab="general"]');
      await ctx.wait(120);
      await ctx.click('[data-act="settings-tab"][data-tab="video"]');
      await ctx.wait(200);
      ctx.assert(
        (await ctx.text('#lib-grid .cc[data-id="v1"] .cc-title')) === '拉伸改良版',
        '重新进入页签后标题应保留',
      );
    },
  },
  {
    name: '删除背景图的确认文案按类型换说法',
    async run(ctx: CaseContext): Promise<void> {
      await openImage(ctx);
      await ctx.click('[data-act="lib-select"][data-id="b2"]');
      await ctx.wait(120);
      await ctx.click('[data-act="lib-delete"]');
      await ctx.waitFor('#dlg-confirm[open]');
      ctx.assert((await ctx.text('#dlg-confirm #c-title')) === '删除背景图', '确认框标题应为「删除背景图」');
      ctx.assert(
        (await ctx.text('#dlg-confirm #c-body')).includes('其他背景图'),
        '背景图删除文案应说明改用其他背景图',
      );
      await ctx.click('#dlg-confirm [data-act="confirm-no"]');
      await ctx.wait(120);
      ctx.assert(await ctx.exists('#lib-grid .cc[data-id="b2"]'), '取消后 b2 应保留');
    },
  },
];

export default cases;
