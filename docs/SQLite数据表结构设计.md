# SQLite 数据表结构设计

> 状态：设计稿，尚未落库。范围为逐步迁移的四类数据：今日任务、提醒、任务模板、计划看板（数据域标识使用 `todo`）。
>
> DDL 使用 SQLite `STRICT` 表（SQLite 3.37+）。所有时间戳字段均为 UTC Unix 毫秒，日期字段 `list_date` 为用户本地自然日 `YYYY-MM-DD`。

## 1. 设计原则

- 实体记录使用稳定字符串 ID；层级任务通过 `parent_id` 表示父子关系，同级顺序通过 `sort_order` 保存。
- `created_at` 记录首次创建时间；`updated_at` 在该行任一持久化字段变化时更新。
- `completed_at` 表示最近一次进入完成状态的时间；未完成时必须为 `NULL`，取消完成时清空。
- 业务校验（任务最多三级、提醒间隔范围、分类和分组规则等）仍由 Rust domain 执行；DDL 仅承担类型、引用和基础值约束。
- 调度器的下次触发时间属于运行状态，不属于提醒配置数据，不写入下列提醒表。

启用外键检查：

```sql
PRAGMA foreign_keys = ON;
```

## 2. 今日任务：`today`

今日任务按自然日区分清单。窗口与健康锁屏面板共用 `today_task` 中的同一批记录。

```sql
-- 表用途：保存每个本地日期对应的今日任务清单。
CREATE TABLE today_list (
    list_date  TEXT PRIMARY KEY, -- 清单所属本地日期，格式 YYYY-MM-DD。
    created_at INTEGER NOT NULL, -- 清单首次创建时间，UTC Unix 毫秒。
    updated_at INTEGER NOT NULL  -- 清单最近更新时间，UTC Unix 毫秒。
) STRICT;

-- 表用途：保存今日任务窗口与锁屏面板共用的任务树。
CREATE TABLE today_task (
    id           TEXT PRIMARY KEY, -- 任务稳定标识。
    list_date    TEXT NOT NULL, -- 所属清单日期，关联 today_list。
    parent_id    TEXT, -- 父任务 ID；NULL 表示一级任务。
    title        TEXT NOT NULL, -- 任务标题。
    is_completed INTEGER NOT NULL DEFAULT 0, -- 完成状态：0 未完成，1 已完成。
    sort_order   INTEGER NOT NULL, -- 同级显示顺序，从小到大。
    created_at   INTEGER NOT NULL, -- 创建时间，UTC Unix 毫秒。
    updated_at   INTEGER NOT NULL, -- 最近更新时间，UTC Unix 毫秒。
    completed_at INTEGER, -- 最近完成时间，UTC Unix 毫秒；未完成时为 NULL。
    extra_json   TEXT NOT NULL DEFAULT '{}', -- 任务扩展字段 JSON 对象。

    FOREIGN KEY (list_date) REFERENCES today_list(list_date)
        ON DELETE CASCADE,
    FOREIGN KEY (parent_id) REFERENCES today_task(id)
        ON DELETE CASCADE,

    CHECK (is_completed IN (0, 1)),
    CHECK (
        (is_completed = 0 AND completed_at IS NULL)
        OR
        (is_completed = 1 AND completed_at IS NOT NULL)
    ),
    CHECK (parent_id IS NULL OR parent_id <> id),
    UNIQUE (list_date, parent_id, sort_order)
) STRICT;

CREATE INDEX idx_today_task_list_order
    ON today_task(list_date, parent_id, sort_order);

CREATE INDEX idx_today_task_parent
    ON today_task(parent_id);
```

**实现注意：**`parent_id` 外键只约束父任务存在，不保证父任务属于同一 `list_date`；写入时应由 Rust 校验父子清单一致。SQLite 的唯一约束对 `NULL` 不视为相等，根任务的 `(list_date, parent_id, sort_order)` 唯一性应由 Rust 写入逻辑保证，或增加根任务部分唯一索引。任务深度上限 3 级由 Rust 校验。

