# 看板：修复真实拖放 + 分组固定单行 + 组内拖动调层级与顺序

总任务点：11

## Context

用户在 `start-dev.bat` 开发窗口里发现：分组拖动排序、任务跨分组移动都不起作用；同时要求分组固定单行、组内任务可拖动调整层级与顺序。

根因已查实：Tauri 在 Windows 上默认接管拖放，页面内 HTML5 拖放只触发 `dragstart`，不触发 `dragover`/`drop`（Tauri 维护者结论：必须给窗口配 `dragDropEnabled: false`，二者互斥，见 tauri-apps/tauri#13171）。本仓库没有任何 `dragDropEnabled` 配置，也没有使用 Tauri 的文件拖放事件（全仓无 `onDragDropEvent`）。此前所有拖动验证都用合成 `DragEvent`，绕过了这一层，所以代码存在但真实鼠标不可用。

已确认的决定（用户选定）：
- 组内拖动：放到某行上方/下方 → 与该行**同级**并插在其前/后；放到分组空白区 → 成为一级任务追加末尾；超过三级不允许投放。
- 手动拖动与「未完成在前、已完成在后」冲突时：**完成排序优先**（拖动后仍按完成状态稳定重排）。
- 分组固定单行：**彻底移除**「分组行数」概念（工具栏按钮、设置字段、行数命令、分组行号）；旧存档里的行数字段读取时忽略。
- 跨分组移动语义保持已实现的行为：被拖任务成为目标分组一级任务，插在悬停行所属一级任务树之前/之后。

范围边界：不改 `docs/模块需求/`（仓库红线，修订文本在交付报告里提出）；`bun run ui:cases` 因浏览器联调台无后端而整体不可用，不作为验收门槛。

## Approach

### 第 1 步：让真实拖放生效（独立，先做）

- `src-tauri/tauri.conf.json` 的 `"label": "board"` 窗口（第 42–55 行）加一行 `"dragDropEnabled": false`。其他窗口不加。
- 验证：改完后真实鼠标拖动分组手柄能换位（见「验证」V1）。

### 第 2 步：Rust 移除行数概念（一个执行者顺序完成，强耦合）

**`src-tauri/src/app/commands/task_shared.rs`**
- 删除 `DEFAULT_BOARD_LINES`、`MAX_BOARD_LINES`、`default_board_lines`。
- `LaneData`：删除字段 `row`。`LaneData::empty` 签名改为 `pub fn empty(id: Id, name: impl Into<String>, color: impl Into<String>) -> Self`。
- `BoardData`：删除字段 `lines`；`Default` 实现只剩 `lanes: Vec::new(), lane_width: DEFAULT_LANE_WIDTH`；删除 `row_count()`。
- `LaneView` 删除 `row`，`BoardView` 删除 `lines`；`board_view` 不再输出这两个字段。

**`src-tauri/src/domain/seed.rs`**
- 删除 `DEFAULT_BOARD_LINES`（第 25 行）与看板种子的 `"lines"` 键（第 175 行）。
- `lane` 辅助函数签名改为 `fn lane(id: &str, name: &str, color: &str, folded: bool, tasks: Vec<Value>) -> Value`，删掉 `row` 形参与 `"row"` 键；四处调用去掉行号实参。

**`src-tauri/src/app/commands/board_cmd.rs`**
- 删除 `even_distribute`、`board_lines` 命令及其全部调用。
- `import_board`：新分组不再设行号，去掉 `row` 与 `even_distribute` 调用。
- `apply_group_draft`、`lane_create`：调用新的 `LaneData::empty(id, name, color)`。
- `move_lane` 签名改为 `pub fn move_lane(board: &mut BoardData, id: &Id, index: f64) -> bool`：按 id 找到下标，`remove` 后 `insert((index.round().max(0.0) as usize).min(board.lanes.len()), lane)`；找不到返回 `false`。
- `lane_move` 签名改为 `pub fn lane_move(app: AppHandle, id: String, index: f64) -> Result<Value, CommandError>`：成功后只弹 `task_shared::toast(&app, None, "分组已排序", "看板会按新的顺序排列。")` 再 `publish`；`move_lane` 返回 `false` 时 `snapshot`。删除按行号区分提示文案的逻辑。

