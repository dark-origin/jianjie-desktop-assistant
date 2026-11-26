# AGENTS.md — 本仓库的 AI 代理工作规则

本文件约束在本仓库工作的 AI 代理（实现、重构、评审、测试）。动手前必须读完本文件与《必读文档》引用的内容。本文件含两部分：代理行为规则与完整开发规范。

## 项目一句话

「简颉桌面助手」：健康办公桌面助手，Rust + Tauri v2 + Element Plus，**核心业务全部在 Rust，前端是薄 UI**。

## 必读文档（按顺序）

1. `README.md` — 项目定位、目录规划、核心理念。
2. `docs/模块需求/00-模块总览.md` — 模块地图与原型现状。
3. 你要改的模块对应的需求文档 `docs/模块需求/NN-*.md` — 该模块的**需求事实源**。其中第 5.2 节规则清单（R-NN-kK 编号）和第 5.4 节已知缺陷是验收依据。

## 需求冲突的处理

- 需求文档与代码原型不一致：以需求文档为准（文档已经过原型核实并记录差异）。
- 需求文档内部矛盾或缺失：停下询问，不要猜。补充的规则要在文档 5.2 补编号后才能实现。
- 模块文档第 5.4 节列的「原型没做完整的地方」是实现要求，不是要复刻的缺陷；按「需求」列的期望实现。

## 架构红线（违反即返工）

1. **业务规则只在 `src-tauri/src/domain/` 里**。前端 stores 只做三件事：`load()` 拉取、`dispatch()` 提交、`onEvent()` 更新镜像缓存。前端出现任何 if 业务判断（间隔换算、勾选连带、保存/取消语义、层级计算）都是越界。
2. **`domain/` 不 import tauri**。它是纯 Rust 库，所有规则必须能脱离窗口写单元测试。
3. **前端代码里不出现 `invoke`/`listen` 字面量**。所有通道调用集中在 `src/api/commands.ts` 和 `src/api/events.ts`。
4. **常驻逻辑必须活过窗口关闭**：提醒到点、稍后重弹、暂停窗口轮询（每 20 秒）在 Rust 侧跑，前端只听事件弹页面。
5. **数据落盘只经 `src-tauri/src/repo/`**，写入便携式存储根（开发态=项目根，打包态=程序目录，可用环境变量 `JIANJIE_HOME` 重定向）：配置在 `config/`（YAML），数据在 `data/`（SQLite 库、媒体），运行时缓存在 `cache/`；前端不直接碰文件。
6. **前端禁止业务性定时器**：`setInterval`/`setTimeout` 只许用于 UI 动画和倒计时显示（时长由事件载荷给出），轮询业务状态一律在 Rust。

---

# 开发规范

## 1. 分层与依赖方向

```text
views → stores → api → (Tauri IPC) → app/commands → domain → repo
```

规则（只有这一条依赖方向，禁止反向）：

| 层 | 允许引用 | 禁止引用 |
|---|---|---|
| `src/views/` | stores、components、Element Plus | api 直接调用、tauri API |
| `src/stores/` | api、自身状态 | views、任何业务 if 判断 |
| `src/api/` | tauri 的 invoke/listen | stores、views、业务逻辑 |
| `app/commands/` | domain、repo、events | 前端任何东西 |
| `domain/` | 标准库 + serde 等纯工具库 | tauri、app、repo、网络 |
| `repo/` | domain 的类型、serde_json | tauri、app、commands |

`domain/` 是纯 Rust：规则验证不启动窗口、不读文件（数据由调用方传入，返回结果或新状态）。这样每条 R-NN-kK 规则都能写成 `assert!` 单测。

## 2. 目录职责与业务映射（模块 → 代码）

需求文档编号 NN 与代码位置的固定映射。新增功能先在需求文档立项，再按此表落位。

### 2.1 前端 `src/`

