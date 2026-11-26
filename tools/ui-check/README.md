# UI 检查工具（tools/ui-check）

把 `docs/模块需求/_tools/shots/` 的 107 张截图配方与 `docs/模块需求/images/` 的
同名参考图对照，并执行 `cases/` 下的界面用例。本目录用 bun 直接运行，**不参与
`vue-tsc`**（根 `tsconfig.json` 只收 `src/**`），所以这里依赖 `Bun` 全局与
`docs/**/_tools/*.ts` 不会被类型检查。

## 本轮（2026-11-25）行为变更

以下变更已同步进用例与真机用例，回归前请知悉：

| 变更 | 断言位置 |
|---|---|
| 设置/看板/今日三窗最大化后铺满窗口（不再固定 1088/1180/760 宽） | 真机 W06 之外的窗口几何由界面用例与手动截图覆盖 |
| 锁屏铺满整屏（含系统任务栏），窗口位置为 `0,0` | `windows.ts` W06 |
| 锁屏底部整段休息进度条移除；只保留单视频进度条与底栏按钮 | `cases/08.ts`「锁屏底部整段进度条已移除」 |
| 拖动视频进度不再卸载舞台或从头播放，且真的跳转 `currentTime` | `cases/08.ts`「拖动视频进度不卸载画面且真的跳转」、`windows.ts` W16 |
| 托盘右键菜单移除「页面预览」子菜单与三个预览项 | `windows.ts` W14 |
| 全局热键「打开看板/今日任务」改为切换：一次显示、再次隐藏 | `windows.ts` W11 |
| 设置中心导航底部新增「计划看板」入口 | `cases/02.ts`「导航底部可打开计划看板」 |
| 配色（浅/深/跟随系统）同步到所有窗口 | `windows.ts` W15 |
| 「暂停时段」只在「按时段自动暂停」开启时显示并可编辑 | `cases/02.ts`「暂停时段随自动暂停开关显隐」 |
| 七个 todo 弹窗可点遮罩关闭，点内容不关闭，叉/取消/Esc 保持 | `cases/10.ts`「任务详情弹窗点遮罩关闭、点内容不关闭」 |
| 看板分组拖动支持行内换序、跨行插入、不替换目标行 | `cases/09.ts`「拖动分组支持行内换序、跨行插入且不替换」 |
| 任务行统一为 `TaskRow.vue`（看板/今日/锁屏共用）；DOM 与 data 钩子不变 | 由既有 08/09/10 用例与截图回归覆盖 |

## 运行前提

1. 先在另一个终端启动 dev server，并保持运行：

   ```bash
   bun run dev            # 默认 http://localhost:1420
   ```

2. 页面就绪的判据是联调台出现（`[data-stage="dev"]`，最多等 10 秒）。浏览器里
   渲染的是 `src/dev/DevStage.vue`：三个主窗口叠在同一个舞台上，没有任务栏。
   应用外壳尚未挂载时脚本会超时并打印实际错误，而不是给出误导性的低分。

3. 浏览器来自 `docs/模块需求/_tools/cdp.ts` 的候选路径：本机需要 Chrome 或
   Edge，二者存在其一即可。每次运行都会用临时用户目录，不影响你正在用的浏览器。

## 任务栏与托盘相关配方

自绘任务栏、页面内托盘菜单、退出卡片已移除，入口改由系统托盘与全局快捷键承担。
旧配方里的任务栏操作由 `tools/ui-check/shim.ts` 换成等价原生命令（点看板入口 =
`open-window`，右键托盘 = 跳过，点暂停胶囊 = `scheduler_resume`，点最大化 =
`window_toggle_maximize`）。以任务栏本身入镜的配方登记为作废，改由真机用例覆盖：

- 模块 `01` 的全部配方
- `00/shell`、`06/paused-dock`

## 真机用例（ui:windows）

七个窗口是真实的 Tauri 窗口，浏览器里验证不了。真机用例连 WebView2 调试端口：

```bash
# 终端 A
WEBVIEW2_USER_DATA_FOLDER=C:/Users/n0tf0/.omp/tmp/jj-windows/uidir \
WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9223 \
bun run tauri dev

# 终端 B
bun run ui:windows            # 17 条：窗口开关、托盘、热键切换、暂停、唤醒、
                              # 共享数据版本、提示条、锁屏整屏/视频拖动、配色同步
```

调试端口不是 9223 时用 `--port` 覆盖（直接跑脚本时用同一个参数）：

