# 看板任务跨分组拖动 实施计划

总任务点：9

## 功能概述

**目标**：在计划任务看板中新增「任务跨分组拖动」。用户把 A 分组里的任务拖到 B 分组的指定位置，任务进入目标位置。

**范围**：
- 包含：新增 Rust 命令 `todo_move`、领域规则「子树换组」；前端任务卡片可拖、目标分组显示落点并接受投放。
- 不包含：分组布局（1/2/3 行）、分组拖动排序、分组增删改名、Markdown 视图内编辑、隐藏已完成、归档。这些维持现状。

**已确认的行为契约**（与用户逐项确认）：

| 项 | 决定 |
|---|---|
| 拖动单位 | 任务及其全部子孙（整棵子树），保持层级相对关系、完成状态、相对顺序 |
| 落点层级 | 被拖任务成为目标分组**一级任务**；子树整体上移（二级任务被拖走后变成一级，原子任务降为二级） |
| 同分组拖动 | 不处理。同组内拖动不改变任何顺序，也不发命令 |
| 落点定位 | 按目标分组一级任务的前/后插入；指针落在二级/三级任务行时，按该行的上/下半区决定方向，插入到该行所属一级任务树之前/之后 |
| 落在 Markdown 视图分组 | 不接受投放（无落点提示，不提交） |
| 完成排序 | 移动后目标分组立即按「未完成在前、已完成在后」稳定重排；源分组按既有规则重算父任务完成态并重排 |
| 拖动起点 | 整张任务卡片可拖；卡片上的按钮保持点击行为 |
| 完成态 | 子树完成状态不变 |

**技术约束**：
- 业务规则只在 `src-tauri/src/domain/`，`domain/` 不 import tauri。
- 前端 store 只做 `load`/`dispatch`/`onEvent`，不出现业务 if。
- 数据落盘只经 `repo/`；`config/todo.yml` 结构不变。
- 不新增依赖；不执行 git 写操作；临时文件写 `C:\Users\n0tf0\.omp\tmp\` 下独立子目录。

## 任务清单

### 阶段一：Rust 领域规则与命令

**T1 领域规则：子树跨列表移动**
- 内容：`src-tauri/src/domain/task_tree.rs` 新增 `pub fn take_subtree(tasks: &mut Vec<TaskNode>, id: &Id) -> Option<TaskNode>`，按 id 找到任务（任意层级），连同子树从原位置摘出并返回；之后对源列表调用 `normalize_after_move(tasks)`。再新增 `pub fn place_as_root(tasks: &mut Vec<TaskNode>, subtree: TaskNode, index: usize) -> Result<(), DomainError>`：校验 `subtree.subtree_depth() <= MAX_TASK_DEPTH`（否则 `ERR_TASK_DEPTH_LIMIT`），把子树根设为一级（复用 `set_subtree_depth(&mut node, 1)`），插入到 `index.min(len)`，然后 `normalize_after_move(tasks)`。
- File：`src-tauri/src/domain/task_tree.rs`
- 验证：`cargo test --offline --test domain_task_tree_test` 新增用例通过；`cargo clippy --offline --all-targets -- -D warnings` 无警告
- Depends：无
- 任务点：1

**T2 命令层：`move_task_between_lanes` 与 `todo_move` 命令**
- 内容：`src-tauri/src/app/commands/board_cmd.rs` 新增纯函数
  `pub fn move_task_between_lanes(board: &mut BoardData, from_lane: &Id, task_id: &Id, to_lane: &Id, index: usize) -> Result<MovedTask, CommandError>`：
  - 返回枚举 `pub enum MovedTask { Moved { title: String, target: String }, SameLane, Missing }`（`#[derive(Debug, PartialEq)]`，供测试断言）。
  - `from_lane == to_lane` 或任一分组不存在或任务不在 `from_lane` → 返回 `SameLane`/`Missing`，不改数据。
  - 源分组走 `rewrite_tasks` 摘出子树（`extras_of` 保住附加字段），目标分组走 `rewrite_tasks` 插入（用 `flatten_with_extras` 回填，附加字段随子树迁移）。
  - 返回 `Moved` 带任务标题与目标分组名，供提示条。
  再新增 `#[tauri::command] pub fn todo_move(app, from_lane: String, task_id: String, to_lane: String, index: f64) -> Result<Value, CommandError>`：`index.round().max(0.0) as usize`；`Moved` 时 toast「任务已移动」+ `"{title} → {target}"` 并 `publish`；`SameLane`/`Missing` 时 `snapshot`（不弹提示、不发事件）。