| 模块（文档） | views | store | 主要界面件 |
|---|---|---|---|
| 01 托盘任务栏与窗口 | `layouts/DockBar.vue`、`layouts/BlankLayout.vue` | —（托盘在 Rust） | `WinFrame.vue` |
| 02 设置中心框架/常规/锁屏/数据 | `views/settings/SettingsWindow.vue`、`TabGeneral.vue`、`TabLock.vue`、`TabData.vue` | `useSettingsStore` | 操作栏、热键录入框 |
| 03 提醒管理 | `views/settings/TabReminders.vue` | `useRemindersStore` | 提醒列表、编辑器 |
| 04 内容库 | `views/settings/TabVideo.vue`、`TabBackground.vue` | `useLibraryStore` | 卡片栅格、详情面板 |
| 05 今日任务模板 | `views/settings/TabTodayTpl.vue` | `useTemplatesStore` | 追加模板弹窗 |
| 06 提醒调度 | 无界面（听事件） | `useSchedulerStore` | 只收 `scheduler://` 事件 |
| 07 提醒页面与提示条 | `views/pages/PopupPage.vue`、`PrelockPage.vue` | `useSchedulerStore`（共享） | `ToastStack.vue`、提醒卡 |
| 08 健康锁屏 | `views/player/LockScreen.vue` | `usePlayerStore` | 视频舞台、预览条、任务面板 |
| 09 计划任务看板 | `views/board/BoardWindow.vue` | `useBoardStore` | 分组列、任务卡 |
| 10 今日任务 | `views/today/TodayWindow.vue` | `useTodayStore` | 清单行、详情弹窗 |

共享组件只放三种：`TaskTree.vue`（09/10/05 三处共用的任务树行）、`MdEditor.vue`（卡片 ⇄ Markdown 双向块）、`ConfirmDialog.vue`。再出现第四个跨模块组件前先问：它能不能归入某个模块目录。

### 2.2 后端 `src-tauri/src/`

| domain 文件 | 业务范围 | 对应需求规则 |
|---|---|---|
| `model.rs` | 全部数据结构：`AppConfig`、`Reminder`、`TaskNode`、`Lane`、`LibraryItem`、`PauseState` | 各文档 5.2 的字段类规则 |
| `settings.rs` | 保存/应用/取消三语义、还原范围、热键校验、稍后选项增删、重置范围 | R02-* |
| `reminder.rs` | 间隔换算（5–180 分钟）、时段、提前时间、默认值、类型不可改 | R03-* |
| `scheduler.rs` | 到点判定、暂停三来源、跨夜窗口、20 秒轮询、稍后重弹、错过处理 | R06-* |
| `task_tree.rs` | 勾选连带、完成排序、层级增减（≤3 级）、子任务删除 | R09-*、R10-*、R05-* |
| `markdown.rs` | Markdown ⇄ 任务树，三套方言（模板/看板导入/导出） | R05-*、R09-* |
| `library.rs` | 默认锁屏视频改绑（重扫后校正）、背景随机不重复、搜索过滤、删除级联 | R04-* |

| app 文件 | 职责 | 上限 |
|---|---|---|
| `commands/settings_cmd.rs` 等 | 参数收发、一行调 domain | 每个 command 函数 ≤15 行 |
| `tray.rs`、`hotkeys.rs`、`events.rs` | 系统交互与事件推送 | 只翻译系统 API，不含规则 |
| `media.rs` | 音视频播放、提示音、封面截取 | 同上 |
| `library_scan.rs` | 内容目录扫描：清单、时长解析、缩略图封面缓存 | 只做 IO 与缓存，不含领域规则 |
| `single_instance.rs` | 单实例守卫：命名互斥量，第二个实例启动即退出 | 只做系统 API 调用 |

| repo 文件 | 管的存储 |
|---|---|
| `paths.rs` | 存储根解析与 `config/`、`data/`、`cache/` 目录布局 |
| `config_repo.rs` | `config/settings.yml`（设置 + 提醒列表 + 内容目录 `contentDir`） |
| `task_repo.rs` | `config/templates.yml`（模板；看板与今日已移 SQLite） |
| `db_repo.rs` | `data/jianjie.db`（SQLite：看板 board、今日清单 today 两域文档表） |
| `noise_store.rs`（app 层） | `config/noise.yml`（声源索引）+ `data/noise/`（音频本体） |

内容库不落盘：由内容目录扫描（`app/library_scan.rs`）填充内存 `Library`，条目 id 与标题取自文件名，时长解析自 MP4/WebM 元数据，封面用同目录同名 sidecar 图片或 Windows Shell 缩略图（缓存于 `cache/covers/`）；内容目录默认 `<root>/data/content`，可由设置里的 `contentDir` 覆盖。

