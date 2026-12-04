/**
 * 09 计划任务看板的界面用例。
 *
 * 覆盖：分组单行排列、折叠、Markdown 同步、调宽夹取、Tab 带子树调层级、
 * 导入覆盖/追加、导出文本首行、分组拖动换序、任务跨分组拖动。
 * 每条用例使用独立页面，改动互不影响。
 */
import type { CaseContext } from '../lib.ts';

/** 单条用例的形状。 */
interface Case {
  /** 用例名。 */
  name: string;
  /** 执行函数。 */
  run: (ctx: CaseContext) => Promise<void>;
}

/**
 * 打开计划看板并等分组渲染完成。
 *
 * @param ctx 用例上下文
 */
async function openBoard(ctx: CaseContext): Promise<void> {
  await ctx.click('#dock-board');
  await ctx.waitFor('#lanes article.lane');
}

/**
 * 读取某个分组当前的网格列号（1 起）。
 *
 * @param ctx 用例上下文
 * @param laneId 分组 id
 * @returns `grid-column` 的数字文本，例如 `"1"`
 */
async function laneColumn(ctx: CaseContext, laneId: string): Promise<string> {
  return ctx.page.eval<string>(
    `document.querySelector('[data-lane="${laneId}"]').style.gridColumn`,
  );
}

/**
 * 读取某个任务的层级属性。
 *
 * @param ctx 用例上下文
 * @param taskId 任务 id
 * @returns `data-level` 的文本
 */
async function taskLevel(ctx: CaseContext, taskId: string): Promise<string | null> {
  return ctx.attr(`.task[data-task="${taskId}"]`, 'data-level');
}

/**
 * 在聚焦的任务行上派发一次 Tab 按键；Shift 为反向。
 *
 * 用例上下文里的 `key` 字段被子用例名占用，这里直接向 `document.activeElement` 派发事件。
 *
 * @param ctx 用例上下文
 * @param shift 是否按住 Shift（升级）
 */
async function pressTab(ctx: CaseContext, shift = false): Promise<void> {
  await ctx.page.eval(`(() => {
    const el = document.activeElement;
    el.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', shiftKey: ${shift}, bubbles: true, cancelable: true }));
    return true;
  })()`);
  await ctx.wait(150);
}

/**
 * 模拟一次右边缘拖动：按下手柄、移动 `delta` 像素、松开。
 *
 * @param ctx 用例上下文
 * @param delta 水平位移（正数变宽）
 */
async function dragResize(ctx: CaseContext, delta: number): Promise<void> {
  await ctx.page.eval(`(() => {
    const handle = document.querySelector('[data-lane-resize="l1"]');
    const rect = handle.getBoundingClientRect();
    const x = rect.left + 4;
    const y = rect.top + 20;
    handle.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, clientX: x, clientY: y, pointerId: 1 }));
    window.dispatchEvent(new PointerEvent('pointermove', { clientX: x + ${delta}, clientY: y, pointerId: 1 }));
    window.dispatchEvent(new PointerEvent('pointerup', { clientX: x + ${delta}, clientY: y, pointerId: 1 }));
    return true;
  })()`);
  await ctx.wait(120);
}

/**
 * 点分组头的删除按钮并确认。
 *
 * @param ctx 用例上下文
 * @param laneId 分组 id
 */
async function deleteLane(ctx: CaseContext, laneId: string): Promise<void> {
  await ctx.click(`[data-act="lane-del"][data-lane="${laneId}"]`);
  await ctx.waitFor('#dlg-confirm');
  await ctx.click('#c-yes');
  await ctx.wait(120);
}