- File：`src-tauri/src/app/commands/board_cmd.rs`、`src-tauri/src/app/mod.rs`（`generate_handler!` 的 board 组追加 `commands::board_cmd::todo_move`，注释计数 28→29）
- Depends：T1
- 验证：`cargo test --offline --test cmd_task_test` 新增用例通过
- 任务点：2

**T3 命令表与注册**
- 内容：`src/api/contract.ts` 的 `COMMAND_GROUPS.board` 在 `'todo-level'` 之后插入 `'todo-move'`（映射到 `todo_move`，与 Rust 函数名一致；`toRustCommandName` 的去重校验自动通过）。
- File：`src/api/contract.ts`
- Depends：无
- 验证：`bun check` 无错误；`bun -e "const m = await import('./src/api/contract.ts'); console.log(m.toRustCommandName('todo-move'))"` 输出 `todo_move`
- 任务点：0.5

### 阶段二：前端交互

**T4 任务行可拖**
- 内容：`src/components/TaskRow.vue` 新增可选 prop `draggable?: boolean`（默认 `false`）；为 `true` 且非 rail 时，根元素加 `draggable="true"`、`:class` 追加 `'is-draggable'`，并新增两个透传事件 `dragstart: [id: string, event: DragEvent]`、`dragend: [id: string]`，在根元素绑定 `@dragstart="emit('dragstart', task.id, $event)"`、`@dragend="emit('dragend', task.id)"`。`src/components/TaskTree.vue` 同步透传：新增 props `draggable?: boolean`，新增 emits `dragstart`/`dragend`，模板加 `:draggable="draggable"` 与 `@dragstart="emit('dragstart', $event, ...)"` 的等价写法（保留参数顺序 `(id, event)`）与 `@dragend="emit('dragend', $event)"`。今日任务、模板、锁屏面板不传 `draggable`，行为不变。
- File：`src/components/TaskRow.vue`、`src/components/TaskTree.vue`
- Depends：无
- 验证：`bun check` 无错误
- 任务点：1

**T5 看板拖动状态与落点计算**
- 内容：`src/views/board/BoardWindow.vue` 新增任务拖动状态与处理函数，**与分组拖动状态并列、互不干扰**：
  - `const taskDrag = ref<{ id: string; laneId: string; title: string } | null>(null)`；`const taskHint = ref<{ laneId: string; index: number; anchorId: string; side: 'before' | 'after' } | null>(null)`。
  - `function startTaskDrag(id: string, event: DragEvent): void`：若 `dragging.value` 非空（分组拖动中）直接返回；反查任务所属分组（`lanes.value.find(l => l.tasks.some(t => t.id === id))`），设置 `taskDrag`，`event.dataTransfer.effectAllowed = 'move'`、`setData('text/plain', id)`；绑定 Esc 取消监听（复用 `onDragKey` 的模式，新增 `onTaskDragKey`）。
  - `function hoverTaskRow(laneId: string, taskId: string, event: DragEvent): void`：仅当 `taskDrag` 非空、`laneId !== taskDrag.laneId`、目标分组 `mode === 'card'` 时计算；`event.preventDefault()`；找到该行所属一级任务：在目标分组扁平 `tasks` 里，从 `taskId` 下标向前找第一个 `level === 1` 的任务作为 `anchorId`；`side = clientY < 行矩形上边 + 高/2 ? 'before' : 'after'`；`index = 目标分组一级任务数组中 anchor 的下标 + (side === 'after' ? 1 : 0)`；写入 `taskHint`。
  - `function hoverTaskBlank(laneId: string, event: DragEvent): void`：同上前置条件；`index = 目标分组一级任务数`（追加到末尾），`anchorId = ''`，`side = 'after'`；`event.preventDefault()`。
  - `function commitTaskDrop(): void`：读取 `taskDrag` 与 `taskHint`，先清空两者并解绑监听，然后 `void run('todo-move', { fromLane: taskDrag.laneId, taskId: taskDrag.id, toLane: taskHint.laneId, index: taskHint.index })`。
  - `function cancelTaskDrag(): void`：清空 `taskDrag`/`taskHint`、解绑监听。
  - 模板里 `<LaneColumn>` 新增绑定：`@task-dragstart="startTaskDrag"`、`@task-dragend="cancelTaskDrag"`、`@task-dragover="hoverTaskRow"`、`@task-blank-over="hoverTaskBlank"`、`@task-drop="commitTaskDrop"`；并给 `LaneColumn` 传 `:task-dragging-id="taskDrag?.id ?? ''"` 与 `:task-hint="taskHint"`。