### 2.2 任务模板：`today_template`

模板实体与任务条目分表。模板任务的完成状态属于模板自身，不与今日任务共享。

```sql
-- 表用途：保存可重复使用的任务模板定义。
CREATE TABLE today_template (
    id         TEXT PRIMARY KEY, -- 模板稳定标识。
    name       TEXT NOT NULL, -- 模板名称。
    sort_order INTEGER NOT NULL, -- 模板列表显示顺序。
    created_at INTEGER NOT NULL, -- 创建时间，UTC Unix 毫秒。
    updated_at INTEGER NOT NULL, -- 最近更新时间，UTC Unix 毫秒。
    UNIQUE (sort_order)
) STRICT;

-- 表用途：保存模板中的多级任务及模板自身的勾选状态。
CREATE TABLE today_template_task (
    id           TEXT PRIMARY KEY, -- 模板任务稳定标识。
    template_id  TEXT NOT NULL, -- 所属模板 ID，删除模板时级联删除。
    parent_id    TEXT, -- 父模板任务 ID；NULL 表示一级条目。
    title        TEXT NOT NULL, -- 模板任务标题。
    is_completed INTEGER NOT NULL DEFAULT 0, -- 模板自身勾选状态：0 未完成，1 已完成。
    sort_order   INTEGER NOT NULL, -- 同级显示顺序。
    created_at   INTEGER NOT NULL, -- 创建时间，UTC Unix 毫秒。
    updated_at   INTEGER NOT NULL, -- 最近更新时间，UTC Unix 毫秒。
    completed_at INTEGER, -- 最近完成时间，UTC Unix 毫秒；未完成时为 NULL。
    extra_json   TEXT NOT NULL DEFAULT '{}', -- 任务扩展字段 JSON 对象。

    FOREIGN KEY (template_id) REFERENCES today_template(id)
        ON DELETE CASCADE,
    FOREIGN KEY (parent_id) REFERENCES today_template_task(id)
        ON DELETE CASCADE,

    CHECK (is_completed IN (0, 1)),
    CHECK (
        (is_completed = 0 AND completed_at IS NULL)
        OR
        (is_completed = 1 AND completed_at IS NOT NULL)
    ),
    CHECK (parent_id IS NULL OR parent_id <> id),
    UNIQUE (template_id, parent_id, sort_order)
) STRICT;

CREATE INDEX idx_today_template_task_order
    ON today_template_task(template_id, parent_id, sort_order);

CREATE INDEX idx_today_template_task_parent
    ON today_template_task(parent_id);
```

**实现注意：**模板任务的父子记录应属于同一个 `template_id`，由 Rust 校验；层级最多三级由 Rust 校验。与今日任务一样，根任务的同级排序唯一性需由写入逻辑保证，或另加根任务部分唯一索引。

## 3. 提醒：`reminders`

提醒主体与定时时间点分表。定时时间点保留每条提醒内的顺序；间隔模式使用主体表中的间隔与有效时段。预提醒文案 `pre_body` 是设置中心的全局配置，不放在每条提醒记录中；每条提醒仍保存自己的 `title` 和 `body`。