**`src-tauri/src/app/mod.rs`**
- `generate_handler!` 删除 `commands::board_cmd::board_lines`，注释计数 `29` 改 `28`。

**设置侧同步移除**
- `src-tauri/src/domain/model.rs`：`AppConfig` 删除 `board_lines` 字段与默认值行。
- `src-tauri/src/domain/settings.rs`：删除 `MIN_BOARD_LINES`、`MAX_BOARD_LINES`、`CancelOutcome.board_lines` 及其在 `cancel` 里的赋值、`normalize_config` 里的 clamp 行、`validate_config` 里的 `board-lines` 校验块。
- `src-tauri/src/app/commands/settings_cmd.rs`：删除 `write_board_lines`、取消设置时对它的调用、演示导入样例里的 `board_lines: 3`。
- 兼容性：全仓无 `deny_unknown_fields`，旧 `todo.yml` 的 `lines`/`row`、旧 `settings.yml` 的 `boardLines` 在反序列化时被忽略，再次写入即消失，无需迁移代码。

**Rust 测试同文件内处理**
- `src-tauri/tests/rule_r09.rs`：`rule_r09_03_rows_limit` 改写为 `rule_r09_03_legacy_lines_and_row_are_ignored`：用含 `"lines": 3` 与某分组 `"row": 2` 的 JSON `parse_board`，断言成功且能 `move_lane(&mut board, &"l1".to_string(), 1.0)`。删除对 `DEFAULT_BOARD_LINES`/`MAX_BOARD_LINES` 的导入。
- `src-tauri/tests/cmd_task_test.rs`：`board_rows_distribute_and_move_between_rows` 改写为 `board_move_lane_reorders_in_single_row`（四分组、`move_lane(l1, 2.0)` → `["l2","l3","l1","l4"]`；`move_lane(l1, 9.0)` → l1 在末尾）；删除 `board_move_lane_into_empty_row_succeeds`；第 641 行附近用 `row_count()` 取行号的夹具构造去掉 `row` 参数。
- `src-tauri/tests/commands_settings_test.rs`：删除 `settings_cancel_rewrites_board_lines`。
- `src-tauri/tests/domain_settings_test.rs`：删除夹具与断言里的 `board_lines`（第 270、284、292、382、384、404、412 行）及 `MAX_BOARD_LINES` 导入；`cancel_restores_saved_config_reminders_and_board_lines` 改名为 `cancel_restores_saved_config_and_reminders`。
- `src-tauri/tests/domain_test.rs`：删除第 26 行断言。
- 验证：`cargo test --offline` 全绿，`cargo clippy --offline --all-targets -- -D warnings` 无警告。

### 第 3 步：前端单行（与第 2 步并行；`contract.ts` 与 `BoardWindow.vue` 之后由第 4 步继续改，必须等本步完成）

**`src/api/types.ts`**
- `AppConfig` 删除 `boardLines`；`LaneView` 删除 `row`；`BoardView` 删除 `lines`。

**`src/api/contract.ts`**
- `COMMAND_GROUPS.board` 删除 `'board-lines'`。