```bash
bun run ui:windows -- --port 9224
```

前端 dev server 端口不是 1420 时用 `--url` 覆盖：

```bash
bun run dev --port 1421
bun run ui:regress --only 00 --url http://localhost:1421
```

## 命令

```bash
bun run ui:regress                 # 跑全部 107 张
bun run ui:regress --only 00       # 只跑模块 00；可写 --only 00,07 或多次 --only
bun run ui:cases                   # 跑全部用例
bun run ui:cases --only 03         # 只跑 cases/03.ts
```

视口统一为 1440 × 900、清晰度 1；`openPage` 已附带
`prefers-reduced-motion: reduce`，截图前再等 300 毫秒，减少动画抖动。

## 截图回归的判定

- 截图写到 `tools/ui-check/out/<NN>-<短名>.png`（目录已生成，可随时删除）。
- 相似度：两张 PNG 各自缩到 32 × 32 灰度后算平均绝对差，返回 0–1。
- `baseline.json` 不存在时：记录本次分数，打印「已记录 N 张基线」，全部 PASS。
- `baseline.json` 存在时：分数低于 `基线 - 0.03` 或绝对值低于 `0.85` 记 FAIL；
  `accepted-deltas.md` 里登记过的 `NN/短名` 降为 WARN。
- 有新配方时自动补充基线并提示「已补充 N 张新基线」。
- 有 FAIL 时退出码为 1，方便 CI 与收口检查。

`baseline.json` 是机器文件，请整体提交；`out/` 只是本次产物，不要提交。

### 与参考图的预期差异

Element Plus 替换原生控件后，下列差异属于已声明范围（见计划 3.4.3），出现时在
`accepted-deltas.md` 里逐条登记理由，不要直接放宽阈值：

- 设置页与弹窗的控件高度、圆角、字体略不同；
- 弹窗遮罩层的背景色略深；
- 参考图按 dpr 2 截取，本工具按 dpr 1 截取，缩放后像素级抗锯齿差异。

## 配方的执行规则

- 通用前置：先点 `[data-tab="reminders"]`（实现默认页签是「常规」，原型默认停在
  提醒管理），再执行配方步骤。
- 执行 `click` / `rclick` / `dblclick` / `hover` / `fill` / `focus` / `key` /
  `scroll` / `wait` / `crop`；`marks` 一律跳过（回归不画编号圆号）。
- `js` 步骤必须查 `overrides.ts`：
  - 原型内部函数与全局状态换成 `window.__jjMock` 的调试接口；
  - 纯装饰（给圆号让位、取消全选底色）登记为空操作；
  - 未登记或条数对不上时直接报错，避免配方新增脚本被静默跳过。
- 新增/修改配方后的处理顺序：先在 `overrides.ts` 补登记 → 跑 `--only NN` →
  确认相似度 → 必要时更新 `baseline.json`。

## 用例写法

`cases/` 目录可选；不存在或为空时 `ui:cases` 输出「共 0 条用例」并以 0 退出。
每个文件（如 `cases/03.ts`）可以导出：

```ts
// 单条用例，自己操作页面
export default {
  name: '新增锁屏提醒',
  async run(ctx) {
    await ctx.click('[data-act="rem-add"][data-kind="lock"]');
    ctx.assert((await ctx.count('#rem-list .rem-item')) === 6, '提醒条数应为 6');
  },
};

// 或按配方步骤执行
export default {
  name: '打开提醒管理',
  steps: [
    { t: 'click', sel: '[data-tab="reminders"]' },
    { t: 'wait', ms: 200 },
    { t: 'crop', sel: '#rem-list' },
  ],
};
```

也可以导出数组，或 `{ cases: [...] }`。`ctx` 是页面会话（`UiSession`）加用例键：

- 导航与等待：`goto(url)`、`waitFor(sel)`、`wait(ms)`
- 操作：`click`、`rclick`、`dblclick`、`hover`、`fill`、`focus`、`key`、
  `scroll`、`page.eval(js)`
- 断言：`assert(cond, message)`、`exists(sel)`、`count(sel)`、`text(sel)`、
  `attr(sel, name)`
- 截图与比较：`crop(sel, pad?)`、`shot(path, clip?)`、`similarity(a, b)`
- 批量步骤：`ctx.steps([...])`

用例的登录、页签切换等共享前置由各文件自己完成；跨模块链路用例放在
`cases/flows.ts`，`--only` 过滤时按文件名前两位匹配（`flows` 只在全量运行时执行）。