```sql
-- 表用途：保存提醒规则、调度配置与展示内容。
CREATE TABLE reminders (
    id                 TEXT PRIMARY KEY, -- 提醒稳定标识。
    name               TEXT NOT NULL, -- 提醒名称。
    kind               TEXT NOT NULL, -- 提醒类型：lock 锁屏，popup 弹窗。
    enabled            INTEGER NOT NULL DEFAULT 1, -- 是否启用：0 否，1 是。
    mode               TEXT NOT NULL, -- 调度模式：fixed 定时，interval 间隔。

    gap_minutes        INTEGER NOT NULL DEFAULT 60, -- 实际间隔分钟数，范围 5–180。
    gap_unit           TEXT, -- 界面显示单位：sec、min、hour。
    active_from        TEXT NOT NULL DEFAULT '09:00', -- 生效时段开始，24 小时制 HH:MM。
    active_to          TEXT NOT NULL DEFAULT '18:00', -- 生效时段结束，24 小时制 HH:MM。

    lock_duration      INTEGER NOT NULL DEFAULT 0, -- 本提醒锁屏时长；0 表示使用全局默认。
    lock_duration_unit TEXT NOT NULL DEFAULT 'min', -- 锁屏时长单位：sec、min、hour。
    popup_hold         INTEGER NOT NULL DEFAULT 30, -- 弹窗停留时长；0 表示不自动收起。
    popup_hold_unit    TEXT NOT NULL DEFAULT 'sec', -- 停留时长单位：sec、min、hour。

    title              TEXT NOT NULL DEFAULT '', -- 提醒标题。
    body               TEXT NOT NULL DEFAULT '', -- 正式提醒正文。
    content_bg         TEXT NOT NULL DEFAULT 'random', -- 背景选择 ID 或策略。
    noise_selection    TEXT NOT NULL DEFAULT 'none', -- 背景音乐下拉值：none 不播放，random-noise 随机播放，其他值为固定声源 ID。

    sort_order         INTEGER NOT NULL, -- 提醒列表显示顺序。
    created_at         INTEGER NOT NULL, -- 创建时间，UTC Unix 毫秒。
    updated_at         INTEGER NOT NULL, -- 最近更新时间，UTC Unix 毫秒。

    CHECK (kind IN ('lock', 'popup')),
    CHECK (mode IN ('fixed', 'interval')),
    CHECK (enabled IN (0, 1)),
    CHECK (gap_minutes BETWEEN 5 AND 180),
    CHECK (lock_duration >= 0),
    CHECK (popup_hold >= 0),
    CHECK (lock_duration_unit IN ('sec', 'min', 'hour')),
    CHECK (popup_hold_unit IN ('sec', 'min', 'hour')),
    UNIQUE (sort_order)
) STRICT;

-- 表用途：保存定时提醒的每日触发时刻。
CREATE TABLE reminder_time (
    id          INTEGER PRIMARY KEY, -- 时间点记录自增主键。
    reminder_id TEXT NOT NULL, -- 所属提醒 ID，删除提醒时级联删除。
    time_of_day TEXT NOT NULL, -- 每日触发时间，24 小时制 HH:MM。
    sort_order  INTEGER NOT NULL, -- 同一提醒的时间点显示顺序。
    created_at  INTEGER NOT NULL, -- 创建时间，UTC Unix 毫秒。
    updated_at  INTEGER NOT NULL, -- 最近更新时间，UTC Unix 毫秒。

    FOREIGN KEY (reminder_id) REFERENCES reminders(id)
        ON DELETE CASCADE,

    CHECK (length(time_of_day) = 5),
    UNIQUE (reminder_id, sort_order),
    UNIQUE (reminder_id, time_of_day)
) STRICT;

CREATE INDEX idx_reminders_enabled_order
    ON reminders(enabled, sort_order);

CREATE INDEX idx_reminder_time_reminder_order
    ON reminder_time(reminder_id, sort_order);
```

**实现注意：**`gap_minutes` 是业务计算值，`gap_unit` 仅保留界面展示单位。视频选择不属于单条提醒配置，视频默认值由全局设置及内容库负责。`noise_selection` 用一个下拉选项值表达播放策略：`none` 表示不播放，`random-noise` 表示随机播放，其余值作为固定声源 ID；不再拆分开关和声源字段。迁移时将旧 `noise_enabled = false` 或 `noise_id = 'default'` 转成 `none`，随机值转成 `random-noise`，其他声源 ID 原样保留。`time_of_day` 的严格 `HH:MM` 格式及其合法时分范围由 Rust 校验。`mode = 'fixed'` 时读取 `reminder_time`；`mode = 'interval'` 时读取 `gap_minutes` 和有效时段。

## 4. 计划看板：`todo`

看板使用 `todo_*` 表名前缀。数据关系为「看板 → 分类/分组节点树 → 任务树」；分类和分组共用节点表，展示时仍组合成“分类 → 分组”。