- File：`src/views/board/BoardWindow.vue`
- Depends：T3、T4
- 验证：`bun check` 无错误
- 任务点：2

**T6 分组列接线任务拖动**
- 内容：`src/views/board/LaneColumn.vue`：
  - 新增 props：`taskDraggingId?: string`、`taskHint?: { laneId: string; index: number; anchorId: string; side: 'before' | 'after' } | null`。
  - 新增 emits：`taskDragstart: [id: string, event: DragEvent]`、`taskDragover: [laneId: string, taskId: string, event: DragEvent]`、`taskBlankOver: [laneId: string, event: DragEvent]`、`taskDrop: [laneId: string]`、`taskDragend: []`。
  - `onDragOver`（分组拖动的 `article.lane` 处理器）开头加守卫：`if (props.taskDraggingId) return;`（任务拖动期间不产生分组落点）。`@drop` 处理器同样在任务拖动期间不提交分组移动。
  - `<TaskTree>` 传 `draggable`、`:class` 不动；绑定 `@dragstart="(id, ev) => emit('taskDragstart', props.lane.id, id, ev)"`（emits 声明用 `task-dragstart`，模板用 kebab），`@dragend="emit('taskDragend')"`。
  - 任务行的 `dragover`/`drop` 由 `.lane-body` 统一代理：在 `.lane-body` 加 `@dragover="onTaskAreaDragOver"`、`@drop="onTaskAreaDrop"`、`@dragleave="onTaskAreaDragLeave"`。`onTaskAreaDragOver`：若没有任务拖动（`!props.taskDraggingId`）直接返回；`event.preventDefault()`；`const row = target.closest('.task')`；有行则 `emit('taskDragover', lane.id, row.dataset.task, event)`，否则 `emit('taskBlankOver', lane.id, event)`。
  - `onTaskAreaDrop`：若没有任务拖动直接返回；`event.preventDefault()`、`event.stopPropagation()`；`emit('taskDrop', lane.id)`。
  - 落点样式钩子：`<TaskTree>` 外层无法加 class，改为给 `.lane-body` 加 `:data-task-drop="hintFor(lane.id)"`，其中 `hintFor` 返回 `'before' | 'after' | 'tail' | undefined`；同时给命中的 anchor 行加高亮：用 `TaskRow` 已有的 `data-task` 定位，在 `LaneColumn` 里对每个任务传 `:drop-side="dropSideFor(task.id)"`。TaskTree/TaskRow 新增可选 prop `dropSide?: 'before' | 'after' | ''`，TaskRow 根元素加 `:data-drop-side="dropSide || undefined"`。
  - Markdown 视图（`lane.mode === 'md'`）下 `.lane-body` 不绑定任务拖动事件（`v-if`/`v-else` 分支已隔离，md 分支不加 `@dragover`）。
- File：`src/views/board/LaneColumn.vue`、`src/components/TaskTree.vue`、`src/components/TaskRow.vue`
- Depends：T4
- 验证：`bun check` 无错误
- 任务点：2

**T7 落点视觉样式**
- 内容：`src/styles/modules/09-board.css` 追加规则：`.task[draggable="true"] { cursor: grab; }`、`.task[draggable="true"]:active { cursor: grabbing; }`、`.task.is-drag-source { opacity: .55; border-style: dashed; background: var(--accent-soft); }`（复用既有 `.task.dragging` 视觉，但用新类名避免与分组拖动 `.lane.dragging` 冲突）、`.task[data-drop-side="before"]::after { top: -5px }` 与 `.task[data-drop-side="after"]::after { bottom: -5px }` 的 2px 插入横线（`content:""; position:absolute; left:0; right:0; height:2px; background: var(--accent-deep); border-radius:1px; pointer-events:none`），`.lane-body[data-task-drop="tail"]::after` 在空白区底部画同样的横线。
- File：`src/styles/modules/09-board.css`
- Depends：T6
- 验证：`bun check` 无错误（样式文件不参与类型检查；实际视觉在 T9 真机验证）
- 任务点：0.5