**`src/views/board/BoardWindow.vue`**
- 删除 `LINE_OPTIONS`、`setLines`、工具栏里 `data-act="board-lines"` 的 `seg` 整块（含 `aria-label="分组排列行数"`）。
- `columns` 改为「分组 id → 在 `lanes` 里的下标 + 1」的 `Map`；`columnCount` 改为 `Math.max(1, lanes.value.length)`。
- 删除 `rowPeers`、`nearestRow`。
- `DropHint` 改为 `{ index: number; laneId: string; side: 'before' | 'after'; tail: boolean }`（删 `row`）。
- `hoverLane(payload)`：`const base = lanes.value.findIndex(l => l.id === payload.id)`；被拖分组是自己时清提示；否则 `index = side==='before' ? base : base+1`，`tail = side==='after' && base === lanes.value.length-1`。
- `hoverBlank(clientX)`：只在 `lanes.value` 里按分组中心 X 找最近分组，落点在其左/右半区；落点是自己时按末尾处理（`index = lanes.value.length`，`laneId` = 最后一个非自己的分组，`tail: true`）。
- `onLanesDragOver`/`onLanesDrop` 调用改为 `hoverBlank(event.clientX)`。
- `commitDrop`：同位置判定改为「被拖分组当前下标 === `hint.index` 或 === `hint.index - 1` 时跳过」；否则 `run('lane-move', { id, index: hint.index })`。
- `laneStyle` 删除 `gridRow`，`gridColumn: String(columns.value.get(lane.id) ?? 1)`。
- 模板：`#lanes` 删除 `:data-lines` 与 `:data-drop-row`，保留 `:data-drop-index`、`--lane-cols`、`--lane-w`。
- 文件头注释里 `[data-act="board-lines"]` 字样删掉。
- 验证：`bun check` 无错误。

**`src/styles/board-lines.css`**
- 删除 `#lanes[data-lines="2"]`、`#lanes[data-lines="3"]`、两条 `[data-lines] .lane-body` 规则、`#lanes .lane:only-child`；新增无条件 `.lane-body { min-height: 0 }`；头注释改为「看板分组固定单行与拖动反馈」。`src/main.ts` 的导入保持不变。
- `.lanes` 已有 `overflow-x: auto`，单行放不下时横向滚动。

**`tools/ui-check/cases/09.ts`**
- 删除 `laneRow` 辅助函数。
- 「行数在 1/2/3 行之间按分组顺序平均分配」改为「分组固定单行排列」：断言不存在 `[data-act="board-lines"]`，四个 `article.lane` 的 `style.gridColumn` 依次为 `1..4`，`#lanes.scrollWidth >= #lanes.clientWidth`。
- 「拖动分组支持行内换序、跨行插入且不替换」里 `laneMove` 调用改为 `(id, index)`，删除 `gridRow === '2'` 断言，改为断言 `l1` 的 `style.gridColumn === '1'`。
- 该用例集在浏览器模式下不可运行（无后端），只保证语法与断言正确。

### 第 4 步：组内拖动调层级与顺序（依赖第 2、3 步完成）

**`src-tauri/src/domain/task_tree.rs`** 新增（无等价函数）：
```rust
/// 把一棵子树插到「anchor 所在位置」的同级列表里：与目标层级的那个节点同级，插在它前/后。
/// level 小于 anchor 层级时，目标节点是 anchor 在该层级上的祖先；插在祖先之后即落在祖先整棵树之后。
pub fn place_beside(
    tasks: &mut Vec<TaskNode>,
    subtree: TaskNode,
    anchor: &Id,
    before: bool,
    level: u8,
) -> Result<(), DomainError>
```
- `level` 先 `clamp(1, MAX_TASK_DEPTH)`。
- 深度校验：`subtree.subtree_depth() + level - 1 > MAX_TASK_DEPTH` → `Err(DomainError::new(ERR_TASK_DEPTH_LIMIT, format!("任务最多 {MAX_TASK_DEPTH} 级")))`，不动 `tasks`。
- 递归实现 `fn insert_beside(nodes: &mut Vec<TaskNode>, subtree: TaskNode, anchor: &Id, before: bool, level: u8, depth: u8) -> bool`：
  - `depth == level`：找第一个满足「`node.id == *anchor` 或 `find_task(&node.children, anchor).is_some()`」的下标 `i`；找不到返回 `false`；否则 `set_subtree_depth(&mut node, depth)` 后 `nodes.insert(if before { i } else { i + 1 }, node)`，返回 `true`。
  - `depth < level`：找第一个「自己是 anchor 或其子树含 anchor」的子节点，对它的 `children` 递归（`depth + 1`）；找不到返回 `false`。