落盘规则：配置类写入必须「写临时文件 + 原子改名」，写前留一份 `.bak`；单文件损坏时从 `.bak` 恢复并告警。SQLite 自带事务与 WAL，不额外做 `.bak`。默认种子数据由 `domain/seed.rs` 权威提供，首次启动 Rust 自行播种。

## 3. 命名规范

| 对象 | 规则 | 示例 |
|---|---|---|
| Rust 文件/模块 | snake_case | `task_tree.rs` |
| Rust 类型 | PascalCase，名词 | `TaskNode`、`PauseState` |
| Rust 函数 | snake_case，动词开头 | `toggle_with_children`、`apply_pause_window` |
| Tauri command | `动词_宾语`，与需求文档 covers 动作名对齐 | `save_settings`、`append_template` |
| Tauri 事件 | `域://动作`，kebab-case | `scheduler://reminder-due`、`tasks://today-changed` |
| 前端文件（非组件） | camelCase | `useBoardStore.ts` |
| Vue 组件文件 | PascalCase，与组件同名 | `DockBar.vue` |
| Pinia store | `useXxxStore`，每模块一个 | `useRemindersStore` |
| TS 类型/枚举 | PascalCase；枚举值跟随需求文档的取值原文 | `PauseSource.Manual` |

命名以需求文档用词为准：文档写「分组」就不叫 `lane` 之外的别名；内部标识符可用英文，注释和事件载荷里的展示文案用中文。

## 4. 代码规范（细化）

### 4.1 通用

- 标识符只用 ASCII；注释用中文，写业务意图（为什么），不复述语法（做什么）。
- 导出的函数、类型、command 必须有文档注释；公共数据结构每个成员一行注释，写它在界面上的含义。
- 单函数 ≤80 行；command 函数 ≤15 行；嵌套不超过 3 层。
- 数字上限必须来自需求文档并写成常量：`const MAX_TASK_DEPTH: u8 = 3;`，禁止裸写 `3`。
- 时间量统一存分钟或秒（按需求文档单位），换算函数只写在 domain 一处。

### 4.2 Rust

- 错误处理：`domain/` 返回 `Result<T, DomainError>`，`DomainError` 带业务码和中文消息（界面上直接可展示）；禁止 `unwrap()`/`expect()` 出现在非测试代码；repo 层 IO 错误转成带文件路径的 `DomainError`。
- 状态修改函数风格：`fn toggle(&self, state: &mut TaskState, id: TaskId) -> Vec<TaskEvent>`——输入旧状态、原地改、返回事件列表（给前端广播用）。
- 禁止 `unsafe`；禁止在 domain 里用 `std::thread::spawn`（并发统一在 app 层的 tauri async runtime 里）。
- clippy 全开，`cargo clippy -- -D warnings` 必须干净；rustdoc 示例优先写成单测。

### 4.3 TypeScript / Vue

- `strict: true`；禁止 `any`，需要放宽用 `unknown` + 收窄。
- stores 里禁止出现业务分支。合法的 store 方法只有三种形态：
  - `load()`：invoke 拉取并整体替换 state；
  - `dispatch(action, payload)`：invoke 提交，用返回值整体替换 state（Rust 返回什么就存什么，前端不二次加工）；
  - `onXxxEvent()`：订阅 `api/events.ts` 的事件并替换对应字段。
- 组件 props 用 `defineProps<T>()` 类型式声明；事件用 `defineEmits` 具名；禁止 `this`（一律 setup 语法）。
- Element Plus 只用于表单控件、弹窗、消息类组件；任务栏、锁屏、托盘菜单、提醒页等自绘界面手写，不套组件库布局。
- 样式：全局变量在 `styles/theme.css`（浅/深两套 CSS 变量），组件内用变量，不写死颜色值；Element Plus 主题覆写集中在 `element-overrides.scss`。

### 4.4 数据契约