**T8 Rust 测试**
- 内容：
  - `src-tauri/tests/domain_task_tree_test.rs` 追加 3 个用例：`take_subtree_removes_whole_subtree_and_normalizes`（摘出二级任务后源列表只剩其兄弟，父任务完成态按剩余子任务重算）；`place_as_root_rebases_levels_and_inserts_at_index`（放入一个根为二级的子树，断言根变一级、子变二级、位置为 `index`）；`place_as_root_rejects_too_deep_subtree`（4 层子树返回 `ERR_TASK_DEPTH_LIMIT`，列表不变）。
  - `src-tauri/tests/cmd_task_test.rs` 追加 4 个用例：`board_move_task_moves_subtree_with_extras`（源 `l1` 含带 `priority` 附加字段的二级任务及其子任务，移到 `l2` 下标 1；断言子树出现在 `l2` 一级位置 1、层级为 1/2、附加字段保留、`l1` 不再含这些 id、`board_view` 的 `done/total` 总数不变）；`board_move_task_same_lane_or_missing_is_noop`（同组、分组不存在、任务不在源组三种情况均返回 `SameLane`/`Missing` 且数据不变）；`board_move_task_applies_completed_sort`（把已完成任务移到未完成任务前，断言目标组稳定重排后已完成在最后）；`board_move_task_keeps_done_state_and_recomputes_source_parent`（源父任务原已完成、子任务全完成；移走一个已完成子任务后父任务保持完成；再构造父任务仅有两个子任务且移走后只剩一个未完成子任务，断言父任务变为未完成并重排）。
- File：`src-tauri/tests/domain_task_tree_test.rs`、`src-tauri/tests/cmd_task_test.rs`
- Depends：T1、T2
- 任务点：1.5

### 阶段三：验收

**T9 真机端到端验证与界面用例**
- 内容：
  1. 隔离实例启动（见「验证」节命令）。用 CDP 在看板窗口构造拖动序列：`dragstart`（`.task[data-task="t1"]`）→ `dragover`（`l2` 的 `t6` 行上半区）→ `drop`，断言 `t1`（含子任务 `t2/t3/t4`）出现在 `l2` 的 `t6` 之前、层级为 1/2，`l1` 只剩 `t5`，任务总数仍为 10。再验证：拖到 `l2` 的二级任务 `t7` 行下半区 → 插到 `t6` 树之后；拖到 Markdown 视图分组 → 无 `data-task-drop`、不提交；同组拖动 → 数据不变；已完成任务拖到未完成任务前 → 落在目标组末尾；落点横线在 anchor 行上/下沿与空白区底部可见。
  2. `tools/ui-check/cases/09.ts` 追加用例「拖动任务到其他分组指定位置」：通过 `import('/src/api/commands.ts')` 调 `callCommand('todo-move', { fromLane:'l1', taskId:'t1', toLane:'l3', index:0 })`，断言 `l3` 第一个 `.task` 是 `t1`、其后依次为 `t2/t3/t4` 且 `data-level` 为 2，`l1` 只剩 `t5`，`.lane[data-lane="l1"] .lane-count` 为「完成 0 / 1」，`.lane[data-lane="l3"] .lane-count` 为「完成 2 / 5」。