- 根层调用返回 `false` 时 `Err(task_not_found())`；成功后 `normalize_after_move(tasks)`（完成排序优先由此保证）。

**`src-tauri/src/app/commands/board_cmd.rs`**
- `MovedTask` 增加变体 `Unchanged`（「位置没变化，不提示」）；现有 `todo_move` 的 `match` 补上该分支走 `snapshot`。
- 新增纯函数：
```rust
pub fn reorder_task_in_lane(
    board: &mut BoardData,
    lane_id: &Id,
    task_id: &Id,
    anchor_id: &Id,
    before: bool,
    level: u8,
) -> Result<MovedTask, CommandError>
```
  - 分组不存在、`task_id` 或 `anchor_id` 不在该组、`task_id == anchor_id` → `Ok(MovedTask::Missing)`。
  - 防御性校验（改写前）：`forest_of` 后取被拖节点，若其子树内含 `anchor_id` → `Ok(MovedTask::Missing)`；深度 `subtree_depth() + level.clamp(1,3) - 1 > 3` → `Err(CommandError::from(DomainError::new(task_tree::ERR_TASK_DEPTH_LIMIT, "任务最多 3 级")))`。
  - 记录 `let before_tasks = board.lanes[i].tasks.clone()`，走 `rewrite_tasks`：`take_subtree(forest, task_id)` 后 `place_beside(forest, subtree, anchor_id, before, level)?`。
  - 改写后 `lane.tasks == before_tasks` → `Unchanged`，否则 `Moved { title, target: 分组名 }`。
- 新增命令：
```rust
#[tauri::command]
pub fn todo_reorder(
    app: AppHandle,
    lane_id: String,
    task_id: String,
    anchor_id: String,
    before: bool,
    level: f64,
) -> Result<Value, CommandError>
```
  - 先 `load_board` 只读判定「分组存在、两个任务都在组内、`task_id != anchor_id`」，不满足直接 `snapshot`（避免空操作抬版本号）。
  - `level.round().clamp(1.0, 3.0) as u8`；`Moved` 时 toast `("任务已移动", format!("{title} · 第 {level} 级"))` 并 `publish`；其余 `snapshot`。
- `src-tauri/src/app/mod.rs` 注册 `commands::board_cmd::todo_reorder`，计数 `28` 改 `29`。
- `src/api/contract.ts` 的 `board` 组在 `'todo-move'` 后加 `'todo-reorder'`。

**Rust 测试**
- `src-tauri/tests/domain_task_tree_test.rs` 新增 4 条：`place_beside_matches_target_row_level`（放到一个二级行之后 → 变二级并成为其后一个同级）、`place_beside_after_low_level_ancestor_lands_after_whole_tree`（anchor 是三级行、level=1 → 插到它一级祖先整棵树之后）、`place_beside_rejects_too_deep`（两层子树放到三级 → `ERR_TASK_DEPTH_LIMIT`，清单不变）、`place_beside_missing_anchor_is_error`。
- `src-tauri/tests/cmd_task_test.rs` 新增 2 条：`board_reorder_task_moves_within_lane_and_keeps_completed_last`（未完成任务拖到已完成任务之前后位于其前；已完成任务拖到最前仍排在末尾）、`board_reorder_task_anchor_in_own_subtree_is_noop`。

