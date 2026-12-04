# 简颉桌面助手 · 模块需求文档拆分计划

> 总任务点：49　｜　日期：2026-11-25　｜　slug：`jianjie-module-requirement-docs`

## 1. 功能概述

### 1.1 目标

把「简颉桌面助手」交互原型的界面和功能拆成 10 个模块。每个模块写一份图文需求文档，另写一份总览，共 11 份 Markdown。读者是不写代码的人。文字用白话，图用流程图和时序图，截图来自真实运行的原型。

### 1.2 范围

包含：11 份文档、约 100 张截图、4 个零依赖小工具、11 个截图配方文件。
不包含（仅此一行）：不改原型 `index.html`，不生成 React 代码，不改《功能设计方案.md》和《前端设计文档.md》。

### 1.3 技术约束

- 环境：Windows，bun 1.4.4。已核实 `Bun.pathToFileURL` 和 `bun check` 可用。仓库没有 `package.json`，本次也不新增。
- 浏览器：`C:\Program Files\Google\Chrome\Application\chrome.exe`。备选 `C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe`。两个路径都已确认存在。工具用无界面模式，并使用独立的临时用户目录，不碰用户正在用的浏览器。
- 截图：视口 1440×900，清晰度 2 倍，PNG。默认裁剪到相关元素，只有展示全屏关系时才截整个视口。
- 图表：mermaid，只用 `flowchart` 和 `sequenceDiagram` 两种。本机已装 VS Code，预览可直接出图。
- 依赖：仓库不新增依赖。mermaid 只装在临时目录，用来校验图表。
- 临时文件：统一放 `C:\Users\n0tf0\.omp\tmp\jj-docs-*\`，收尾删除。
- Git：全程不执行 `git add` 和 `git commit`。提交由用户完成。

### 1.4 用户已确认的决定（2026-11-25）

1. 范围：只做需求文档。原型不改，不生成 React 代码。
2. 拆分：10 个模块加 1 份总览，清单见 3.11。
3. 形式：只要 Markdown（mermaid 加 PNG），放在 `D:/Project/jianjie-desktop-assistant/docs/模块需求/`。

技术栈冲突的处理：交接单写 React，旧文档写 MyGo（Go）。本次只产出文档，文档不绑定任何技术。冲突写进最终报告，留到实现阶段再定。

## 2. 调研来源

| 来源 | 位置 | 关键发现 |
|------|------|----------|
| 原型 | `C:\Users\n0tf0\AppData\Roaming\Open Design\namespaces\release-stable-win\data\projects\e72eab1d-9493-4ab6-b3f1-f4ffe2752192\index.html` | 共 5223 行。CSS 在 7–861 行，界面在 862–1307 行，脚本在 1308–5221 行。最后修改于 2026-11-25 08:54，大小 271429 字节。全程只读。 |
| 历史版本 | 同目录 `.file-versions\` | 61 个历史版本，说明原型改动频繁。截图必须可以重新生成。 |
| 改稿批注 | 同目录 12 张 `drawing-*.png`、2 张 `screenshot-*.png` | 都是带红框的改稿批注，内容已并入当前原型。不作为需求来源。 |
| 旧需求文档 | `docs/功能设计方案.md`（504 行） | 写于 2026-11-19，技术方案是 MyGo。5.1 和 5.2 两节有提醒流程的文字描述。 |
| 旧设计文档 | `docs/前端设计文档.md`（800 行） | 沿用它的 P0–P7 页面编号。它已经用 mermaid 写图，本次照做。 |
| 工作区 | `D:/Project/jianjie-desktop-assistant` | 只有 `README.md`、两份旧文档和 `.workbuddy/`。`docs/` 目前是未跟踪状态。 |

旧文档和当前原型对不上的地方（已逐条对照代码）：

1. 设置中心页签：旧文档 8 个，原型 7 个（常规、提醒管理、锁屏、视频管理、背景管理、今日任务模板、数据）。热键和外观并入了常规。内容管理拆成了视频管理和背景管理。
2. 任务卡片：旧文档有优先级、截止日期、标签。原型卡片只显示标题和子任务进度，编辑弹窗只能改标题。
3. 任务拖动：旧文档写了任务拖动。原型只有分组拖动，任务层级只用 Tab 和 Shift+Tab 调整。
4. 「开启今天」区块：旧文档有，原型已删除，只剩代码残留。
5. 分组行数：旧文档 1 行或 2 行，原型是 1、2、3 行。原型还多了看板最大化、列宽拖动、导入 Markdown。
6. 提示音：原型新增了开始和结束两个提示音开关、试听、提醒音量。
7. 稍后提醒：旧文档是固定 5 档，原型可以增删改（1–120 分钟，最多 6 个）。
8. 提醒内容：原型拆成提醒标题、预提醒信息、提醒信息三段。提醒间隔和提前时间带单位。
9. 提醒调度：原型没有自动到点触发，只能手动预览。
10. 锁屏模式：原型设置里没有「应用内 / 系统 / 两者」选项。
11. 全局热键：原型有 4 组。真正生效的只有看板热键、今日任务热键，以及「退出方式为按热键」时的退出。

## 3. 方案

执行顺序：先定约定（3.1–3.10），再做工具（A 阶段），再并行写文档（B 阶段），最后收口（C 阶段）。

### 3.1 产物清单与目录

```text
D:/Project/jianjie-desktop-assistant/docs/模块需求/
  00-模块总览.md
  01-托盘任务栏与窗口.md
  02-设置中心.md
  03-提醒管理.md
  04-内容库.md
  05-今日任务模板.md
  06-提醒调度.md
  07-提醒页面与提示条.md
  08-健康锁屏.md
  09-计划任务看板.md
  10-今日任务.md
  images/                 截图，文件名为 NN-<英文短名>.png
  _tools/
    cdp.ts                浏览器助手
    capture.ts            截图执行器
    check.ts              文档结构检查
    diagrams.ts           图表校验
    shots/00.ts … 10.ts   每个模块的截图配方
```

文件归属规则：编号 NN 的文档、`images/NN-*.png`、`_tools/shots/NN.ts` 三样归同一个执笔人。别人不改。

### 3.2 截图怎么做

- 每张截图都从重新加载原型开始，按配方一步步操作，最后截一张。这样每张图互不污染。
- 模拟系统设置「减少动态效果」，让动画瞬间结束。截图里不会出现半截动画。
- 操作用原型自己的按钮和事件（点击、右键、输入、按键、悬停）。悬停用真实的鼠标移动，让「编辑」「删除」这类悬停才出现的按钮显形。
- 需要改数据才能拍到的画面（例如把倒计时缩短到 6 秒），用 `js` 步骤直接改原型内存里的数据，或调用原型已有的函数。每处必须写原因。文档里的图注要写明「原型里没有入口，这张图是直接调用原型已有代码得到的」。
- 编号标注：截图前在页面上叠一层临时标记。每个标记是一圈虚线框加一个绿色圆号。标记压在对应区域的左上角。圆号压不进去时放到区域内部左上角。弹窗打开时，标记要加进弹窗内部，否则会被弹窗盖住。
- 截图里除了键盘演示图，不保留焦点环和光标。
- 每张截图由执笔人逐张查看。画面不对就改配方重拍。
- 截图是交付物，放在 `images/`。不另建 `.screenshots/`。

### 3.3 工具一：`_tools/cdp.ts`

零依赖。负责启动浏览器、连接、执行脚本、截图、收尾。

```ts
export const PROTOTYPE: string;        // 原型 index.html 的绝对路径
export const PROTOTYPE_URL: string;    // Bun.pathToFileURL(PROTOTYPE).href
export const CHROME_CANDIDATES: string[];
export interface Box { x: number; y: number; width: number; height: number }
export interface Page {
  reload(): Promise<void>;              // 打开原型并等它加载完
  eval<T>(js: string): Promise<T>;      // 在页面里执行脚本，出错就抛异常
  rect(sel: string): Promise<Box>;      // 第一个可见匹配元素的位置，找不到就抛异常
  hover(sel: string): Promise<void>;    // 把鼠标移到元素中心
  shot(path: string, clip?: Box): Promise<void>;  // clip 单位是页面像素，省略表示整个视口
  close(): Promise<void>;               // 结束浏览器并删除临时用户目录
}
export async function openPage(opts?: { width?: number; height?: number; dpr?: number }): Promise<Page>;
// 默认 1440、900、2
```

实现要点：

1. 启动参数：`--headless=new --remote-debugging-port=0 --user-data-dir=<临时目录> --no-first-run --no-default-browser-check --disable-extensions --autoplay-policy=no-user-gesture-required --allow-file-access-from-files --force-color-profile=srgb about:blank`。`--user-data-dir` 必须带，否则会并进用户正在运行的浏览器。
2. 端口选 0，由浏览器自己挑空闲端口。轮询 `<临时目录>\DevToolsActivePort` 拿到端口，最多等 10 秒。
3. 用 `fetch` 读 `http://127.0.0.1:<端口>/json/list`，取 `about:blank` 那一页，连它的 WebSocket。
4. 连接后设置：`Emulation.setDeviceMetricsOverride`（宽、高、清晰度、mobile 为 false）和 `Emulation.setEmulatedMedia`（`prefers-reduced-motion` 为 `reduce`）。
5. `reload()` 等三个条件：地址等于 `PROTOTYPE_URL`，`document.readyState` 为 `complete`，标题包含「简颉」。再等所有图片加载完和字体就绪，上限 3 秒。
6. `eval` 用 `Runtime.evaluate`，带 `awaitPromise` 和 `returnByValue`。出现 `exceptionDetails` 就抛错。
7. `shot` 用 `Page.captureScreenshot`，格式 png，用 `Bun.write` 落盘。
8. 临时用户目录：`C:\Users\n0tf0\.omp\tmp\jj-docs-cdp\<进程号>-<随机数>\`。`close()` 负责结束进程并删除目录。删除失败时隔 100 毫秒重试，最多 5 次。仍失败就抛错，错误信息里带上完整路径。

### 3.4 工具二：`_tools/capture.ts` 与截图配方

`capture.ts` 导出配方用的类型和快捷函数，并带一个命令行入口。入口代码放在 `if (import.meta.main)` 里，被别人导入时不会执行。

```ts
export type Step =
  | { t: 'click'; sel: string }        // 点第一个可见且可用的匹配元素
  | { t: 'rclick'; sel: string }       // 在元素上触发右键菜单事件
  | { t: 'dblclick'; sel: string }
  | { t: 'hover'; sel: string }
  | { t: 'fill'; sel: string; text: string }   // 设值，再触发 input 和 change
  | { t: 'focus'; sel: string }
  | { t: 'key'; key: string; shift?: boolean } // 往当前聚焦元素派发 keydown
  | { t: 'scroll'; sel: string; y: number | 'bottom' }
  | { t: 'wait'; ms: number }          // 不超过 3000
  | { t: 'js'; code: string; why: string }     // 准备数据或调用原型函数，why 必填
  | { t: 'crop'; sel: string; pad?: number }   // 'viewport' 或逗号分隔的选择器，取并集，默认 pad 12
  | { t: 'marks'; list: Array<[sel: string, label: string]> };