```sql
-- 表用途：保存单例看板的全局布局与显示配置。
CREATE TABLE todo_board (
    id         INTEGER PRIMARY KEY CHECK (id = 1), -- 固定单例键，值为 1。
    lane_width INTEGER NOT NULL DEFAULT 360, -- 分组共用宽度，像素，范围 240–600。
    hide_done  INTEGER NOT NULL DEFAULT 0, -- 是否隐藏已完成任务：0 否，1 是。
    fold_title INTEGER NOT NULL DEFAULT 0, -- 是否折叠看板标题区域：0 否，1 是。
    created_at INTEGER NOT NULL, -- 配置创建时间，UTC Unix 毫秒。
    updated_at INTEGER NOT NULL, -- 看板数据最近变化时间，UTC Unix 毫秒。

    CHECK (lane_width BETWEEN 240 AND 600),
    CHECK (hide_done IN (0, 1)),
    CHECK (fold_title IN (0, 1))
) STRICT;

-- 表用途：统一保存看板一级分类和分类下的分组；查询时按 parent_id 与 node_type 还原“分类 → 分组”的展示层级。
CREATE TABLE todo_node (
    id          TEXT PRIMARY KEY, -- 分类或分组稳定标识。
    parent_id   TEXT, -- 父分类 ID；NULL 表示一级分类，非 NULL 表示所属分类。
    node_type   TEXT NOT NULL, -- 节点类型：category 一级分类，group 分类下的分组。
    name        TEXT NOT NULL, -- 分类名称或分组名称。
    color       TEXT NOT NULL, -- 分类或分组展示颜色。
    is_folded   INTEGER NOT NULL DEFAULT 0, -- 是否折叠：0 否，1 是。
    mode        TEXT, -- 分组视图模式：card 或 md；分类节点为 NULL。
    sort_order  INTEGER NOT NULL, -- 同一父节点下的显示顺序。
    created_at  INTEGER NOT NULL, -- 创建时间，UTC Unix 毫秒。
    updated_at  INTEGER NOT NULL, -- 最近更新时间，UTC Unix 毫秒。

    FOREIGN KEY (parent_id) REFERENCES todo_node(id)
        ON DELETE CASCADE,

    CHECK (node_type IN ('category', 'group')),
    CHECK (is_folded IN (0, 1)),
    CHECK (
        (node_type = 'category' AND parent_id IS NULL AND mode IS NULL)
        OR
        (node_type = 'group' AND parent_id IS NOT NULL AND mode IN ('card', 'md'))
    ),
    UNIQUE (parent_id, sort_order)
) STRICT;

CREATE UNIQUE INDEX idx_todo_node_category_order
    ON todo_node(sort_order)
    WHERE node_type = 'category';

CREATE INDEX idx_todo_node_parent_order
    ON todo_node(parent_id, sort_order);

-- 表用途：保存看板分组中的多级任务树。
CREATE TABLE todo_task (
    id           TEXT PRIMARY KEY, -- 看板任务稳定标识。
    group_id     TEXT NOT NULL, -- 所属分组 ID，删除分组时级联删除。
    parent_id    TEXT, -- 父任务 ID；NULL 表示一级任务。
    title        TEXT NOT NULL, -- 任务标题。
    is_completed INTEGER NOT NULL DEFAULT 0, -- 完成状态：0 未完成，1 已完成。
    sort_order   INTEGER NOT NULL, -- 同级显示顺序，从小到大。
    created_at   INTEGER NOT NULL, -- 创建时间，UTC Unix 毫秒。
    updated_at   INTEGER NOT NULL, -- 最近更新时间，UTC Unix 毫秒。
    completed_at INTEGER, -- 最近完成时间，UTC Unix 毫秒；未完成时为 NULL。
    extra_json   TEXT NOT NULL DEFAULT '{}', -- 任务扩展字段 JSON 对象。

    FOREIGN KEY (group_id) REFERENCES todo_node(id)
        ON DELETE CASCADE,
    FOREIGN KEY (parent_id) REFERENCES todo_task(id)
        ON DELETE CASCADE,

    CHECK (is_completed IN (0, 1)),
    CHECK (
        (is_completed = 0 AND completed_at IS NULL)
        OR
        (is_completed = 1 AND completed_at IS NOT NULL)
    ),
    CHECK (parent_id IS NULL OR parent_id <> id),
    UNIQUE (group_id, parent_id, sort_order)
) STRICT;

CREATE INDEX idx_todo_task_group_order
    ON todo_task(group_id, parent_id, sort_order);

CREATE INDEX idx_todo_task_parent
    ON todo_task(parent_id);
```