- File：`tools/ui-check/cases/09.ts`、临时探针脚本（`C:\Users\n0tf0\.omp\tmp\board-task-drag\`，验收后删除）
- Depends：T5、T6、T7、T8
- 任务点：1

**T10 需求与测试规格同步**
- 内容：
  - `docs/模块需求/09-计划任务看板.md`：5.2 规则清单在 R09-14 后插入 `R09-21 | 任务卡片可拖到其他分组：整棵子树一起移动，作为目标分组一级任务插入指定位置；同组拖动不改变顺序，Markdown 视图分组不接受投放。 | 已实现`；5.1 表「任务卡片」行限制列追加「可拖到其他分组」；5.4 表第 340 行「任务卡片不能拖动换位置」一行改写为「任务卡片可拖到其他分组（原型未做）| 已实现：拖动整棵子树到目标分组一级任务前/后」。注意 R09-20 是最后一条，新编号取 R09-21。
  - `docs/测试用例/09-计划任务看板.md`：单元用例追加 `TC-09-U-22 任务跨分组拖动携带整棵子树`（对应规则 R09-21，层级 unit，数据真实 t1–t5/t9，步骤 `move_task(l1, t1, l3, 0)`，预期子树出现在 l3 首位、层级 1/2、l1 只剩 t5、总数不变）；边界用例追加 `TC-09-B-07 同组拖动与 Markdown 视图分组不投放`；实现覆盖状态追加两行映射到新 Rust 用例。
  - 不改 `docs/模块需求/00-模块总览.md` 表三「看板任务拖动」一行（描述原型现状，仍成立）。
- File：`docs/模块需求/09-计划任务看板.md`、`docs/测试用例/09-计划任务看板.md`
- Depends：T8
- 任务点：0.5

## 实施建议

**技术选型**：沿用现有 HTML5 Drag and Drop（`draggable` + `dragover`/`drop`），与分组拖动同一套机制；不引入拖拽库。落点计算放在 `BoardWindow.vue`（纯界面几何：行矩形、上/下半区、一级任务下标），属界面布局判断，不属业务规则；真正的业务规则（子树移动、层级平移、完成重排）全部在 Rust。

**风险**：
- 任务拖动与分组拖动事件冲突（中）：`article.lane` 的 `dragover/drop` 会收到任务拖动事件。缓解：`LaneColumn.onDragOver` 与 `@drop` 处理器在 `taskDraggingId` 非空时直接返回；`.lane-body` 的 `drop` 调 `stopPropagation`。
- `.lane-body` 内 `.lane-composer` 输入框与 `.lane-empty` 文案也算「空白区」（低）：可接受，它们本来就在卡片列表之外，落点语义仍是「追加到末尾」。
- `sort_completed` 使已完成任务无法停在未完成任务之前（中）：这是用户确认的既有规则优先，界面用例按「已完成落到末尾」断言。
- `parse_markdown_items` 按下标复用 id（低）：移动后若目标分组处于 Markdown 视图会被拒绝投放，不受影响；切回卡片视图后 `mdText` 由 Rust 视图重新生成。

**测试策略**：
- 单元（Rust domain）：`take_subtree`/`place_as_root` 的层级平移、深度上限、源列表归一化。
- 集成（Rust 命令层）：`move_task_between_lanes` 的子树迁移、附加字段、同组/缺失无操作、完成排序。
- E2E：真机 CDP 合成拖动链路（`dragstart→dragover→drop→todo_move→视图回写`）+ `tools/ui-check/cases/09.ts` 命令级用例。

## 验收标准

- [ ] 所有分组维持现有 1/2/3 行布局与拖动排序，分组增删改名行为不变。
- [ ] 拖动 A 分组任务到 B 分组指定位置后，任务（含子任务）出现在该位置，A 分组不再包含它们。
- [ ] 拖动含子任务的父任务时，子任务跟随移动，相对层级、完成状态不变；二级/三级任务被拖走后变为目标组一级任务。
- [ ] 同分组内拖动不改变顺序；Markdown 视图分组不显示落点、不提交。
- [ ] 移动前后任务总数不变；附加字段（优先级等）保留。
- [ ] 已完成任务移入后按「未完成在前、已完成在后」重排。
- [ ] 落点横线在目标行上/下沿与空白区底部正确显示；Esc 取消拖动。
- [ ] `cargo test --offline`（全量）通过；`cargo clippy --offline --all-targets -- -D warnings` 无警告。
- [ ] `bun check` 无错误。
- [ ] 真机拖动链路断言全部通过；`bun run ui:cases --only 09` 新用例通过且既有用例不回归。
- [ ] 需求文档与测试规格已同步（R09-21、TC-09-U-22、TC-09-B-07）。
- [ ] 独立评审（reviewer 子代理）无高优先级缺陷。

## 验证命令（实施时逐条执行并记录输出）

```bash
# Rust（在 src-tauri/ 下）
cargo test --offline --test domain_task_tree_test
cargo test --offline --test cmd_task_test
cargo test --offline
cargo clippy --offline --all-targets -- -D warnings

# 前端类型
bun check

# 命令表映射
bun -e "const m = await import('./src/api/contract.ts'); console.log(m.toRustCommandName('todo-move'))"

# 真机（隔离实例：JIANJIE_HOME 指向临时目录副本，避免污染用户数据）
# 终端 A（用 bash 工具的 name/ready 托服务）
export JIANJIE_HOME=C:/Users/n0tf0/.omp/tmp/board-task-drag/home \
  WEBVIEW2_USER_DATA_FOLDER=C:/Users/n0tf0/.omp/tmp/board-task-drag/uidir \
  WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9223
bun run tauri dev
# 终端 B：真机拖动探针（脚本写到 C:/Users/n0tf0/.omp/tmp/board-task-drag/probe.ts）
bun C:/Users/n0tf0/.omp/tmp/board-task-drag/probe.ts

# 界面用例（需要 bun run dev 在 1420）
bun run ui:cases --only 09
```