const board: Case[] = [
  {
    name: '分组固定单行排列',
    async run(ctx) {
      await openBoard(ctx);
      await ctx.assert((await ctx.count('#lanes article.lane')) === 4, '初始应有 4 个分组');
      await ctx.assert((await ctx.count('[data-act="board-lines"]')) === 0, '工具栏不再有行数切换');
      await ctx.assert((await laneColumn(ctx, 'l1')) === '1', 'l1 在第 1 列');
      await ctx.assert((await laneColumn(ctx, 'l2')) === '2', 'l2 在第 2 列');
      await ctx.assert((await laneColumn(ctx, 'l3')) === '3', 'l3 在第 3 列');
      await ctx.assert((await laneColumn(ctx, 'l4')) === '4', 'l4 在第 4 列');
      const overflow = await ctx.page.eval<boolean>(`(() => {
        const lanes = document.querySelector('#lanes');
        return lanes.scrollWidth >= lanes.clientWidth;
      })()`);
      await ctx.assert(overflow, '单行放不下时分组网格可横向滚动');
    },
  },
  {
    name: '分组可以折叠与展开',
    async run(ctx) {
      await openBoard(ctx);
      await ctx.assert((await ctx.attr('.lane[data-lane="l1"]', 'data-folded')) === 'false', '初始未折叠');
      await ctx.click('[data-act="lane-fold"][data-lane="l1"]');
      await ctx.wait(100);
      await ctx.assert((await ctx.attr('.lane[data-lane="l1"]', 'data-folded')) === 'true', '点击后折叠');
      await ctx.click('[data-act="lane-fold"][data-lane="l1"]');
      await ctx.wait(100);
      await ctx.assert((await ctx.attr('.lane[data-lane="l1"]', 'data-folded')) === 'false', '再次点击展开');
    },
  },
  {
    name: '切换 Markdown 后边打边同步任务卡',
    async run(ctx) {
      await openBoard(ctx);
      await ctx.click('[data-act="lane-mode"][data-lane="l1"]');
      await ctx.waitFor('textarea[data-lane-md="l1"]');
      await ctx.fill('textarea[data-lane-md="l1"]', '- [ ] 写周报\n  - [x] 收集数据');
      await ctx.wait(200);
      await ctx.click('[data-act="lane-mode"][data-lane="l1"]');
      await ctx.wait(150);
      const titles = await ctx.page.eval<string[]>(
        `Array.from(document.querySelectorAll('[data-lane="l1"] .task-title')).map((el) => el.textContent.trim())`,
      );
      await ctx.assert(titles[0] === '写周报', 'Markdown 第一行同步成任务标题');
      await ctx.assert(titles[1] === '收集数据', '缩进两格的行同步成子任务');
      await ctx.assert((await ctx.attr('.task[data-task="t2"]', 'data-level')) === '2', '子任务层级为 2');
      await ctx.assert((await ctx.text('[data-lane="l1"] .lane-count')) === '完成 1 / 2', '完成数按 Markdown 勾选重算');
    },
  },
  {
    name: '删除最后一个分组被拒绝',
    async run(ctx) {
      await openBoard(ctx);
      await deleteLane(ctx, 'l2');
      await deleteLane(ctx, 'l3');
      await deleteLane(ctx, 'l4');
      await ctx.assert((await ctx.count('#lanes article.lane')) === 1, '删到只剩一个分组');
      await deleteLane(ctx, 'l1');
      await ctx.assert((await ctx.count('#lanes article.lane')) === 1, '最后一个分组不会被删除');
    },
  },
  {
    name: '拖动右边缘调宽并夹在 240–600',
    async run(ctx) {
      await openBoard(ctx);
      await dragResize(ctx, 1000);
      await ctx.assert((await ctx.text('#lane-w-label')) === '600', '最大宽度夹到 600');
      await dragResize(ctx, -2000);
      await ctx.assert((await ctx.text('#lane-w-label')) === '240', '最小宽度夹到 240');
    },
  },
  {
    name: 'Tab 调整层级并带走整棵子树',
    async run(ctx) {
      await openBoard(ctx);
      await ctx.focus('.task[data-task="t1"]');
      await pressTab(ctx);
      await ctx.assert((await taskLevel(ctx, 't1')) === '2', '父任务降为第 2 级');
      await ctx.assert((await taskLevel(ctx, 't2')) === '3', '子任务跟着降到第 3 级');
      await ctx.assert((await taskLevel(ctx, 't4')) === '3', '整棵子树同步降级');

      await ctx.focus('.task[data-task="t1"]');
      await pressTab(ctx, true);
      await ctx.assert((await taskLevel(ctx, 't1')) === '1', 'Shift+Tab 回到第 1 级');
      await ctx.assert((await taskLevel(ctx, 't2')) === '2', '子任务回到第 2 级');
    },
  },
  {
    name: 'Markdown 导入支持追加与覆盖',
    async run(ctx) {
      await openBoard(ctx);
      await ctx.click('[data-act="board-import"]');
      await ctx.waitFor('#md-import-text');
      await ctx.fill('#md-import-text', '## 学习\n- [ ] 读书\n  - [x] 做笔记');
      await ctx.click('[data-act="md-mode"][data-mode="append"]');
      await ctx.wait(100);
      await ctx.click('[data-act="md-import-run"]');
      await ctx.wait(200);
      await ctx.assert((await ctx.count('#lanes article.lane')) === 5, '追加后多出一个分组');
      await ctx.assert((await ctx.text('#lanes article.lane:last-child .lane-title')) === '学习', '追加的分组名取自 ## 标题');

      await ctx.click('[data-act="board-import"]');
      await ctx.waitFor('#md-import-text');
      await ctx.fill('#md-import-text', '## 唯一分组\n- [ ] 只剩一条');
      await ctx.click('[data-act="md-mode"][data-mode="replace"]');
      await ctx.wait(100);
      await ctx.click('[data-act="md-import-run"]');
      await ctx.wait(200);
      await ctx.assert((await ctx.count('#lanes article.lane')) === 1, '覆盖后只剩导入的分组');
      await ctx.assert((await ctx.text('.lane-title')) === '唯一分组', '覆盖后的分组名正确');
    },
  },
  {
    name: '导出的 Markdown 首行是 # 计划任务',
    async run(ctx) {
      await openBoard(ctx);
      await ctx.click('[data-act="board-export"]');
      await ctx.waitFor('#export-text');
      const text = await ctx.page.eval<string>("document.querySelector('#export-text').value");
      await ctx.assert(text.startsWith('# 计划任务'), '首行是 # 计划任务');
      await ctx.assert(text.includes('## 今日重点'), '包含分组标题');
      await ctx.assert(text.includes('- [ ] 完成看板拖拽交互'), '包含未完成任务行');
    },
  },
  {
    name: '拖动分组在单行内换序且不替换',
    async run(ctx) {
      await openBoard(ctx);
      const order = () => ctx.page.eval<string>(
        "[...document.querySelectorAll('#lanes article.lane')].map((el) => el.dataset.lane).join(',')",
      );
      const laneMove = (id: string, index: number) => ctx.page.eval(`(async () => {
        const entry = performance.getEntriesByType('resource')
          .map((item) => item.name)
          .find((name) => name.includes('/src/api/commands.ts'));
        const module = await import(entry ?? '/src/api/commands.ts');
        await module.callCommand('lane-move', { id: ${JSON.stringify(id)}, index: ${index} });
        return true;
      })()`);
      const before = await ctx.count('#lanes article.lane');
      await laneMove('l1', 1);
      await ctx.wait(200);
      ctx.assert((await order()).startsWith('l2,l1'), '右移一格后应为 l2,l1');
      await laneMove('l1', 9);
      await ctx.wait(200);
      ctx.assert((await order()).endsWith('l1'), '超出末尾下标时 l1 落到最后');
      ctx.assert((await ctx.attr('[data-lane="l1"]', 'data-lane')) === 'l1', '分组仍在看板上');
      ctx.assert((await laneColumn(ctx, 'l1')) === '4', 'l1 应落在第 4 列（单行）');
      ctx.assert((await ctx.count('#lanes article.lane')) === before, '拖动不应替换或丢失任何分组');
    },
  },
  {
    name: '拖动任务到其他分组指定位置并带走子树',
    async run(ctx) {
      await openBoard(ctx);
      const order = (lane: string) => ctx.page.eval<string>(
        `[...document.querySelectorAll('[data-lane="${lane}"] .task')].map((el) => el.dataset.task).join(',')`,
      );
      const levels = (lane: string) => ctx.page.eval<string[]>(
        `[...document.querySelectorAll('[data-lane="${lane}"] .task')].map((el) => el.dataset.level)`,
      );
      const taskMove = (fromLane: string, taskId: string, toLane: string, index: number) => ctx.page.eval(`(async () => {
        const entry = performance.getEntriesByType('resource')
          .map((item) => item.name)
          .find((name) => name.includes('/src/api/commands.ts'));
        const module = await import(entry ?? '/src/api/commands.ts');
        await module.callCommand('todo-move', {
          fromLane: ${JSON.stringify(fromLane)},
          taskId: ${JSON.stringify(taskId)},
          toLane: ${JSON.stringify(toLane)},
          index: ${index},
        });
        return true;
      })()`);

      const beforeTotal = await ctx.count('#lanes .task');
      await taskMove('l1', 't1', 'l3', 0);
      await ctx.wait(250);

      const l3 = await order('l3');
      ctx.assert(l3.startsWith('t1,'), `t1 成为 l3 第一条一级任务，实际 ${l3}`);
      ctx.assert(['t2', 't3', 't4'].every((id) => l3.includes(id)), `子树三条子任务全随迁，实际 ${l3}`);
      ctx.assert((await levels('l3')).join(',') === '1,2,2,2,1', '被移任务变一级、子任务随之平移');
      ctx.assert(l3.endsWith('t9'), `原一级任务 t9 仍在末尾，实际 ${l3}`);
      ctx.assert((await order('l1')) === 't5', 'l1 只剩 t5');
      ctx.assert((await ctx.text('.lane[data-lane="l1"] .lane-count')) === '完成 0 / 1', 'l1 完成数按剩余任务重算');
      ctx.assert((await ctx.text('.lane[data-lane="l3"] .lane-count')) === '完成 3 / 5', 'l3 完成数为 3 / 5（随迁的 t2、t3 与原有 t9 均已完成）');
      ctx.assert((await ctx.count('#lanes .task')) === beforeTotal, '移动前后任务总数不变');
    },
  },
];

export default board;