**实现注意：**

- `todo_node` 通过 `node_type` 区分分类与分组：分类的 `parent_id`、`mode` 必须为 `NULL`；分组必须有父节点且 `mode` 为 `card` 或 `md`。读取层按父子关系组合成现有“分类 → 分组”视图，UI 展现不变。
- 节点树只允许“一级分类 → 分组”两层，禁止分类嵌套分类或分组下再建分组；当前 `CHECK` 不能验证父节点类型，由 Rust 校验或增加触发器。
- `todo_task.group_id` 必须引用 `node_type = 'group'` 的节点；普通外键无法约束节点类型，由 Rust 校验或增加触发器。
- 节点自关联外键会级联删除子分组。删除分类前应由 Rust 执行产品确认与删除策略；删除分组时任务级联删除。
- 任务父子记录应属于同一个 `group_id`，由 Rust 校验；树深度最多三级由 Rust 校验。
- 分类/分组名称长度、颜色集合、最后一个分组不可删等业务规则由 Rust domain 校验。
- 根任务排序唯一性因 `parent_id IS NULL` 的 SQLite 唯一约束语义，需要由写入逻辑保证，或增加根任务专用部分唯一索引。
- `todo_board` 使用固定单例 `id = 1`；任何看板级配置变化或子表数据变化后，都应在同一事务中更新其 `updated_at`。

## 5. 时间戳维护约定

建议由 Rust 在每个写事务中生成一个 UTC 毫秒时间值，并将其用于同一操作涉及的所有 `updated_at` 字段，避免一笔业务操作产生不一致的时间。SQLite `CHECK` 约束无法验证时间值是否为 UTC 毫秒，因此时间单位由仓储层统一保证。

| 操作 | `created_at` | `updated_at` | `completed_at` |
|---|---|---|---|
| 新建记录 | 写入当前时间 | 写入当前时间 | 未完成时为 `NULL` |
| 修改记录 | 不变 | 更新当前时间 | 按完成状态规则处理 |
| 首次勾选完成 | 不变 | 更新当前时间 | 写入当前时间 |
| 取消完成 | 不变 | 更新当前时间 | 清为 `NULL` |
| 重新勾选完成 | 不变 | 更新当前时间 | 更新为本次完成时间 |

## 6. 待确认的产品语义

1. **今日清单保留策略：**DDL 允许保存多日清单。当前需求主要描述「今天」的一份清单；实现前需决定跨日后保留历史，还是只保留当天并清理旧记录。
2. **旧任务时间戳迁移：**旧记录缺少创建时间，或已完成任务缺少完成时间时，使用迁移执行时生成的当前 UTC 毫秒时间补齐。
3. **完成时间语义：**本设计保存最近一次完成时间，不保留完成历史。若需审计每次完成/取消，应另加任务状态历史表。
4. **看板分类删除策略：**当前 DDL 的自关联外键使用 `ON DELETE CASCADE`，删除分类会连带删除其分组，分组下的任务也会随分组删除；应用层应在执行前明确确认。若产品要求分类删除后保留分组，则需改为 Rust 事务中先将分组移入未分类，再删除分类。
5. **树结构跨容器约束：**SQLite 自引用外键不能独立保证父子属于同一日期清单、模板或看板分组；应由 Rust 写入逻辑校验，或后续增加触发器。
6. **迁移顺序：**按需求逐步执行 `today` → `reminders` → `templates` → `board`（表前缀转为 `todo`）。每阶段需另行设计旧 YAML/JSON 导入、事务、备份和回滚，不应在切换前删除旧文件。