**`src/views/board/BoardWindow.vue`**
- `import { MAX_TASK_DEPTH, TASK_DRAG_TYPE } from '../../api/contract'`。
- `TaskDropHint` 改为：
```ts
interface TaskDropHint {
  mode: 'inlane' | 'cross';
  laneId: string;
  index: number;        // 仅 cross：目标分组一级任务插入下标
  anchorId: string;     // 横线贴在哪一行
  side: 'before' | 'after';
  level: number;        // 仅 inlane：落点层级
}
```
- 新增 `function subtreeRange(lane: LaneState, taskId: string): { start: number; end: number; depth: number } | null`：起点为该任务下标，`base = tasks[start].level`，向后连续取 `level > base` 的行到 `end`；`depth = max(level in [start,end]) - base + 1`。
- `canDropTaskIn(laneId)` 去掉「必须跨组」条件：`taskDrag` 非空、分组存在且 `mode === 'card'`。
- `hoverTaskRow(laneId, taskId, event)`：
  - 同组（`laneId === drag.laneId`）：取 `subtreeRange(lane, drag.id)` 与悬停行下标 `hovered`；`hovered` 在 `[start, end]` 内 → `rejectTaskDrop(event)`；`level = lane.tasks[hovered].level`；`level + depth - 1 > MAX_TASK_DEPTH` → `rejectTaskDrop(event)`；否则 `setTaskHint({ mode: 'inlane', laneId, index: -1, anchorId: taskId, side, level })`。
  - 跨组：保持现有逻辑（`rootOfTask`、`index`、`after` 时 `anchorId = root.lastId`），`mode: 'cross'`、`level: 1`。
  - `side` 仍按悬停行矩形上/下半区判定。
- `hoverTaskBlank(laneId, event)`：跨组保持现状（`mode: 'cross'`，`index` = 一级任务数，`anchorId: ''`，`side: 'after'`，`level: 1`）；同组时 `mode: 'inlane'`，`anchorId` = 该组最后一条一级任务的 id，`side: 'after'`，`level: 1`。
- `commitTaskDrop(laneId)`：`hint.mode === 'inlane'` → `run('todo-reorder', { laneId, taskId: drag.id, anchorTaskId: hint.anchorId, before: hint.side === 'before', level: hint.level })`；`cross` → 现有 `todo-move`。落点分组与当前分组不一致时放弃（保留现有校验）。
- `src/views/board/LaneColumn.vue` 的 `taskHint` prop 类型同步加上 `mode` 与 `level`（结构类型，与上面一致）；其余逻辑不变。
- 验证：`bun check` 无错误。

## Critical files & anchors

- `src-tauri/tauri.conf.json` 第 42–55 行：`board` 窗口条目，加 `dragDropEnabled: false`。
- `src-tauri/src/app/commands/board_cmd.rs`：`move_lane`/`lane_move`（约 278–303、526–557 行）改单行签名；`MovedTask` 与 `todo_move`（约 304–372、642–680 行）加 `Unchanged`；同文件新增 `reorder_task_in_lane`/`todo_reorder`。
- `src-tauri/src/domain/task_tree.rs`：`take_subtree`/`place_as_root` 之后新增 `place_beside` 与 `insert_beside`，复用 `set_subtree_depth`、`normalize_after_move`、`find_task`。
- `src/views/board/BoardWindow.vue`：`DropHint`/`hoverLane`/`hoverBlank`/`commitDrop`/`laneStyle`/`columns` 改单行；`TaskDropHint`/`canDropTaskIn`/`hoverTaskRow`/`hoverTaskBlank`/`commitTaskDrop` 加组内模式。
- `src-tauri/src/domain/settings.rs` 第 48–50、372、390、481、546–550 行与 `settings_cmd.rs` 第 305–314、484、502–506 行：移除 `board_lines`。

## Verification

前置（每次启动都用隔离存档，避免污染用户数据；1420 可能被其它项目占用，固定用 1422）：
```bash
mkdir -p C:/Users/n0tf0/.omp/tmp/board-fix/{home,uidir,shots}
export JIANJIE_HOME=C:/Users/n0tf0/.omp/tmp/board-fix/home \
       WEBVIEW2_USER_DATA_FOLDER=C:/Users/n0tf0/.omp/tmp/board-fix/uidir \
       WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9223
bunx tauri dev --config '{"build":{"beforeDevCommand":"bun run dev --port 1422 --strictPort","devUrl":"http://localhost:1422"}}'
```
启动后首次打开看板若分组为空（存档初始化竞态），用 CDP `Page.reload` 重载看板窗口一次。