export interface Shot { name: string; doc: string; viaScript?: boolean; steps: Step[] }
export function defineShots(moduleNo: string, shots: Shot[]): Shot[]
```

- `sel` 可以写逗号分隔的多个选择器，表示取所有可见匹配项的并集。
- 「可见」的判断：元素有尺寸，并且没有 `hidden` 属性，也没有 `display: none` 的祖先。
- 任何步骤找不到可见元素，立即报错并停止这一张。不允许悄悄跳过。
- `key` 在没有聚焦元素时直接点在 `body` 上无效，必须先用 `focus`。
- `viaScript` 为 true 表示这张图用了 `js` 步骤。命令行输出里会标出来。
- `marks` 的画法见 3.2。标记元素 `pointer-events` 为 none，层级取最大值。目标元素在打开的 `dialog` 里时，标记加进那个 `dialog`。

命令行：

```bash
bun docs/模块需求/_tools/capture.ts [NN ...] [--only 名字] [--out 目录] [--dpr 2] [--selftest]
```

- 不带编号：运行 `shots/` 里全部配方。带编号：只跑那几个模块。
- 输出到 `images/NN-<name>.png`。
- 每张输出一行：`OK 图片路径 说明`。失败输出 `FAIL 图片路径 原因`。
- 结束时输出汇总。有任何失败，退出码为 1。
- `--selftest`：不读配方，只重新加载原型并截一张整屏图到 `--out`。用来冒烟。

配方文件的写法示例：

```ts
import { defineShots } from '../capture.ts';
export default defineShots('01', [
  { name: 'tray-menu', doc: '托盘右键菜单', steps: [
    { t: 'rclick', sel: '#tray-btn' },
    { t: 'crop', sel: '#tray-menu,#tray-btn,#dock-clock', pad: 12 },
    { t: 'marks', list: [['#tm-pause-state', '1']] },
  ] },
]);
```

### 3.5 工具三：`_tools/check.ts`

零依赖，不启动浏览器。

```bash
bun docs/模块需求/_tools/check.ts [NN ...] [--dir 目录]
```

带编号时只查那几份文档，跳过第 1 条和第 8 条的全局部分。`--dir` 默认是 `_tools` 的上一级。每条问题输出一行 `文件:行号 问题`。全部通过时输出 `检查通过：11 份文档，N 张图，M 张流程图，K 张时序图`。有问题时退出码为 1。

检查项：

1. 11 份文档都存在，文件名与 3.1 完全一致。
2. 标题结构符合 3.7 和 3.8。二级标题的文字和顺序必须一致。
3. 图表数量达到下限。01–10 每份至少 2 张流程图、1 张时序图。06 至少 2 张时序图。00 至少 3 张流程图、2 张时序图。只允许这两种图。
4. 每个 mermaid 代码块的前一个非空行必须是 `**图 NN-k：标题**`。代码块后的第一个非空行必须以 `这张图讲的是：` 开头。图号在文件内连续且不重复。
5. 每个 mermaid 代码块：节点或参与者不超过 15 个。流程图里每条连线都带文字。代码块里不出现半角分号和井号。
6. 图片：每个图片链接都指向存在的文件。`images/` 里每个文件都被至少一份文档引用。文件名只用 ASCII。
7. 禁用词命中数为 0。查的是去掉 covers 注释以后的正文。禁用词表见 3.10。
8. 覆盖：原型里每个 `data-act` 的值，都出现在至少一份文档末尾的 `<!-- covers: … -->` 里。提取用两个规则：`data-act=["']([a-z0-9-]+)` 和 `act:\s*'([a-z0-9-]+)'`。没覆盖的逐个列出。
9. 内容下限。01–10：规则清单至少 8 行，检查清单至少 8 条，小词典至少 3 行。截图数量见第 3 条旁边的表。

截图下限：

| 文档 | 截图 | 流程图 | 时序图 |
|------|------|--------|--------|
| 00 | 4 | 3 | 2 |
| 01–05、07–10 | 5 | 2 | 1 |
| 06 | 2 | 2 | 2 |

### 3.6 工具四：`_tools/diagrams.ts`

用 mermaid 官方库把每张图真正解析并渲染一遍，同时导出 PNG 供评审人查看。

```bash
bun docs/模块需求/_tools/diagrams.ts --mermaid <mermaid.min.js 路径> [--out 目录] [--file 单个 md] [NN ...]
```

- `--out` 默认 `C:\Users\n0tf0\.omp\tmp\jj-docs-diagrams`。
- 流程：读出全部 mermaid 代码块。用 `openPage()` 开一个空白页。把 mermaid 脚本文本读进来，用 `eval` 执行。执行 `mermaid.initialize({ startOnLoad: false, securityLevel: 'loose', theme: 'default', fontFamily: 'Microsoft YaHei, sans-serif' })`。
- 每个代码块依次做两件事：`await mermaid.parse(代码)`，`await mermaid.render('jjd' + 序号, 代码)`。把得到的 svg 放进页面一个容器里，量出位置，`shot` 成 `NN-diagram-<序号>.png`，四周留 16 像素。
- 任何一个代码块出错，就记下文件、图题、错误原文。
- 输出一张表：`文件 | 图题 | 类型 | 结果`。有错误时退出码为 1。
- `--file` 只查一个 Markdown 文件。冒烟时用。

mermaid 的来源（主代理在 C.1 前执行一次）：

```bash
mkdir -p "C:/Users/n0tf0/.omp/tmp/jj-docs-mermaid" && cd "C:/Users/n0tf0/.omp/tmp/jj-docs-mermaid" \
  && echo '{"name":"jj-docs-mermaid","private":true}' > package.json && bun add mermaid@11
```

安装后用到的文件是 `node_modules\mermaid\dist\mermaid.min.js`。这个文件名来自 registry 的导出声明，没有实际下载核对过。执行时先 `ls` 确认。找不到就在 `node_modules\mermaid\dist\` 里找 `mermaid` 开头的整包脚本。

### 3.7 模块文档模板（01–10）

标题文字必须逐字一致。

```markdown
# NN 模块名

> 一句话：这个模块负责……。

## 1. 这个模块是做什么的
3 到 6 句白话。写清三件事：解决什么问题，谁在什么时候会用到，做完一件事后得到什么结果。

## 2. 界面长什么样
### 2.1 整体分区
**图 NN-1：标题**
![图 NN-1 标题](images/NN-xxx.png)
这张图讲的是：……
| 编号 | 区域 | 里面有什么 | 用来做什么 |

### 2.2 各个状态和弹窗
（每个状态或弹窗重复一次上面的写法。可以再加 2.3、2.4 分组。）

## 3. 怎么操作
### 3.1 主流程
（一张流程图，写法同上。后面跟一张表。）
| 步骤 | 用户做什么 | 软件做什么 | 用户看到什么 |

### 3.2 分支和例外
（一张流程图。后面用文字解释每条分支。可以再加 3.3、3.4 等分组。）

## 4. 背后怎么运转
（一张时序图。后面逐步解释。）

## 5. 细节规则
### 5.1 每个按钮和设置项
| 名字（界面上原文） | 在哪里 | 点了或改了会怎样 | 限制和提醒 |

### 5.2 规则清单
| 编号 | 规则 | 原型现状 |
（编号形如 R03-01。原型现状只填三个值之一：已实现、部分、未做。）

### 5.3 和别的模块怎么配合
| 对方模块 | 我给它什么 | 它给我什么 |
（对方模块名写成链接，例如 [03 提醒管理](03-提醒管理.md)。）

### 5.4 原型里还没做完整的地方
| 现象（原型里实际怎样） | 需求（应该怎样） |

## 6. 做完后怎么检查
- [ ] （至少 8 条，每条都能用眼睛或简单的操作验证。）

## 7. 小词典
| 词 | 意思 |

<!-- covers: 动作名, 动作名 -->
```

补充规则：

- 每张图都有三样东西：图题、图本身、紧跟的一段「这张图讲的是：」。这段话要解释图里每一条分支。
- 06 没有自己的界面。它的第 2 节三级标题可以自拟，内容写它牵涉到的三处界面。
- 5.1 里的名字照抄界面上的文字，不加改写。

### 3.8 总览文档模板（00）

```markdown
# 00 模块总览

## 1. 这个软件是做什么的
## 2. 一共有哪些模块
（一张表列出 10 个模块，加一张模块地图流程图。）
## 3. 界面清单
（表：界面 | 在哪里出现 | 属于哪个模块 | 配图。沿用旧文档的 P0–P7 编号。）
## 4. 模块之间怎么配合
（时序图：一次锁屏提醒从头到尾。时序图：保存设置之后发生了什么。流程图：一份今日清单在三处使用。）
## 5. 一天的使用过程
（按时间排列的表。每行写时间、用户在做什么、哪些模块参与。）
## 6. 原型现状
（表一：原型里已经有入口的功能。表二：有代码但没入口的。表三：完全没做的。表四：和旧文档对不上的地方，直接用第 2 节的 11 条。）
## 7. 怎么读这些文档
```

图和截图的写法与 3.7 相同。

### 3.9 写图规范

- 只用 `flowchart TD` 和 `sequenceDiagram`。
- 节点和连线文字都用中文，每个节点不超过 14 个字。节点文字一律加双引号，例如 `A["点托盘图标"]`。判断节点写成问句，例如 `B{"菜单开着吗？"}`。
- 流程图每条连线都带文字。判断出来的两条线写「是」「否」，或者写具体的选项名。
- 时序图的参与者用界面或模块的名字，最多 6 个，消息不超过 18 条。不出现英文标识符，也不出现「前端」「后端」「数据库」这类分层名。需要表达记录时，写「设置记录」「今日清单」。
- 时序图用 `alt 条件 … else … end` 表示分支，用 `loop 每秒 … end` 表示重复，用 `Note over 甲,乙: 说明` 补充解释。
- 代码块里不用半角分号和井号，标签里不用半角圆括号。标点用中文全角。
- 一张流程图不超过 15 个节点。讲不完就拆成两张。
- 一张图只讲一件事。

### 3.10 白话规范与统一用词

写法：

- 一句话讲一件事。主语、谓语、宾语写全。多用短句和并列句。
- 先给结论，再给解释。
- 不用「不是 X，而是 Y」这种句式。
- 界面上的按钮和设置项用「」引住，照抄原文。
- 数量和限制写出具体数字，例如「最多三级」「5 到 180 分钟」。
- 必须用到的词，第一次出现时用一句话解释，并收进小词典。
- 原型和旧文档说法不一致时，以原型为准。差异写进 5.4。

禁用词表（check.ts 按此检查）：

```text
组件 渲染 回调 监听器 句柄 DOM CSS 异步 持久化 回滚 脏数据 脏状态 级联 幂等
前端 后端 接口 API 路由 缓存 线程 进程 数据库 中间件 变量 函数 形参 实参
字段 对象 算法 数据结构 状态机 框架 内存 编译 脚本 正则 表达式 栈 队列
模块化 解耦 迭代 赋值 初始化 阻塞 链路 闭环 粒度 维度 序列化 标识符 主键 外键
```

统一用词：

| 统一说 | 不这样说 |
|--------|----------|
| 分组（看板里的一列） | 泳道 |
| 未保存标记（操作栏的黄点和「有未保存的修改」） | 脏状态 |
| 一条提醒 | 提醒项目、提醒计划 |
| 健康锁屏（全屏的休息界面） | 播放器、player |
| 今日任务面板（健康锁屏里的那份清单） | 侧栏、task rail |
| 视频舞台（正在播放的那一块） | stage |
| 提示条（右下角几秒后消失的小条） | toast |
| 预览模式 | 预览态 |
| 原型（这份演示稿） | demo、原型代码 |

### 3.11 模块简报

行号都是约数。动笔前重新读一遍对应代码。简报里的规则都已对照代码核实过。执行时如果发现代码与简报不符，以代码为准，并在该模块的 5.4 里记一笔。

#### 常用选择器

| 用途 | 选择器 |
|------|--------|
| 任务栏 | `#dock`、`.dock-brand`、`#dock-settings`、`#dock-board`、`#dock-tasks`、`#dock-preview`、`#dock-preview-menu`、`#pause-pill`、`#dock-clock`、`#tray-btn` |
| 三个主窗口 | `#win-settings`、`#win-board`、`#win-tasks`，标题栏按钮在各自的 `.win-ctrls` 里 |
| 退出卡片 | `#quit-card` |
| 设置框架 | `#set-nav`、`#set-scroll`、`.set-actions`、`#dirty`、`[data-act="settings-tab"][data-tab="常规页签名"]` |
| 设置取值 | 开关 `[data-act="flag"][data-key="键名"]`，分段按钮 `[data-act="value-press"][data-key="键名"][data-value="值"]`，下拉和时间 `[data-act="value"][data-key="键名"]`，滑杆 `[data-act="value-live"][data-key="键名"]` |
| 提醒管理 | `#rem-list`、`.rem-item`、`[data-act="rem-select"][data-id="r1"]`、`#rem-edit`、`[data-act="rem-field"][data-field="名字"]`、`.time-block`、`.rem-content`、`.rem-actions`、`.panel-foot` |
| 内容库 | `#lib-search`、`[data-act="lib-import"]`、`#lib-groups`、`#lib-count`、`#lib-grid`、`.cc`、`[data-act="lib-select"][data-id="v1"]`、`#lib-detail`、`.detail-actions` |
| 模板 | `#tpl-list`、`[data-act="tpl-select"][data-id="tp1"]`、`#tpl-edit`、`.tpl-toolbar`、`#tpl-todo`、`#tpl-input`、`.tpl-composer`、`[data-tpl-md]` |
| 看板 | `.board-toolbar`、`#board-progress`、`#lane-w-label`、`#lanes`、`.lane[data-lane="l1"]`、`.lane-head`、`.lane-body`、`.lane-composer .lane-input`、`.task[data-task="t1"]`、`[data-lane-md]`、`[data-lane-resize]`、`[data-lane-handle]` |
| 今日任务 | `#today-date`、`#today-progress`、`#today-add-form`、`#today-input`、`#today-list`、`.today-foot`、`[data-today-md]` |
| 提醒页面 | `#page-scene`、`.ps-back`、`#ps-tag`、`#ps-card`、`#ps-kicker`、`#ps-title`、`#ps-text`、`#ps-count-num`、`#ps-chips`、`.ps-chip`、`#ps-time`、`#ps-hold` |
| 角落提醒卡和提示条 | `#corner`、`#prealert-slot`、`.prealert`、`#pa-count`、`.pa-chip`、`.pa-reel`、`#toast-stack`、`.toast` |
| 健康锁屏 | `#player`、`.p-top`、`.pl-copy`、`#p-countdown`、`#p-media`、`#p-stage`、`#p-reel`、`#p-tasks`、`#p-tasks-list`、`.p-bottom`、`#p-progress`、`#p-vol`、`#p-hint`、`#p-complete`、`#pc-auto`、`#pl-picker` |
| 视频弹窗 | `#video-modal`、`#vm-card`、`#vm-title`、`#vm-seek`、`#vm-vol` |
| 托盘菜单 | `#tray-menu`、`[data-act="tray-item"][data-item="settings"]`（其余项：`board`、`today`、`lock`、`pause`、`quit`）、`#tm-pause-state` |
| 弹窗 | `#dlg-task`、`#dlg-today`、`#dlg-tpl-append`、`#dlg-group`、`#dlg-lane`、`#dlg-md`、`#dlg-confirm`、`#dlg-export`，确认按钮 `#c-yes` |

所有 `[data-act]` 动作名用这条命令取全表：在原型里搜 `case '`。

#### 00 模块总览

- 归属文件：`00-模块总览.md`、`shots/00.ts`、`images/00-*.png`。
- 模块地图：10 个模块一张流程图。连线文字写清楚谁给谁什么。
- 必拍 5 张：
  - `00-shell.png`：加载后截整屏。标注 `#dock`、`#set-nav`、`#set-scroll .rem`、`.set-actions`，每个编号在图后表格里写明属于哪个模块。
  - `00-window-board.png`：点 `#dock-board`，裁剪 `#win-board`。
  - `00-window-tasks.png`：点 `#dock-tasks`，裁剪 `#win-tasks`。
  - `00-prelock-page.png`：点 `#dock-preview`，再点 `[data-act="page-prelock"]`，截整屏。
  - `00-lock-screen.png`：点 `#dock-preview`，再点 `[data-act="page-lock"]`，截整屏。
- 原型现状三张表的已知条目（逐条复核后写入）：
  - 有代码但没入口：角落提醒卡（函数 `showPrealert`，没有调用方）；视频弹窗（入口只在角落弹窗提醒卡里）；提示条预览（动作 `preview-toast` 没有按钮）；「开启今天」区块（界面已删）；任务编辑弹窗的新增模式（没有入口）。
  - 完全没做：提醒自动到点触发；系统锁屏；托盘图标单色样式；白噪音的声音；导入真实文件和配置；看板任务拖动；今日任务和模板里的键盘调层级（看板的处理分支提前返回，挡住了后面的处理，待实测确认）；立即锁屏和暂停两组热键的全局触发。
  - 和旧文档对不上的地方：照搬第 2 节的 11 条。
- 这一份不要求 covers。

#### 01 托盘、任务栏与窗口

- 归属文件：`01-托盘任务栏与窗口.md`、`shots/01.ts`、`images/01-*.png`。
- 界面位置：界面 964–1010 行（退出卡片、任务栏），1174–1203 行（托盘菜单）。
- 代码入口：`updateChrome`、`openWindow`、`closeWindow`、`pauseStateLabel`、`pauseAll`、`resumeAll`、`quitApp`、`tickClock`、`startHotkey`；点击分支 `tray-click`、`tray-item`、`dock-preview`；右键处理；按键处理里的全局热键、Esc、托盘键盘三段。
- 必须写进规则清单：
  - 同一时间只显示一个主窗口。三个入口是设置中心、计划看板、今日任务。任务栏高亮当前窗口。
  - 点托盘图标：菜单开着就关菜单，否则打开设置中心。右键或 Shift+F10 打开托盘菜单。点菜单外面或按 Esc 关闭菜单。
  - 托盘菜单固定 6 项。「暂停所有提醒」右侧显示状态文字，共 5 种：运行中、已暂停、全屏播放中、暂停到某时刻、时段内自动暂停。
  - 托盘圆点 4 态：正常绿色，有提醒时橙色，暂停灰色，健康锁屏打开时绿色带光晕。
  - 「最小化」和「关闭」效果相同：窗口收起，出现提示条「已最小化到托盘」。
  - 暂停时任务栏出现胶囊。点胶囊恢复提醒。胶囊文字 3 种：提醒已暂停、全屏中 · 提醒暂停、已暂停至某时刻。
  - 退出：先确认。确认后窗口全关、任务栏隐藏、提醒卡关闭、健康锁屏关闭，出现「简颉已在后台退出」卡片。点「重新启动简颉」回到设置中心。
  - 退出后点窗口入口没有反应。
  - 时钟每 30 秒更新一次。
  - 「页面预览」菜单有 3 项：弹窗页面、预提醒页面、锁屏页面。
  - 真正生效的全局热键只有两组：打开计划看板（默认 Ctrl+Alt+B）、打开今日任务（默认 Ctrl+Alt+T）。健康锁屏或提醒页面打开时不响应。
- 5.4 已知条目：托盘图标「单色」只有选项没有效果；立即锁屏和暂停两组热键只能录入；健康锁屏打开时任务栏被盖住，圆点的绿色光晕看不到。
- 必拍 10 张：
  - `01-shell.png`：加载后截整屏。标注 `.dock-brand`、`#dock-settings`、`#dock-preview`、`#dock-clock`、`#tray-btn`、`#win-settings .win-ctrls`。
  - `01-dock-preview-menu.png`：点 `#dock-preview`，裁剪 `#dock,#dock-preview-menu`。
  - `01-tray-menu.png`：右键 `#tray-btn`，裁剪 `#tray-menu,#tray-btn,#dock-clock`。标注 6 个 `.tm-item` 和 `#tm-pause-state`。
  - `01-paused-pill.png`：右键 `#tray-btn`，点 `[data-item="pause"]`，截整屏。标注 `#pause-pill`、`#tray-btn .tray-dot`、`.toast`。
  - `01-minimized.png`：点 `#win-settings [data-act="minimize"]`，截整屏。
  - `01-quit-confirm.png`：右键 `#tray-btn`，点 `[data-item="quit"]`，裁剪 `#dlg-confirm`。
  - `01-quit-card.png`：接上，点 `#c-yes`，截整屏。
  - `01-restarted.png`：接上，点 `[data-act="restart-app"]`，裁剪 `#win-settings,#corner`。
  - `01-tray-normal.png`、`01-tray-paused.png`、`01-tray-reminding.png`：裁剪 `#dock-clock,#tray-btn`。三张的走法依次是：加载后直接截；暂停后截；执行 `showPrealert(REMINDERS[1])` 后截。
- 必须有的图：流程图「用托盘和任务栏打开各个界面」、流程图「退出与重启」、时序图「右键托盘，打开计划看板，高亮怎么变」。
- covers：`open-window, close-window, minimize, tray-click, tray-item, resume-reminders, dock-preview, restart-app`。

#### 02 设置中心（框架、常规、锁屏、数据）

- 归属文件：`02-设置中心.md`、`shots/02.ts`、`images/02-*.png`。
- 界面位置：界面 866–891 行。
- 代码入口：`renderNav`、控件生成函数 `row`、`sw`、`select`、`seg`、`range`、`cueSw`、`hotkeyMarkup`、`cuePanel`、`tabGeneral`、`tabLock`、`tabData`、`renderSettings`、`updateDirty`、`markDirty`、`applyTheme`、`snapshotCfg`、`restoreCfg`、`snoozeList`、`startHotkey`、`playCue`、`openConfigExport`；`change` 和 `input` 两个处理函数；按键处理里的热键录入段。
- 必须写进规则清单：
  - 左侧 7 项导航，下面另有「今日任务」入口。切页签时内容回到顶部，视频和背景两个页签清空搜索。
  - 有未保存的修改时，操作栏出现黄点和「有未保存的修改」，「应用」「保存」可以点。没有修改时这两个按钮是灰的。
  - 「保存」：立刻生效，并把当前配置记成「上次保存的那份」，清掉未保存标记，提示「设置已保存」。
  - 「应用」：立刻生效，但不清未保存标记，也不更新「上次保存的那份」。
  - 「取消」：回到上次保存的那份。还原范围是设置取值、开关、分组行数、提醒列表。提示「已还原修改」。
  - 常规 · 启动：开机自启；启动后仅在托盘运行。开机自启关掉时，后一项自动关闭且不可点。
  - 常规 · 外观：配色三选一（浅色、深色、跟随系统），点了立刻切换画面；弹窗位置五选一；托盘图标二选一。
  - 常规 · 全局热键 4 组。录入方法：点热键区域，直接按组合键。组合键必须含 Ctrl、Alt、Shift 之一，否则提示「需要组合键」。按 Esc 取消录入。成功后提示「热键已更新」。
  - 常规 · 暂停全部提醒：显示当前状态和「暂停 / 恢复」按钮；「按时段自动暂停」开关；暂停时段的开始和结束，支持跨夜。软件每 20 秒检查一次。
  - 常规 · 语言与版本：界面语言三选一，目前只保存选择；「检查更新」提示「已是最新版本」。
  - 锁屏 · 退出方式五选一：点击「退出」、按 ESC、单击画面、双击画面、按热键。「退出」按钮始终可点。预览模式里 Esc 始终能退。
  - 锁屏 · 休息时长 1 到 180 分钟，默认 20。默认音量 0 到 100%，步长 5，默认 60。
  - 锁屏 · 提示音：开始和结束各一个开关，各带「试听」。提醒音量 0 到 100%，0 表示静音。
  - 锁屏 · 稍后提醒：每个选项 1 到 120 分钟，最多 6 个，至少 1 个。「添加选项」从候选表里补一个没用过的。候选表是 1、3、5、10、15、20、25、30、45、60、90、120。「恢复默认」回到 1、3、5、10、15。
  - 数据：内容文件夹路径和「更换目录」；导出配置生成一份文本并弹窗预览；导入配置先确认再覆盖；重置全部配置先确认再恢复出厂默认，内容文件不删，重置后没有未保存标记。
- 5.4 已知条目：配色改了立刻生效，但「取消」才还原；「取消」不还原模板、内容库、看板任务的改动；「更换目录」「导入配置」只是演示；界面语言只保存选择。
- 必拍 12 张：
  - `02-settings-regions.png`：加载后裁剪 `#win-settings`。标注 `#win-settings .win-bar`、`#set-nav`、`#set-scroll`、`.set-actions`、`#set-nav [data-act="open-window"]`。
  - `02-tab-general-top.png`：点 `[data-tab="general"]`，裁剪 `#win-settings`。标注前 3 个 `.panel`。
  - `02-tab-general-bottom.png`：接上，`scroll #set-scroll bottom`，裁剪 `#win-settings`。标注第 4、5 个 `.panel`。
  - `02-dirty-bar.png`：点 `[data-key="startTrayOnly"]`，裁剪 `.set-actions`。标注 `#dirty` 和「应用」「保存」两个按钮。
  - `02-hotkey-recording.png`：点 `[data-act="hotkey"][data-key="lockHotkey"]`，裁剪 `#win-settings,#corner`。标注 `[data-capturing="true"]` 和 `.toast`。
  - `02-theme-dark.png`：点 `[data-value="dark"]`，截整屏。
  - `02-tab-lock-top.png`、`02-tab-lock-bottom.png`：走法同常规的两张。
  - `02-tab-data.png`：点 `[data-tab="data"]`，裁剪 `#win-settings`。标注 `lib-path`、`cfg-export`、`cfg-import`、`cfg-reset` 四个按钮。
  - `02-export-config.png`：点 `[data-act="cfg-export"]`，裁剪 `#dlg-export`。
  - `02-import-confirm.png`：点 `[data-act="cfg-import"]`，裁剪 `#dlg-confirm`。
  - `02-reset-confirm.png`：点 `[data-act="cfg-reset"]`，裁剪 `#dlg-confirm`。
- 必须有的图：流程图「保存、应用、取消三条路」、流程图「热键录入」、时序图「改弹窗位置到保存」、时序图「进入暂停时段到自动恢复」。
- covers：`settings-tab, flag, value, value-press, value-live, value-flag, check-update, hotkey, cue-play, snooze-add, snooze-del, snooze-reset, lock-preview, pause-toggle, cfg-export, cfg-import, cfg-reset, lib-path, settings-save, settings-apply, settings-cancel, export-copy`。

#### 03 提醒管理

- 归属文件：`03-提醒管理.md`、`shots/03.ts`、`images/03-*.png`。
- 界面位置：由脚本生成。界面里只有容器 879–881 行。
- 代码入口：`REM_KIND`、`DUR_UNITS`、`durDisplay`、`durToBase`、`remSchedule`、`remListRow`、`remEditor`、`tabRemind`、`syncRemList`、`insertAtCursor`、`fmtSpan`、`previewReminder`、`remVideoOf`、`remBgOf`、`remShowsImage`；点击分支 `rem-` 开头的全部；`change` 处理函数里 `rem-field` 和 `rem-time` 两段。
- 必须写进规则清单：
  - 列表每条显示图标、名称、类型和调度说明、启用圆点。点一条，右边显示它的编辑区。
  - 两种类型：锁屏提醒到点后进入健康锁屏；弹窗提醒到点后只弹一条。类型在新增时决定，之后不能改。
  - 启用开关关掉的提醒不会触发。
  - 提醒方式二选一：间隔提醒、定时提醒。
  - 间隔提醒：「提醒间隔」填数字并选单位（秒、分钟、小时），换算后限制在 5 到 180 分钟。「生效时段」填开始和结束，时段外不提醒。
  - 定时提醒：可以加多组时间，每组可以删。「添加时间」默认填 12:00。一组都没有时显示「还没有时间点，先添加一组。」
  - 提前时间只对锁屏提醒有用，范围 0 到 3600 秒。0 表示不预先提醒。
  - 弹出内容 · 视频只对锁屏提醒有用：不显示视频、随机轮换、指定某一段。
  - 弹出时长只对弹窗提醒有用：10 秒、20 秒、30 秒、不自动收起。
  - 弹出内容 · 背景：随机轮换或指定某一张。
  - 提醒内容三段：提醒标题最多 48 字；预提醒信息只对锁屏提醒有用，可以「插入剩余时间」，显示时换成「几分几秒」；提醒信息是正文。
  - 预览按钮：锁屏提醒有「预览预提醒」和「预览锁屏（60 秒）」，弹窗提醒有「预览弹窗」。
  - 新增：「新增弹窗提醒」「新增锁屏提醒」。新提醒立刻进列表并被选中。
  - 删除：先确认。最后一条不能删，提示「至少保留一条提醒」。
  - 保存后提醒按新规则重新计时。
- 5.4 已知条目：没有「提醒管理」自己的界面容器，全部由脚本生成；「预览」用的是当前还没保存的内容。
- 必拍 9 张：
  - `03-regions.png`：加载后裁剪 `#win-settings`。标注 `#rem-list`、`.rem-item[aria-current="true"]`、`#rem-edit`、`#rem-edit .rem-head`、`.panel-foot`。
  - `03-editor-lock-top.png`、`03-editor-lock-bottom.png`：裁剪 `#rem-edit`，一张在顶部，一张滚到底。滚动容器以实测为准。
  - `03-editor-popup.png`：点 `[data-act="rem-select"][data-id="r2"]`，裁剪 `#rem-edit`。标注提醒间隔、生效时段、弹出时长三行。
  - `03-fixed-times.png`：选中 r1，裁剪 `.time-block`。
  - `03-content-fields.png`：裁剪 `.rem-content`。标注标题输入、预提醒信息输入、`[data-act="rem-var"]`、提醒信息输入。
  - `03-preview-buttons.png`：裁剪 `.rem-actions`。
  - `03-new-reminder.png`：点 `[data-act="rem-add"][data-kind="lock"]`，裁剪 `#win-settings,#corner`。
  - `03-delete-confirm.png`：点 `[data-act="rem-del"]`，裁剪 `#dlg-confirm`。
- 必须有的图：流程图「新建一条提醒到保存」、流程图「删除提醒」、时序图「改提醒间隔，列表说明和未保存标记怎么变」。
- covers：`rem-select, rem-on, rem-add, rem-del, rem-seg, rem-time-add, rem-time-del, rem-var, rem-preview, rem-lock-preview, confirm-yes, confirm-no`。

#### 04 内容库（视频管理、背景管理）

- 归属文件：`04-内容库.md`、`shots/04.ts`、`images/04-*.png`。
- 代码入口：`libPanelHtml`、`renderLibBar`、`libItems`、`coverMarkup`、`renderLibrary`、`renderDetail`、`randomBgItem`、`playItem`；点击分支 `lib-` 开头的全部；`change` 处理函数里 `lib-field` 一段；`input` 处理函数里 `lib-search` 一行。
- 必须写进规则清单：
  - 两个页签：视频管理、背景管理。顶部有一行说明，右侧显示「几条内容」。
  - 搜索按标题即时过滤。没有结果时显示「没有匹配的内容」。
  - 导入支持 MP4、WebM、JPG、PNG，导入后自动生成封面。
  - 卡片显示封面、时长或「背景图」字样、标题。被设为锁屏视频的卡片带「锁屏」标记。点卡片，右边显示详情。
  - 视频详情：预览图、可改的标题、时长与来源、试播、设为锁屏视频、删除。已经是锁屏视频时，按钮变灰并显示「已用于锁屏」。
  - 背景图详情：预览图、可改的标题、用途说明、试播、删除。
  - 试播进入健康锁屏的预览模式。视频 60 秒，背景图 45 秒，不计入休息时长。
  - 全局只有一个默认锁屏视频。删除它以后，自动改用列表里下一个视频。
  - 背景图随机选，连续两次不重复。提醒里指定了背景就用指定的。
  - 删除先确认。提示「锁屏与弹窗会自动改用其他视频」。
- 5.4 已知条目：导入是模拟的（点提示条上的按钮加一条示例视频）；内容标题改了立刻生效，不走保存；设为锁屏视频和删除不改未保存标记。
- 必拍 9 张：
  - `04-video-tab.png`：点 `[data-tab="video"]`，裁剪 `#win-settings`。标注 `#lib-search`、`[data-act="lib-import"]`、`#lib-groups`、`#lib-grid`、`.cc-badge`、`#lib-detail`。
  - `04-image-tab.png`：点 `[data-tab="image"]`，裁剪 `#win-settings`。
  - `04-video-detail.png`：视频页裁剪 `#lib-detail`。
  - `04-bind-button.png`：视频页点 `[data-act="lib-select"][data-id="v2"]`，裁剪 `#lib-detail`。
  - `04-import-toast.png`：视频页点 `[data-act="lib-import"]`，裁剪 `#corner`。
  - `04-imported.png`：接上，点 `[data-act="lib-import-done"]`，裁剪 `#win-settings`。
  - `04-search-empty.png`：背景页往 `#lib-search` 填 `zzz`，裁剪 `#lib-grid,#lib-count`。
  - `04-delete-confirm.png`：点 `[data-act="lib-delete"]`，裁剪 `#dlg-confirm`。
  - `04-trial.png`：视频页点 `[data-act="lib-preview"]`，截整屏。
- 必须有的图：流程图「把一段视频设为锁屏视频」、流程图「删除当前锁屏视频后怎么改绑」、时序图「试播一结束回到内容库」。
- covers：`lib-select, lib-preview, lib-import, lib-import-done, lib-delete, lib-bind, toast-dismiss`。

#### 05 今日任务模板

- 归属文件：`05-今日任务模板.md`、`shots/05.ts`、`images/05-*.png`。
- 界面位置：界面 1235–1247 行（追加模板弹窗）。
- 代码入口：`tplListRow`、`tplKids`、`tplMd`、`mdToTpl`、`tplEditor`、`tabTodayTpl`、`curTpl`、`openTplAppend`、`renderTplAppend`、`applyTplAppend`、`setTplLevel`、`openTplItemDialog`；点击分支 `tpl-` 开头的全部和 `today-child`；`change` 处理函数里 `tpl-name` 一段；`input` 处理函数里 `tpl-md` 一行。
- 必须写进规则清单：
  - 左边模板列表，右边编辑区。一个模板就是一份带层级的任务清单，最多三级，只记标题和层级。
  - 改名：空名字变成「未命名模板」。删除模板先确认。
  - 条目可以卡片和 Markdown 两种方式编辑，随时切换。
  - 添加条目：输入框里回车或点「添加」，最多 80 字。
  - 勾选条目：父条目勾上，子条目跟着勾上。完成的排到后面。
  - 编辑条目弹窗：改标题，「添加子任务」，删除（连带子条目，先确认）。
  - Markdown 写法：每行「- 内容」或「- [ ] 内容」算未完成，「- [x] 内容」算已完成。缩进两格降一级。边打字边同步。
  - 「新增模板」得到「新模板」，里面有一条「第一件事」。
  - 「用今天清单生成模板」复制今天任务的标题和层级，名字是「今日清单 N 条」。今天没有任务时给出提示。
  - 「追加模板」在今日任务窗口里。默认勾选今天还没有的条目。已有的条目标「今日已有」，不能勾。没选中任何条目时「追加」是灰的。
  - 追加后条目排在今天清单末尾。层级按勾选情况重新算。重复的跳过。提示「已追加几条，跳过几条重复」。
- 5.4 已知条目：模板里按 Tab 调层级没有生效（待实测确认）；没有模板时「追加模板」只给出提示。
- 必拍 8 张：
  - `05-regions.png`：点 `[data-tab="today"]`，裁剪 `#win-settings`。标注 `#tpl-list`、`#tpl-edit .rem-head`、`.tpl-toolbar`、`#tpl-todo`、`.tpl-composer`、`.panel-foot`。
  - `05-template-md.png`：点 `[data-act="tpl-md"]`，裁剪 `#tpl-edit`。
  - `05-item-dialog.png`：点 `#tpl-todo [data-act="todo-edit"]`，裁剪 `#dlg-today`。
  - `05-new-template.png`：点 `[data-act="tpl-add"]`，裁剪 `#win-settings`。
  - `05-capture-result.png`：点 `[data-act="tpl-capture"]`，裁剪 `#win-settings,#corner`。
  - `05-delete-confirm.png`：点 `[data-act="tpl-del"]`，裁剪 `#dlg-confirm`。
  - `05-append-dialog.png`：点 `#dock-tasks`，再点 `[data-act="tpl-append-open"]`，裁剪 `#dlg-tpl-append`。
  - `05-append-result.png`：接上，点 `[data-act="tpl-append-ok"]`，裁剪 `#win-tasks,#corner`。
- 必须有的图：流程图「追加模板到今天」、流程图「编辑模板条目的三条路」、时序图「改模板，保存，今天追加」。
- covers：`tpl-select, tpl-add, tpl-capture, tpl-del, tpl-item-new, tpl-md, tpl-append-open, tpl-append-tpl, tpl-append-toggle, tpl-append-all, tpl-append-none, tpl-append-ok, today-child, today-task-save, today-task-delete, dlg-close`。

#### 06 提醒调度（到点规则与暂停）

- 归属文件：`06-提醒调度.md`、`shots/06.ts`、`images/06-*.png`。
- 代码入口：`pauseAll`、`resumeAll`、`pauseFromUser`、`resumeFromUser`、`inPauseWindow`、`checkPauseWindow`、`requestStageFs`、`startLock`、`showPrealert`（倒计时部分）、`openPrelockPage`（倒计时部分）、点击分支 `pa-snooze`。
- 这个模块没有自己的界面。原型里也没有自动到点的代码。下面每条规则都要在「原型现状」一列如实标注。
- 必须写进规则清单：
  - 间隔提醒：在生效时段内，每隔「提醒间隔」触发一次。时段外不触发。
  - 定时提醒：每天到点触发。多组时间各自触发。
  - 关掉的提醒不触发。
  - 锁屏提醒到点：提前时间大于 0 就先弹预提醒并倒计时，归零后进入健康锁屏。等于 0 就直接进入健康锁屏。
  - 预提醒期间有四种选择：现在锁屏、取消锁屏、稍后几分钟、不理它。取消和稍后都会按原规则重新计时。
  - 弹窗提醒到点：弹出页面，停留「弹出时长」后自动收起。选了「不自动收起」就等用户点「知道了」。
  - 暂停有三种来源：手动、按时段、健康锁屏全屏播放。
  - 暂停期间弹窗、锁屏、稍后提醒都不触发。暂停状态在托盘圆点、任务栏胶囊、托盘菜单状态文字上看得到。
  - 暂停时段支持跨夜。软件每 20 秒检查一次。
  - 保存设置后，提醒按新规则重新计时。
  - 内容怎么选：提醒里指定了就用指定的。没指定时，视频优先用默认锁屏视频，背景随机且不连续重复。选了「不显示视频」就用背景图模式。
  - 程序退出后全部停止。
- 5.4 已知条目：没有自动到点触发；电脑睡眠或关机期间错过的提醒没有处理（旧文档建议唤醒后重算）；从暂停时段里手动恢复后的状态文字有一处不合常理（`resumeFromUser` 里把原因改成了手动）。
- 必拍 3 张：
  - `06-pause-settings.png`：常规页滚到底，裁剪第 4 个 `.panel`。标注 `#pause-status`、`[data-act="pause-toggle"]`、`[data-key="pauseWindow"]`、`[data-key="pauseFrom"]`。
  - `06-paused-dock.png`：右键 `#tray-btn`，点 `[data-item="pause"]`，裁剪 `#dock,#corner`。
  - `06-fullscreen-autopause.png`：点 `#dock-preview`，再点 `[data-act="page-lock"]`，再点 `[data-act="p-full"]`，截整屏。
- 必须有的图：流程图「一条提醒到点后的判断过程」、流程图「暂停与恢复的来去」、时序图「一次锁屏提醒从头到尾」、时序图「进入暂停时段」。
- 这一份不要求 covers。

#### 07 提醒页面与提示条

- 归属文件：`07-提醒页面与提示条.md`、`shots/07.ts`、`images/07-*.png`。
- 界面位置：界面 1013–1017 行（角落容器），1019–1047 行（提醒页面），1144–1172 行（视频弹窗）。
- 代码入口：`showPrealert`、`hidePrealert`、`openPopupPage`、`openPrelockPage`、`closePageScene`、`openLockPage`、`toast`、`startPopupHold`、`snoozeChips`、`scenePosLabel`、`openVideoModal`、`updateVideoModal`、`closeVideoModal`；点击分支 `page-`、`pa-`、`vm-` 开头的全部和 `toast-dismiss`。
- 必须写进规则清单：
  - 弹窗页面：全屏透明层上放一张卡片。内容有类型说明、标题、正文、当前时间、「几秒后自动收起」、「知道了」。左上角有「返回设置」和页面标签。
  - 预提醒页面：内容有「锁屏预提醒」、标题、预提醒信息、倒计时、「稍后提醒」选项、「取消锁屏」、「现在锁屏」。
  - 倒计时剩 5 秒和更少时，数字变成警示色。归零后进入健康锁屏页面。
  - 位置五选一，由设置里的「弹窗位置」决定。
  - 关闭方式：「返回设置」、右上角叉、点卡片外面的空白、按 Esc、倒计时归零。
  - 角落提醒卡：同一时间只显示一张。锁屏预提醒卡带倒计时、稍后提醒、取消和现在锁屏。弹窗提醒卡带说明、标题、正文、自动收起、知道了，可以带视频缩略条。
  - 点「稍后几分钟」：卡片关闭，提示「已稍后几分钟」，到时间重新弹出。新的稍后会替换旧的稍后。
  - 点「取消锁屏」：提示「本次锁屏已取消」，按原规则重新计时。
  - 提示条：位置跟着弹窗位置走。默认 5.2 秒消失，标了常驻的 9 秒。可以手动关，可以带一个操作按钮。多条上下堆叠。图标三种：成功、提醒、护眼。
  - 视频弹窗：从弹窗提醒卡的视频缩略条打开。有播放暂停、进度、静音、音量、最大化和还原。关闭方式是叉、点遮罩、按 Esc。
- 5.4 已知条目：角落提醒卡和视频弹窗没有入口；视频弹窗里只有封面和模拟的进度，没有真正的视频；提示条预览没有按钮。
- 必拍 11 张：
  - `07-popup-page.png`：走「页面预览 › 弹窗页面」，截整屏。标注 `.ps-back`、`#ps-tag`、`#ps-kicker`、`#ps-title`、`#ps-text`、`#ps-time`、`#ps-hold`、「知道了」按钮。
  - `07-prelock-page.png`：走「页面预览 › 预提醒页面」，截整屏。标注 `#ps-count-num`、`#ps-chips`、`[data-act="pa-cancel"]`、`[data-act="pa-lock"]`。
  - `07-prelock-urgent.png`：先用 `js` 把 `REMINDERS[0].advance` 改成 `'6'`（原因：把倒计时缩到 6 秒，拍到警示色），再走「预提醒页面」，等 2200 毫秒，裁剪 `#ps-card`。
  - `07-prelock-center.png`：先用 `js` 把 `S.vals.position` 改成 `'center'`（原因：拍屏幕中央的位置），再走「预提醒页面」，截整屏。
  - `07-corner-prealert.png`：执行 `showPrealert(REMINDERS[0])`，裁剪 `#corner`。
  - `07-corner-popup.png`：执行 `showPrealert(REMINDERS[1])`，裁剪 `#corner`。标注 `.pa-kicker`、`.pa-title`、`.pa-reel`、`[data-act="pa-close"]`。
  - `07-video-modal.png`、`07-video-modal-max.png`：接上，点 `.pa-reel [data-act="video-open"]`，截整屏；再点 `[data-act="vm-max"]`，截整屏。
  - `07-toasts.png`：常规页点 `[data-act="check-update"]`。再用 `js` 调两次 `toast`（原因：拍提醒和护眼两种提示条），一次带 `kind: 'warn'` 和操作按钮，一次带 `kind: 'eye'`。裁剪 `#corner`。
  - `07-snooze-toast.png`：走「预提醒页面」，点第 3 个 `.ps-chip`，裁剪 `#corner`。
  - `07-cancel-toast.png`：走「预提醒页面」，点 `[data-act="pa-cancel"]`，裁剪 `#corner`。
- 必须有的图：流程图「预提醒页面上的四种选择」、流程图「弹窗页面怎么消失」、时序图「倒计时归零进入锁屏」、时序图「点稍后 5 分钟之后」。
- covers：`page-popup, page-prelock, page-lock, page-back, pa-lock, pa-cancel, pa-snooze, pa-close, video-open, vm-close, vm-toggle, vm-mute, vm-max, toast-dismiss`。

#### 08 健康锁屏

- 归属文件：`08-健康锁屏.md`、`shots/08.ts`、`images/08-*.png`。
- 界面位置：界面 1049–1142 行。
- 代码入口：`player`、`openPlayer`、`tickPlayer`、`updatePlayerUI`、`setVideoPlaying`、`requestStageFs`、`updatePlayerCarousel`、`openVideoPicker`、`renderPlayerTasks`、`finishPlayer`、`closePlayer`、`startLock`、`playItem`；点击分支 `p-`、`player-`、`carousel-`、`video-` 开头的全部；进度条、音量、双击、退出相关的事件处理；按键处理里 Esc、方向键、按热键退出三段。
- 必须写进规则清单：
  - 进入方式 7 种：预提醒倒计时归零、预提醒点「现在锁屏」、托盘菜单「开始健康锁屏」、设置里「预览锁屏」、提醒管理里「预览锁屏（60 秒）」、内容库「试播」、任务栏「页面预览 › 锁屏页面」。
  - 休息时长：正式休息取设置里的休息时长。预览 60 秒。背景图试播 45 秒。预览不计入休息时长。
  - 两种画面：视频模式有背景图、文案、视频舞台、视频预览条。背景图模式只有整屏背景图和文案。
  - 顶部显示品牌、场景名、剩余时间。预览时有「预览模式」标记。
  - 休息计时到点自动结束。底部进度条可以拖动。左右方向键每次 5 秒。进度条上按回车或空格是暂停和继续。
  - 暂停按钮只暂停休息计时。视频播不播由视频舞台单独控制。
  - 视频舞台：点画面或按钮播放暂停。有单视频进度条和全屏按钮。全屏时顶部提示「全屏播放 · Esc 退出」，按 Esc 先退全屏。不是视频画面时点全屏会提示「当前不是视频画面」。
  - 视频预览条列出全部视频。点一张切到舞台并从头播。「全部视频」打开选择面板，里面有「随机轮换」。
  - 全屏播放时自动暂停所有提醒，退出全屏后恢复。
  - 今日任务面板可以展开收起。能勾选、删除、添加。它和今日任务窗口是同一份清单。
  - 声音：静音按钮、本次音量滑杆、白噪音开关。
  - 退出：「退出」按钮始终可点，预览时叫「退出预览」。其余按设置的退出方式。双击视频区不算退出。
  - 「休息完成」立刻结束，出现完成层。正式休息显示「休息完成」和已休息时长，15 秒后自动关闭。预览显示「预览结束」，不自动关闭。
  - 进度条拖到最右等于立即完成。
  - 退出后播放器里打开的全屏和视频弹窗一起关，光标回到进入前的位置，自动关闭时提示「休息结束」。
  - 提示音：进入时播开始音，退出或完成时播结束音。
- 5.4 已知条目：白噪音只有开关没有声音；任务栏在健康锁屏期间被盖住。
- 必拍 11 张：
  - `08-overview.png`：走「页面预览 › 锁屏页面」，截整屏。标注 `.p-top`、`.pl-copy`、`#p-stage`、`#p-reel`、`#p-tasks`、`.p-bottom`。
  - `08-real-lock.png`：右键 `#tray-btn`，点 `[data-item="lock"]`，截整屏。
  - `08-paused.png`：走锁屏页面，点 `[data-act="p-toggle"]`，再点 `[data-act="player-toggle"]`，截整屏。
  - `08-task-rail-collapsed.png`：走锁屏页面，点 `[data-act="p-tasks-toggle"]`，截整屏。
  - `08-video-picker.png`：走锁屏页面，点 `[data-act="video-list"]`，截整屏。
  - `08-stage-fullscreen.png`：走锁屏页面，点 `[data-act="p-full"]`，截整屏。
  - `08-complete-preview.png`：走锁屏页面，点 `[data-act="player-complete"]`，截整屏。
  - `08-complete-real.png`：走托盘菜单的正式锁屏，点 `[data-act="player-complete"]`，截整屏。
  - `08-image-mode.png`：背景页点 `[data-act="lib-preview"]`，截整屏。
  - `08-controls.png`：走锁屏页面，点 `[data-act="player-sound"]`，裁剪 `.p-bottom`。标注进度条和全部按钮。
- 必须有的图：流程图「一次锁屏从进入到退出」、流程图「视频舞台全屏与提醒暂停」、时序图「点休息完成到自动关闭」、时序图「在锁屏里勾选任务，两处同步」。
- covers：`p-tasks-toggle, p-task-toggle, p-task-add, p-task-del, carousel-go, p-toggle, p-full, video-list, video-picker-close, video-picker-random, video-picker-pick, player-exit, player-complete, player-toggle, player-mute, player-sound`。

#### 09 计划任务看板

- 归属文件：`09-计划任务看板.md`、`shots/09.ts`、`images/09-*.png`。
- 界面位置：界面 893–926 行。弹窗在 1205–1218、1249–1304 行。
- 代码入口：`laneStats`、`childStats`、`laneMd`、`parseMd`、`todoRowHtml`、`laneHtml`、`boardRowsCount`、`updateLaneGrid`、`renderBoard`、`setTaskLevel`、`refreshLane`、`mdToLane`、`openTaskDialog`、`saveTask`、`deleteTask`、`openGroupDialog`、`saveGroups`、`createLane`、`deleteLane`、`parseBoardMd`、`runBoardImport`、`setDoneCascade`、`reorderTodoDone`、`openExport`；点击分支 `board-`、`lane-`、`group-`、`md-`、`todo-`、`task-` 开头的全部和 `export-copy`；看板的拖动、调宽、回车添加、按键四段事件处理。
- 必须写进规则清单：
  - 工具栏：标题、「完成几条 / 共几条」、看板宽度提示、分组行数（1、2、3 行）、分组管理、新增分组、导入 Markdown、导出 Markdown、最大化。
  - 分组头部：色点、名称、「完成几条 / 共几条」、折叠、卡片和 Markdown 切换、删除、拖动手柄。右边缘可以拖动调宽，范围 240 到 600 像素，所有分组同宽。
  - 分组按行数自动均分到各行。行内顺序就是分组顺序。
  - 拖动分组可以同行换位置，也可以跨行。松手后重排并提示。
  - 折叠后只剩头部。
  - 每个分组顶部有快速输入框。回车把任务加到本组最前面。
  - 任务卡片：勾选圈、标题、子任务进度、编辑、删除。层级最多三级，二三级向右缩进。
  - 勾选：父任务勾上，子任务跟着勾上。已经完成的连同它的子任务排到同级未完成的后面。
  - 焦点在卡片上时：Tab 降一级，Shift+Tab 升一级，带着子任务一起。空格勾选。回车打开编辑。
  - 编辑弹窗只能改标题。空标题不保存。「删除任务」先确认，连同子任务一起删。
  - Markdown 视图每个分组独立。写法和模板相同。边打字边同步回卡片。
  - 分组管理弹窗：每行改名称、选 6 种配色之一、上移、下移、删除。可以新增。保存后提示「分组已保存」。空名称变成「未命名分组」。
  - 新增分组弹窗：名称必填，最多 24 字，选配色。回车等于点「创建分组」。
  - 分组头上的删除：最后一个分组不能删，提示「至少保留一个分组」。其余先确认再删。
  - 导入 Markdown：井号开头的行是分组名。任务行的写法和模板相同。没有分组名的任务归入「导入的分组」。方式二选一：覆盖当前看板、追加为分组。导入后提示分组数和任务数。
  - 导出 Markdown：整板导出成文本，弹窗预览，可以复制到剪贴板。
- 5.4 已知条目：任务不能拖动；编辑弹窗里没有优先级、截止日期、标签；分组管理里删除分组是立刻生效的，和提示文字「保存后生效」不一致；分组管理和编辑任务不改未保存标记。
- 必拍 17 张：
  - `09-overview.png`：点 `#dock-board`，裁剪 `#win-board`。标注 `#board-progress`、`#lane-w-label`、分组行数分段、`[data-act="group-open"]`、`[data-act="board-add-lane"]`、`[data-act="board-import"]`、`[data-act="board-export"]`、`[data-act="board-max"]`、`.lane[data-lane="l1"]`。
  - `09-lane-head.png`：裁剪 `.lane[data-lane="l1"] .lane-head`。标注色点、名称、完成数、折叠、切换、删除、手柄。
  - `09-task-card.png`：悬停 `.task[data-task="t1"]`，裁剪 `.lane[data-lane="l1"] .lane-body`。标注勾选圈、标题、子任务进度、编辑、删除、快速输入框。
  - `09-lane-folded.png`：裁剪 `.lane[data-lane="l4"]`。
  - `09-lane-md.png`：点 `[data-act="lane-mode"][data-lane="l1"]`，裁剪 `.lane[data-lane="l1"]`。
  - `09-maximized.png`：点 `[data-act="board-max"]`，截整屏。
  - `09-rows-1.png`、`09-rows-3.png`：点对应的 `[data-act="board-lines"]`，裁剪 `#win-board`。
  - `09-task-dialog.png`：点 `.task[data-task="t1"] [data-act="todo-edit"]`，裁剪 `#dlg-task`。
  - `09-delete-confirm.png`：点 `.task[data-task="t1"] [data-act="todo-delete"]`，裁剪 `#dlg-confirm`。
  - `09-new-lane-dialog.png`：点 `[data-act="board-add-lane"]`，裁剪 `#dlg-lane`。
  - `09-lane-empty.png`：往 `#lane-name` 填「学习」，点 `[data-act="lane-create"]`，裁剪 `#lanes .lane:nth-last-child(1)`。
  - `09-group-dialog.png`：点 `[data-act="group-open"]`，裁剪 `#dlg-group`。
  - `09-import-dialog.png`：点 `[data-act="board-import"]`，往 `#md-import-text` 填示例文本，裁剪 `#dlg-md`。
  - `09-import-result.png`：接上，点 `[data-act="md-import-run"]`，裁剪 `#win-board,#corner`。
  - `09-export-dialog.png`：点 `[data-act="board-export"]`，裁剪 `#dlg-export`。
  - `09-lane-width.png`：用 `js` 派发三个指针事件（原因：模拟拖动右边缘）——在 `[data-lane-resize="l1"]` 上按下，在 `document` 上向右移 90 像素，再松开。裁剪 `#win-board`。标注 `#lane-w-label`。
  - `09-tab-level.png`：聚焦 `.task[data-task="t5"]`，按 Tab，裁剪 `.lane[data-lane="l1"],#corner`。
- 必须有的图：流程图「新建分组并加任务」、流程图「勾选父任务后的连带和排序」、流程图「卡片和 Markdown 双向切换」、时序图「切换分组行数」、时序图「导入 Markdown」。
- covers：`board-lines, board-max, board-add-lane, board-import, board-export, lane-color, lane-create, lane-del, lane-fold, lane-mode, md-mode, md-import-run, group-open, group-add, group-save, group-up, group-down, group-color, group-del, group-name, todo-toggle, todo-edit, todo-delete, task-save, task-delete, export-copy, dlg-close`。

#### 10 今日任务

- 归属文件：`10-今日任务.md`、`shots/10.ts`、`images/10-*.png`。
- 界面位置：界面 928–962 行，弹窗 1220–1233 行。
- 代码入口：`todayStats`、`todayKids`、`todayMd`、`mdToToday`、`renderToday`、`addTodayTask`、`setTodayLevel`、`removeTodayTask`、`deleteTodoBlock`、`openTodayDialog`、`saveTodayTask`、`deleteTodayTaskFromDialog`、`renderPlayerTasks`；点击分支 `today-add`、`today-md`、`today-clear` 和 `p-task-` 开头的三个；`input` 处理函数里 `todayMd` 一行；回车添加的两处。
- 必须写进规则清单：
  - 头部显示日期、标题「今天想完成什么」、「完成几条 / 共几条」。
  - 快速添加：输入后回车或点「添加」，加为一级任务，排在清单末尾，最多 80 字。空内容不加。加完清空输入框。
  - 切到 Markdown 时输入框隐藏。
  - 任务行：勾选圈、标题、子任务进度、编辑、删除。层级最多三级。完成的标题加删除线。
  - 勾选：父任务带着子任务一起。完成的排到后面。
  - 详情弹窗：改标题，空标题不保存；「添加子任务」在它后面加一条「新子任务」，级别降一级，最多三级；「删除任务」先确认，连同子任务一起删。
  - 点任务行空白处或编辑图标打开详情。点叉先确认再删。
  - Markdown 切换按钮的文字在「Markdown」和「卡片视图」之间变化。边打字边同步。
  - 「清空已完成」直接移除已完成的任务，不确认。
  - 空清单显示「今天还没有任务」。
  - 和健康锁屏里的今日任务面板是同一份清单，两边改动互相看得见。
  - 键盘：底部说明写了 Tab 调层级。
- 5.4 已知条目：日期是写死的「11 月 19 日 · 周四」；Tab、空格、回车的键盘操作没有生效（看板的处理分支提前返回，待实测确认）；健康锁屏面板里勾选不连带子任务。
- 必拍 9 张：
  - `10-overview.png`：点 `#dock-tasks`，裁剪 `#win-tasks`。标注 `#today-date`、`#today-progress`、`#today-add-form`、`#today-list`、`.today-foot`。
  - `10-task-row.png`：悬停 `#today-list .task[data-task="n1"]`，裁剪同一元素。标注勾选圈、标题、子任务进度、编辑、删除。
  - `10-detail-dialog.png`：点 `#today-list .task[data-task="n1"] [data-act="todo-edit"]`，裁剪 `#dlg-today`。
  - `10-child-added.png`：接上，点 `[data-act="today-child"]`，裁剪 `#win-tasks`。
  - `10-markdown.png`：点 `[data-act="today-md"]`，裁剪 `#win-tasks`。
  - `10-cleared.png`：点 `[data-act="today-clear"]`，裁剪 `#win-tasks`。
  - `10-delete-confirm.png`：点 `#today-list .task[data-task="n1"] [data-act="todo-delete"]`，裁剪 `#dlg-confirm`。
  - `10-empty.png`：用 `js` 执行 `TODAY.items.length = 0; renderToday()`（原因：拍空清单提示），裁剪 `#win-tasks`。
  - `10-lock-rail.png`：走「页面预览 › 锁屏页面」，裁剪 `#p-tasks`。
- 必须有的图：流程图「添加今天的一件事，三条路」、流程图「删除任务」、时序图「在锁屏里勾掉一件，窗口里同步」。
- covers：`today-add, today-md, today-clear, today-task-save, today-task-delete, todo-toggle, todo-edit, todo-delete, p-task-toggle, p-task-add, p-task-del`。

## 4. WBS 任务分解

### 4.1 结构图

```mermaid
flowchart TD
  L1["模块需求文档"] -->|先做| P1["A 工具"]
  L1 -->|并行做| P2["B 文档"]
  L1 -->|最后做| P3["C 收口"]
  P1 -->|被导入| A1["A.1 cdp.ts"]
  P1 -->|先独立做| A3["A.3 check.ts"]
  P1 -->|导入 A.1| A2["A.2 capture.ts"]
  P1 -->|导入 A.1| A4["A.4 diagrams.ts"]
  P2 -->|共 11 份| B["B.0 到 B.10 文档"]
  P3 -->|查与修| C1["C.1 全量检查"]
  P3 -->|独立看| C2["C.2 评审"]
  P3 -->|清场| C4["C.4 清理与报告"]
```

### 4.2 任务清单

#### A 阶段：工具（9 点）
A 阶段的代码约定（四个脚本和 11 个配方文件都遵守，依据 `rule://coding-conventions`）：
- 标识符只用 ASCII。注释用中文，写业务意图。
- 导出的函数和类型带文档注释（TS/JS 用 TSDoc）。项目没有既定规范，风格取 Google TypeScript Style。
- 单个函数不超过 80 行。超了就拆。
- 异常具体捕获并带上原因，不静默吞掉。等待浏览器和外部调用都设超时。
- 落盘后检查：没有 BOM 头、零宽空格、不换行空格和 `\r`，文件是 UTF-8。

**任务 A.1：浏览器助手 `_tools/cdp.ts`（2 点）**
- File/Command：`docs/模块需求/_tools/cdp.ts`
- Agent：coder　｜　Depends：无　｜　Parallel：A.3
- 输入：3.3 的接口和实现要点
- 输出：可被导入的模块
- 关键步骤：按 3.3 的 8 条实现
- 验收：在 `C:\Users\n0tf0\.omp\tmp\jj-docs-smoke\` 写一个临时脚本，依次调用 `openPage`、`reload`、`eval`（读 `document.title`）、`rect('#tray-btn')`、`shot`、`close`。标题包含「简颉」，图片宽 2880 高 1800，临时用户目录已删除

**任务 A.2：截图执行器 `_tools/capture.ts`（2 点）**
- File/Command：`docs/模块需求/_tools/capture.ts`
- Agent：coder　｜　Depends：A.1　｜　Parallel：A.4
- 输入：3.2、3.4
- 输出：执行器和配方用的类型
- 关键步骤：定义 `Step`、`Shot`、`defineShots`；实现 12 种步骤；实现标记叠层；实现命令行入口
- 验收：`bun docs/模块需求/_tools/capture.ts --selftest --out C:/Users/n0tf0/.omp/tmp/jj-docs-smoke` 生成一张整屏图；在临时目录放一个配方文件，用 `--only` 跑通点击、右键、裁剪、标注四类步骤；选择器找不到时退出码为 1

**任务 A.3：文档检查 `_tools/check.ts`（3 点）**
- File/Command：`docs/模块需求/_tools/check.ts`
- Agent：coder　｜　Depends：无　｜　Parallel：A.1
- 输入：3.1、3.5、3.7、3.8、3.10
- 输出：检查脚本
- 关键步骤：实现 3.5 的 9 条检查项；实现单文档模式
- 验收：在 `C:\Users\n0tf0\.omp\tmp\jj-docs-smoke\` 放两份样例文档，一份合规，一份故意缺图题、用了禁用词「组件」。`--dir` 指向该目录后，合规的没有问题，违规的报出两条

**任务 A.4：图表校验 `_tools/diagrams.ts`（2 点）**
- File/Command：`docs/模块需求/_tools/diagrams.ts`
- Agent：coder　｜　Depends：A.1　｜　Parallel：A.2
- 输入：3.6
- 输出：校验脚本
- 关键步骤：提取代码块；加载 mermaid；逐块解析和渲染；导出 PNG；输出结果表
- 验收：`--file` 指向一个临时 Markdown（一张好图加一张坏图），好图通过并导出 PNG，坏图报错，退出码为 1。这一步需要先装好 mermaid，由主代理按 3.6 的命令安装后再验收

A 阶段验证（主代理执行）：逐个跑上面四条验收命令，记录关键输出。

#### B 阶段：文档（33 点）

**任务 B.0 到 B.10：每个模块一份（各 3 点）**

NN 依次取 00 到 10，共 11 个任务。
- File/Command：`docs/模块需求/NN-模块名.md`、`docs/模块需求/_tools/shots/NN.ts`、`docs/模块需求/images/NN-*.png`、`bun docs/模块需求/_tools/capture.ts NN`、`bun docs/模块需求/_tools/check.ts NN`
- Agent：task（任务名 `Doc00` 到 `Doc10`）　｜　Depends：A.1 到 A.4 全部验收通过　｜　Parallel：11 个任务互相并行
- 输入：3.1、3.2、3.7 到 3.10 的全文，加上 3.11 里本模块的简报和常用选择器表
- 输出：一份文档、一个配方文件、一组截图
- 关键步骤：
  1. 读简报指向的界面和代码。读原型时用 `:raw` 分段读，避免折叠省略。
  2. 逐条核对简报里的规则。和代码不符的以代码为准。
  3. 按 3.7 或 3.8 写文档骨架，先填第 1 节和第 2 节。
  4. 写 `shots/NN.ts`，至少包含简报里的必拍截图。跑 `capture.ts NN`。
  5. 逐张查看截图。画面不对就改配方重拍。
  6. 写第 3、4 节的图，再写第 5、6、7 节，最后补 covers。
  7. 跑 `check.ts NN`，有问题就改到通过。
- 验收：`check.ts NN` 没有问题；截图数量、图的数量达到 3.5 的下限；covers 覆盖简报列出的动作
- 禁止：改 `_tools` 下的四个脚本；改别人的文件；改原型；改两份旧文档。工具出了问题就停在原地，在输出里说明

#### C 阶段：收口（7 点）

**任务 C.1：全量检查（2 点）**
- Command：`bun docs/模块需求/_tools/check.ts` 和 `bun docs/模块需求/_tools/diagrams.ts --mermaid C:/Users/n0tf0/.omp/tmp/jj-docs-mermaid/node_modules/mermaid/dist/mermaid.min.js`
- Agent：主代理触发；修复按文件归属处理　｜　Depends：B.0 到 B.10 全部完成　｜　Parallel：无
- 输入：11 份文档
- 输出：两条命令的完整输出；修复后的文档
- 关键步骤：先按 3.6 装 mermaid；跑两条命令；没覆盖的动作按第 3.11 节的归属分给对应文档，补进 covers；问题只涉及一个文件且一两处就能改的，主代理直接改；否则派一个 task 统一修；修完重跑
- 验收：两条命令退出码都是 0

**任务 C.2：工具代码评审（1 点）**
- File：`_tools/cdp.ts`、`capture.ts`、`check.ts`、`diagrams.ts`、`shots/*.ts`
- Agent：reviewer　｜　Depends：C.1　｜　Parallel：C.3
- 输入：5 类文件，加上 3.2 到 3.6 的约定
- 输出：问题清单（文件、位置、严重度、问题、建议）
- 验收：高严重度问题为 0。有的话派 coder 修复，再重跑 A 阶段验收和 C.1

**任务 C.3：文档评审（3 点）**
- File：11 份文档和 `images/`，加上 `C:\Users\n0tf0\.omp\tmp\jj-docs-diagrams\` 里渲染好的图
- Agent：task，只产出结论不改文件。分三组并行：00–03、04–07、08–10　｜　Depends：C.1　｜　Parallel：C.2
- 输入：每组负责的文档、对应的模块简报、渲染出的图
- 输出：每组一份问题清单（文件、位置、问题、建议）
- 评审内容：
  1. 抽查每份文档至少 3 条规则，对照原型代码或用 `capture.ts --only` 重现，确认写得对。
  2. 看每张渲染出来的图：文字有没有被截断，节点有没有重叠，连线文字是否清楚。
  3. 读正文，标出读不懂的句子、多余的术语、和统一用词不一致的地方。
  4. 看必拍截图是否都在文档里出现，图后的解释是否讲了每条分支。
- 验收：三份问题清单都收到，每条都有明确位置

**任务 C.4：修复、复跑、清理、报告（1 点）**
- Command：重跑 C.1 的两条命令；删除 `C:\Users\n0tf0\.omp\tmp\jj-docs-*`；类型检查
- Agent：主代理　｜　Depends：C.2、C.3　｜　Parallel：无
- 关键步骤：处理 C.2 和 C.3 的问题，修不了的写明原因；重跑两条命令；跑类型检查（见 7.2）；删临时目录；核对原型没被改；按四段格式写最终报告
- 验收：两条命令退出码 0；临时目录不存在；原型大小仍是 271429 字节

## 5. 依赖关系

| 任务 | 依赖于 | 原因 |
|------|--------|------|
| A.2 | A.1 | 要导入浏览器助手 |
| A.4 | A.1 | 要导入浏览器助手 |
| A 阶段验收 | A.1 到 A.4 | 工具齐了才能冒烟 |
| B.0 到 B.10 | A 阶段验收 | 文档要用截图和检查工具 |
| C.1 | B.0 到 B.10 | 全量检查要 11 份都在 |
| C.2、C.3 | C.1 | 评审要看修过一轮的版本和渲染好的图 |
| C.4 | C.2、C.3 | 要处理评审问题 |

并行任务清单：

- 第一批：A.1 和 A.3
- 第二批：A.2 和 A.4
- 第三批：B.0 到 B.10，共 11 个
- 第四批：C.2 和 C.3（C.3 内部三组并行）

```mermaid
flowchart LR
  A1["A.1 cdp.ts"] -->|被导入| A2["A.2 capture.ts"]
  A1 -->|被导入| A4["A.4 diagrams.ts"]
  A3["A.3 check.ts"]
  A2 -->|工具就绪| B["B.0 到 B.10"]
  A3 -->|工具就绪| B
  A4 -->|工具就绪| B
  B -->|送检| C1["C.1 全量检查"]
  C1 -->|修完一轮| C2["C.2 工具评审"]
  C1 -->|修完一轮| C3["C.3 文档评审"]
  C2 -->|问题清单| C4["C.4 清理与报告"]
  C3 -->|问题清单| C4
```

## 6. 关键文件与锚点

| 文件 | 锚点 | 为什么要看 |
|------|------|------------|
| 原型 `index.html`（只读） | CSS 7–861 行；界面 862–1307 行；脚本 1308–5221 行；数据定义在 1350–1480 行；点击分支在 3618–4560 行 | 全部需求的唯一事实源 |
| `docs/功能设计方案.md` | 5.1、5.2 两节 | 原型没有自动到点代码，06 的规则要参考这两节的文字 |
| `docs/前端设计文档.md` | 第一节页面总览 | 沿用 P0–P7 编号 |
| `docs/模块需求/_tools/capture.ts` | `Step` 的 12 种步骤 | 写配方时的唯一依据 |
| `docs/模块需求/_tools/check.ts` | 9 条检查项 | 文档合不合格以它为准 |

## 7. 验证

### 7.1 验收标准

- [ ] `docs/模块需求/` 下有 00 到 10 共 11 份文档，文件名与 3.1 一致。
- [ ] `bun docs/模块需求/_tools/check.ts` 退出码 0。
- [ ] `bun docs/模块需求/_tools/diagrams.ts` 退出码 0，所有图都能解析和渲染。
- [ ] 每份文档的截图、流程图、时序图数量达到 3.5 的下限。
- [ ] 每张截图都被执笔人逐张看过，并在输出里确认。
- [ ] 原型里每个 `data-act` 值都出现在至少一份文档的 covers 里。
- [ ] 禁用词命中数为 0。
- [ ] 工具代码评审的高严重度问题为 0。
- [ ] 文档评审的问题都已处理，或写明不修的原因。
- [ ] 临时目录 `C:\Users\n0tf0\.omp\tmp\jj-docs-*` 已删除。
- [ ] 原型没有被改：大小仍是 271429 字节，修改时间仍是 2026-11-25 08:54。
- [ ] `docs/` 下只多了 `模块需求/` 一个目录，两份旧文档的大小没变。

### 7.2 命令

工作目录都是 `D:/Project/jianjie-desktop-assistant`。

| 目的 | 命令 | 预期 |
|------|------|------|
| 截图 | `bun docs/模块需求/_tools/capture.ts` | 每张一行 `OK`，汇总无失败 |
| 单模块截图 | `bun docs/模块需求/_tools/capture.ts 03` | 只生成 `images/03-*.png` |
| 文档检查 | `bun docs/模块需求/_tools/check.ts` | `检查通过：11 份文档，…` |
| 图表校验 | `bun docs/模块需求/_tools/diagrams.ts --mermaid C:/Users/n0tf0/.omp/tmp/jj-docs-mermaid/node_modules/mermaid/dist/mermaid.min.js` | 结果表全部为通过 |
| 类型检查 | 见下方三条 | 退出码 0 |

类型检查在临时目录做，仓库里不留依赖：

```bash
T="C:/Users/n0tf0/.omp/tmp/jj-docs-check"
mkdir -p "$T/shots" && cp docs/模块需求/_tools/*.ts "$T/" && cp docs/模块需求/_tools/shots/*.ts "$T/shots/"
cd "$T" && echo '{"name":"jj-docs-check","private":true}' > package.json \
  && echo '{"compilerOptions":{"target":"ESNext","module":"ESNext","moduleResolution":"bundler","lib":["ESNext","DOM","DOM.Iterable"],"types":["bun-types"],"strict":true,"noEmit":true,"skipLibCheck":true},"include":["**/*.ts"]}' > tsconfig.json \
  && bun add -d bun-types && bun check
```

改了 `_tools` 里导出的函数以后，交付前都要跑一次这一条。这是用户的全局要求。

新行为的验证（证明工具真的能发现问题）：

| 输入 | 预期输出 |
|------|----------|
| `capture.ts --selftest` | 生成一张 2880×1800 的 PNG |
| 配方里写一个不存在的选择器 | 这一张报 `FAIL`，退出码 1 |
| 样例文档去掉一行图题 | `check.ts` 报「缺图题」 |
| 样例文档里写「组件」 | `check.ts` 报禁用词 |
| 样例 Markdown 里放一张缺 `end` 的时序图 | `diagrams.ts` 报错，退出码 1 |

## 8. 假设与应变

| 假设 | 不成立时怎么做 |
|------|----------------|
| Chrome 能在指定路径启动 | 换 Edge 路径。两个都不行就停下，报告实际路径 |
| `bun add mermaid@11` 能装上 | 改用 `curl -L` 从 `https://registry.npmmirror.com/mermaid/11/files/dist/mermaid.min.js` 下载单个文件。这个地址没有验证过，先试再用。还不行就在报告里把图表校验标成「未执行」，结构检查照常 |
| `dist/mermaid.min.js` 存在 | 在 `node_modules\mermaid\dist\` 里找 `mermaid` 开头的整包脚本 |
| 无界面模式下视频区能显示出画面 | 截图里视频区是黑的话，图注写明「无界面浏览器里视频不渲染」。不改原型 |
| 11 个写手同时跑浏览器没有压力 | 分两批跑，00–05 一批，06–10 一批 |
| 简报里的规则和代码一致 | 以代码为准。在该模块的 5.4 里记下差异，并在输出里报告 |
| 截图总量在 25MB 以内 | 超过就用 `--dpr 1.5` 重拍一遍 |
| `bun check` 在临时目录能跑通 | 跑不通就在报告里照实写输出，标成未通过 |

不做的决定，写在这里免得执行时反复：

- 截图只拍浅色主题。深色主题只在 02 里拍一张示意。
- 旧文档不改。新旧不一致的地方由 00 的第 6 节统一说明。
- 仓库 `README.md` 不改。入口在最终报告里告诉用户。