## 7. 表用途与字段备注（数据字典）

> SQLite 不支持 PostgreSQL 风格的 `COMMENT ON TABLE/COLUMN`，也不会保存 SQL `--` 注释为数据库元数据。本节是各表及字段的正式备注；如需在数据库工具中查看，建议后续实现时另外建立 `schema_description` 元数据表或使用迁移脚本旁的同名说明文件。
>
> `created_at`、`updated_at`、`completed_at` 的统一时间语义见第 6 节。下表对这类字段仍列出含义，便于单表查阅。

### 7.1 今日任务与模板表

#### `today_list` — 每个本地日期的一份今日清单

| 字段 | 备注 |
|---|---|
| `list_date` | 主键；清单所属的本地自然日，格式 `YYYY-MM-DD`。|
| `created_at` | 清单记录首次创建时间，UTC Unix 毫秒。|
| `updated_at` | 清单本身最近一次更新时间，UTC Unix 毫秒。|

#### `today_task` — 今日清单中的任务树节点

| 字段 | 备注 |
|---|---|
| `id` | 任务稳定标识，主键。|
| `list_date` | 所属清单日期，关联 `today_list.list_date`。|
| `parent_id` | 父任务 ID；`NULL` 表示一级任务。删除父任务时子树级联删除。|
| `title` | 任务标题；空值不允许。|
| `is_completed` | 是否完成，`0` 未完成、`1` 已完成。|
| `sort_order` | 同一父任务下的显示顺序，由小到大。|
| `created_at` | 任务创建时间，UTC Unix 毫秒。|
| `updated_at` | 任务最近一次持久化修改时间，UTC Unix 毫秒。|
| `completed_at` | 最近一次勾选完成时间；未完成必须为 `NULL`。|
| `extra_json` | 当前结构之外的任务扩展字段，JSON 对象。|

#### 今日任务模板表

##### `today_template` — 可重复使用的任务模板

| 字段 | 备注 |
|---|---|
| `id` | 模板稳定标识，主键。|
| `name` | 模板名称。|
| `sort_order` | 模板列表中的显示顺序。|
| `created_at` | 模板创建时间，UTC Unix 毫秒。|
| `updated_at` | 模板最近一次修改时间，UTC Unix 毫秒。|

##### `today_template_task` — 模板中的任务树节点

| 字段 | 备注 |
|---|---|
| `id` | 模板任务稳定标识，主键。|
| `template_id` | 所属模板 ID；删除模板时任务级联删除。|
| `parent_id` | 父模板任务 ID；`NULL` 表示一级条目。|
| `title` | 模板任务标题。|
| `is_completed` | 模板自身的勾选状态：`0` 未完成、`1` 已完成；追加到今日任务时不复制该状态。|
| `sort_order` | 同一父任务下的显示顺序。|
| `created_at` | 模板任务创建时间，UTC Unix 毫秒。|
| `updated_at` | 模板任务最近一次修改时间，UTC Unix 毫秒。|
| `completed_at` | 最近一次在模板中勾选完成的时间；未完成必须为 `NULL`。|
| `extra_json` | 当前结构之外的任务扩展字段，JSON 对象。|


### 7.2 提醒表

#### `reminders` — 提醒规则及展示内容