- command 的入参和返回值在 `domain/model.rs` 定义一次，经 serde 派生给前端；前端在 `src/api/types.ts` 用 `tauri-specta` 生成或手工镜像，禁止两边各写一套语义不一致的类型。
- 事件载荷只带「变化后的完整数据」或「变化字段 + 新值」，不带指令；前端收到后只更新缓存，不触发业务。

## 5. 测试规范（测试用例目录与编写规则）

所有测试用例规格独立放在 `docs/测试用例/` 目录（实现后翻译成代码级测试，该目录同时保存用例状态勾选）。每个模块一份 `NN-模块名.md`，与需求文档一一对应。

### 5.1 用例编号与类型

编号 `TC-NN-<类型>-<序号>`，编号在文件内从 1 连续：

| 类型 | 含义 | 对应 |
|---|---|---|
| `U` | 单元用例，测单个函数 | 需求文档 5.2 的一条规则 R-NN-kK |
| `F` | 流程用例，从入口到产出串起完整业务链（含落盘） | 需求文档第 3 节主流程/分支、第 4 节时序图 |
| `B` | 边界用例，上限/下限/空值/非法输入 | 每个数字上限必须有反例 |

### 5.2 用例格式

每个用例一张小表，字段：对应规则（必填，编号必须真实存在）、层级（`unit`/`flow`/`repo`/`e2e`）、数据（真实/mock）、前置、步骤（可直接照做的操作序列）、预期（可观察的断言）。

### 5.3 数据规则：默认真实，mock 例外

- **默认用真实数据**，共用原型默认基准：提醒 r1–r5、视频 v1–v5、看板分组 l1–l5 与任务 t1–t10、今日清单 n1–n4（n1 带两子任务、n2 已完成）、模板 tp1–tp3、默认配置（浅色、右下弹窗、休息 20 分钟、稍后 1/3/5/10/15）。
- 只有真实数据造不出来的场景（如电脑睡眠错过提醒）才用 mock，必须写明 mock 的是哪一段。

### 5.4 覆盖要求

1. 5.1 的每个按钮/设置项 ≥1 条；5.2 每条规则 ≥1 条 U 或 B。
2. 第 3 节主流程、第 4 节时序图各 ≥1 条 F；F 不允许只测单个函数。
3. 每个数字上限（3 级、80 字、5–180 分钟、6 个稍后选项、24 字分组名）≥1 条 B。
4. 数量下限：每模块 ≥15 条，其中 F ≥3、B ≥3；06 ≥25 条。
5. 00 总览不出用例，跨模块流程归主模块。

### 5.5 实现阶段的翻译

`U`/`B` → `src-tauri/tests/` 的 `cargo test`（测试名 `rule_<编号小写>`，如 `rule_r03_05_disabled_not_fire`）；`F` → Rust 集成测试 + 人工核对；`repo` → 临时目录真实读写含损坏恢复；`e2e` → 人工执行记入报告。用例通过后在用例文档打勾 `- [x]`。

## 6. 提交与交付

- 一次提交对应一个模块或一个完整修复，信息格式 `NN: 摘要`（NN 为模块编号或 `all`）。
- 交付报告必须包含：改动文件清单、跑过的验证命令与关键输出、未修项及原因。
- 需求文档是定稿产物：发现文档错误先报告，经确认后修订文档再改代码，禁止「按我理解的改」。

---

# 代理执行规则（收尾）

## 验证要求（交付前必跑）

| 改动 | 命令（Rust 命令在 `src-tauri/` 下） |
|---|---|
| Rust 业务规则 | `cargo test` + `cargo clippy -- -D warnings`（新增规则必须有对应用例） |
| 前端类型 | `bun check` 或 `vue-tsc --noEmit` |
| 全部 | `bun tauri dev` 启动冒烟，手动过一遍该模块文档第 6 节检查清单 |

验证输出贴进交付报告；没跑过的检查不得声称通过。

## 禁止

- 禁止改 `docs/模块需求/`（需求文档是定稿产物；确需修订先提出来）。
- 禁止引入数据库、状态管理之外的重依赖（存储用 `config/*.yml` + `data/jianjie.db` SQLite；新增依赖须用户确认）。
- 禁止执行 `git add`/`git commit`，提交由用户完成。
- 临时文件写 `C:\Users\n0tf0\.omp\tmp\` 下的独立子目录，任务结束删除。
