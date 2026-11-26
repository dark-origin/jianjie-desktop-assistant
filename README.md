# 简颉桌面助手

健康办公桌面助手：定时提醒你休息、进入健康锁屏播放轻运动视频、管理今日任务。本仓库当前处于「需求定稿、实现未启动」阶段：10 个模块的需求文档已完成并经原型逐条核实，技术方案为 **Rust + Tauri v2 + Element Plus**。

## 核心理念

**核心功能和业务逻辑全部在 Rust 侧，Tauri 只做 UI 薄封装。**

判断标准：一个逻辑会因为「窗口关了」而丢失或出错吗？会，就必须放 Rust（例如提醒到点触发、稍后重弹、跨夜暂停窗口、勾选连带排序）。前端只做三件事：画界面、转发用户操作、接收后端事件。

## 文档入口

| 文档 | 内容 |
|---|---|
| `docs/模块需求/00-模块总览.md` | 从这里读起：模块地图、界面清单、原型现状 |
| `docs/模块需求/01…10-*.md` | 10 个模块的需求文档（图文、流程图、时序图） |
| `docs/模块需求/images/` | 真实运行截图（107 张） |
| `docs/前端设计文档.md` | 旧版前端设计（P0–P7 页面编号沿用） |
| `docs/功能设计方案.md` | 旧版功能方案（MyGo 技术栈部分已过时，业务描述仍可参考） |

需求文档每份的第 6 节是「做完后怎么检查」清单，实现验收以它为准。

## 目录结构（规划）

```text
src/                 前端：Vue 3 + Element Plus，薄 UI
  views/             界面组件，与模块文档一一对应
  stores/            Pinia，仅作 Rust 状态的镜像缓存，无业务判断
  api/               invoke 与 listen 的唯一封装出口
src-tauri/           后端：核心业务层
  src/domain/        纯 Rust 业务规则（不依赖 tauri，可独立单测）
  src/app/           Tauri 壳层：命令入口、托盘、热键、事件推送
  src/repo/          落盘层：JSON 配置与任务数据
docs/                需求文档（见上表）
```

详细规范（目录职责、模块 → 代码映射、命名、分层依赖方向、测试要求）全部集中在 `AGENTS.md`。

## 技术栈

- 后端：Rust + Tauri v2
- 前端：Vue 3 + Element Plus + Pinia + Vite
- 数据：本地 JSON 文件（`app_data_dir`），不引入数据库
- 包管理：前端用 bun，Rust 用 cargo

## 开发（实现启动后可用）

```bash
bun install                      # 安装前端依赖
bun tauri dev                    # 开发模式：前端热更新 + Rust 自动重编
bun tauri build                  # 打包发布版（Windows 默认 GNU 工具链）

bun check                        # 前端类型检查（vue-tsc）
bun run build                    # 生产构建冒烟
cd src-tauri && cargo test --offline
cd src-tauri && cargo clippy --offline --all-targets -- -D warnings

bun run dev                      # 另开终端：浏览器联调台 http://localhost:1420
bun run ui:cases                 # 89 条界面用例
bun run ui:regress               # 107 张截图回归（12 张任务栏配方已作废）
bun run ui:windows               # 17 条真机窗口用例（需 9223 调试端口，见下文）
```

真机用例与截图的完整前置见 `tools/ui-check/README.md`：启动应用前设置
`WEBVIEW2_USER_DATA_FOLDER` 与 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9223`。

## 参与贡献

1. Fork 本仓库
2. 新建功能分支
3. 提交代码（业务规则改动必须附带 `src-tauri/tests/` 下的用例）
4. 新建 Pull Request