| 字段 | 备注 |
|---|---|
| `id` | 提醒稳定标识，主键。|
| `name` | 提醒名称。|
| `kind` | 提醒类型：`lock` 锁屏提醒，`popup` 弹窗提醒。类型在创建后不可改的业务规则由 Rust 执行。|
| `enabled` | 是否启用：`0` 否、`1` 是。|
| `mode` | 调度模式：`fixed` 每日定时点，`interval` 按间隔触发。|
| `gap_minutes` | 规范化后的间隔分钟数，业务范围 5–180。|
| `gap_unit` | 界面输入/展示时使用的单位：`sec`、`min`、`hour`；实际调度以 `gap_minutes` 为准。|
| `active_from` | 间隔提醒生效时段开始时间，`HH:MM`。|
| `active_to` | 间隔提醒生效时段结束时间，`HH:MM`。|
| `lock_duration` | 本提醒锁屏时长数值；0 表示跟随全局默认时长。|
| `lock_duration_unit` | 锁屏时长显示单位：`sec`、`min`、`hour`。|
| `popup_hold` | 弹窗停留时长数值；0 表示不自动收起。|
| `popup_hold_unit` | 弹窗停留时长单位：`sec`、`min`、`hour`。|
| `title` | 提醒卡片/锁屏显示标题。|
| `body` | 正式提醒正文。|
| `content_bg` | 背景图选择标识或选择策略，例如随机值；由应用层解释。|
| `noise_selection` | 背景音乐下拉值：`none` 不播放、`random-noise` 随机播放，其他值为固定声源 ID。|
| `sort_order` | 提醒列表中的显示顺序。|
| `created_at` | 提醒规则创建时间，UTC Unix 毫秒。|
| `updated_at` | 提醒规则最近一次修改时间，UTC Unix 毫秒。|

#### `reminder_time` — 一条定时提醒的每日触发时刻

| 字段 | 备注 |
|---|---|
| `id` | 时间点记录自增主键。|
| `reminder_id` | 所属提醒 ID；删除提醒时随之删除。|
| `time_of_day` | 每日触发时刻，24 小时制 `HH:MM`。|
| `sort_order` | 同一提醒的时间点显示顺序。|
| `created_at` | 时间点记录创建时间，UTC Unix 毫秒。|
| `updated_at` | 时间点记录最近修改时间，UTC Unix 毫秒。|

### 7.3 看板表（`todo_*`）

#### `todo_board` — 单例看板的全局显示配置

| 字段 | 备注 |
|---|---|
| `id` | 固定为 `1`，保证数据库中只有一个看板配置记录。|
| `lane_width` | 每个分组列的共用宽度，像素，范围 240–600。|
| `hide_done` | 是否隐藏已完成任务：`0` 否、`1` 是。|
| `fold_title` | 是否折叠看板标题区域：`0` 否、`1` 是。|
| `created_at` | 单例看板配置首次建立时间，UTC Unix 毫秒。|
| `updated_at` | 看板级配置或任一看板子记录最近变化时间，UTC Unix 毫秒。|

#### `todo_node` — 看板分类与分组节点

| 字段 | 备注 |
|---|---|
| `id` | 分类或分组稳定标识，主键。|
| `parent_id` | 父节点 ID；分类为 `NULL`，分组指向所属分类。|
| `node_type` | 节点类型：`category` 表示一级分类，`group` 表示分类下的分组。|
| `name` | 分类名称或分组名称。|
| `color` | 分类或分组展示颜色。|
| `is_folded` | 节点是否折叠：`0` 展开、`1` 折叠。|
| `mode` | 分组视图模式：`card` 卡片或 `md` Markdown；分类节点为 `NULL`。|
| `sort_order` | 同一父节点下的显示顺序。|
| `created_at` | 节点创建时间，UTC Unix 毫秒。|
| `updated_at` | 节点最近一次修改时间，UTC Unix 毫秒。|

#### `todo_task` — 看板分组中的任务树节点

| 字段 | 备注 |
|---|---|
| `id` | 看板任务稳定标识，主键。|
| `group_id` | 所属分组 ID；删除分组时任务级联删除。|
| `parent_id` | 父任务 ID；`NULL` 表示一级任务。|
| `title` | 任务标题。|
| `is_completed` | 是否完成：`0` 未完成、`1` 已完成。|
| `sort_order` | 同一父任务下的显示顺序。|
| `created_at` | 看板任务创建时间，UTC Unix 毫秒。|
| `updated_at` | 看板任务最近一次修改时间，UTC Unix 毫秒。|
| `completed_at` | 最近一次勾选完成时间；未完成必须为 `NULL`。|
| `extra_json` | 当前结构之外的任务扩展字段，JSON 对象。|