**V1 真实鼠标拖动（第 1 步后立即做，是全部拖动功能的前提）**
- 用 `computer` 的 `computer.windows()` 找到标题含「计划任务看板」的窗口，`win.drag([[x1,y1],[x1+24,y1],[x2,y2]])` 把 `l1` 的六点手柄拖到 `l3` 右半区。后台拖动未触发 HTML5 拖动时改用 `{ takeover: true }` 重试一次。
- 经 CDP 读 `[...document.querySelectorAll('#lanes article.lane')].map(n => n.dataset.lane)`，预期由 `l1,l2,l3,l4` 变为以 `l2,l3,l1` 开头。
- 同法把「完成看板拖拽交互」卡片拖到「本周交付」任一任务的上半区，预期 `l2` 的任务序列以 `t1` 开头、`l1` 只剩 `t5`。
- 若真实拖动仍不触发 `dragover`，停止并在报告里给出 `Input.setInterceptDrags` 的原始输出，不要改回合成事件冒充通过。

**V2 单行布局**：CDP 断言不存在 `[data-act="board-lines"]`；四个分组 `style.gridColumn` 为 `1..4`、无 `style.gridRow`；`#lanes.scrollWidth > #lanes.clientWidth`；窗口宽 1180 时出现横向滚动条。
**V3 旧存档兼容**：往隔离 `config/todo.yml` 的 `board` 手工加回 `lines: 3` 与某分组 `row: 2`，重启后看板正常显示为单行，再拖动一次分组后文件里不再出现这两个键。
**V4 组内拖动（真实鼠标）**：
- 把 `t5`（一级）拖到 `t2`（二级）下半区 → `t5` 变二级并紧跟 `t2` 之后（`data-level="2"`）。
- 把 `t2` 拖到 `t1` 上半区 → `t2` 升为一级并排在 `t1` 之前。
- 把 `t1`（带三级子任务的树）拖到任一三级行上 → 光标为不可放置、无横线、松手数据不变。
- 把 `t2` 拖到自己子树内的行 → 数据不变。
- 勾选 `t5` 后把它拖到 `t1` 之前 → `t5` 仍排在同级未完成任务之后（完成排序优先）。
- 每步后用 CDP 读 `[data-lane="l1"] .task` 的 `data-task/level` 序列核对。
**V5 跨组与拒绝路径回归**：沿用上一轮的 CDP 探针判据（跨组带子树、Markdown 分组拒绝、同组旧用例改为「组内拖动」、空白区追加、Esc 取消、分组拖动换位），全部通过；探针脚本放 `C:/Users/n0tf0/.omp/tmp/board-fix/`，结束后删除。
**V6 自动化检查**：`cd src-tauri && cargo test --offline`、`cargo clippy --offline --all-targets -- -D warnings`、仓库根 `bun check`。
**V7 截图**：V1/V4 过程中各截一张（拖动中含落点横线、松手后），存 `.screenshots/<时间戳>/`；由具备看图能力的评审者核对对齐与落点态，执行者若无图像输入则用 DOM 几何与 `getComputedStyle(el,'::after')` 断言替代并在报告注明。

## Assumptions & contingencies

- 跨组移动仍为「变成目标组一级任务、相对悬停行的根树前后」，与组内「跟随目标行层级」不同；这是两次分别确认的结果，如需统一为「跨组也跟随目标行层级」，把 `hoverTaskRow` 跨组分支改为同样输出 `mode: 'inlane'` 并让 `todo-move` 走 `place_beside` 即可。
- 完成排序优先意味着：已完成的任务无论拖到哪里都会回到同级末尾，这是预期行为，不作为缺陷处理。
- 真实鼠标拖动若在 `dragDropEnabled: false` 后仍只有 `dragstart`：先用 CDP `Input.setInterceptDrags` + `Input.dispatchDragEvent` 复现并保留原始事件序列写进报告；不要退回合合成事件验证，也不要宣称拖动已修好。
- 需求文档里 R09-03/R09-04/R09-06/R02-06（行数相关）与新增的组内拖动规则都不在本次改动；交付报告列出建议的修订文本，等用户确认后再落。
