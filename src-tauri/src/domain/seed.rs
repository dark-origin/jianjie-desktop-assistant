//! 首次启动的默认数据。
//!
//! 种子基准以需求文档默认数据（提醒 r1–r5、内容库 v1–v5/b1–b5、看板 l1–l4 与
//! t1–t10、今日 n1–n4、模板 tp1–tp3）为源，原先由前端 `data_init` 递交，现在
//! 由 Rust 在无存档时自产并落盘，前端不再持有基准副本。
//!
//! 结构化的设置、提醒与内容库走 [`crate::domain::model`] 类型；看板、今日清单与
//! 模板在 `SharedData` 里是原样透传的 `serde_json::Value`，这里用 [`serde_json::json!`]
//! 按前端既有形状构造。媒体路径沿用打包内静态资源 `/assets/...`，不做改写。

use serde_json::{Value, json};

use crate::domain::model::{
    AppConfig, Library, LibraryItem, LibraryKind, Reminder, ReminderKind, ReminderMode, SharedData,
};

/// 内容选择里表示「随机轮换」的特殊值。
const RANDOM_CONTENT: &str = "random";

/// 内容选择里表示「不显示视频」的特殊值。
const NO_VIDEO: &str = "none";

/// 默认锁屏视频 id，种子数据里绑定 v1。
const DEFAULT_VIDEO_ID: &str = "v1";

/// 看板默认分组行数。
const DEFAULT_BOARD_LINES: u8 = 2;

/// 看板分组默认宽度，与前端 `DEFAULT_LANE_WIDTH` 一致。
const DEFAULT_LANE_WIDTH: u32 = 360;

/// 分组主题色，取前端 `LANE_COLORS` 的前四色。
const LANE_COLORS: [&str; 4] = ["#07C160", "#576B95", "#A56A00", "#6B6B6B"];

/// 内容库种子条目：一条默认视频或背景图的静态描述。
struct LibrarySeed {
    /// 条目 id。
    id: &'static str,
    /// 内容类型。
    kind: LibraryKind,
    /// 标题。
    title: &'static str,
    /// 封面路径。
    cover: &'static str,
    /// 视频源路径；背景图为空串。
    src: &'static str,
    /// 时长（秒）。
    seconds: u32,
    /// 角标文案。
    badge: &'static str,
    /// 替代文本。
    alt: &'static str,
}

/// 内容库条目表；视频在前、背景图在后，除 v1 外视频源为空串，按封面与时长模拟。
const LIBRARY_ITEMS: [LibrarySeed; 10] = [
    LibrarySeed {
        id: "v1",
        kind: LibraryKind::Video,
        title: "工位肩颈拉伸",
        cover: "/assets/stock/stretch.jpg",
        src: "/assets/video/stretch-6297106.mp4",
        seconds: 11,
        badge: "做一组肩颈拉伸，让脖子松下来",
        alt: "在户外做肩颈拉伸练习",
    },
    LibrarySeed {
        id: "v2",
        kind: LibraryKind::Video,
        title: "久坐信号自查",
        cover: "/assets/stock/posture.jpg",
        src: "",
        seconds: 120,
        badge: "检查一下坐姿：肩沉、脚实、屏幕与视线齐平",
        alt: "伏案使用笔记本时身体前倾的姿态",
    },
    LibrarySeed {
        id: "v3",
        kind: LibraryKind::Video,
        title: "远眺绿植 3 分钟",
        cover: "/assets/stock/plant.jpg",
        src: "",
        seconds: 186,
        badge: "抬头看看远处，让眼睛休息一下",
        alt: "窗边的绿植与柔和光线",
    },
    LibrarySeed {
        id: "v4",
        kind: LibraryKind::Video,
        title: "八段锦 · 起式",
        cover: "/assets/stock/water2.jpg",
        src: "",
        seconds: 240,
        badge: "跟着节奏慢慢抬手，呼吸放长",
        alt: "水面与远处的留白",
    },
    LibrarySeed {
        id: "v5",
        kind: LibraryKind::Video,
        title: "茶歇 · 呼吸练习",
        cover: "/assets/stock/tea.jpg",
        src: "",
        seconds: 150,
        badge: "停下来，做几次深呼吸，再回到屏幕前",
        alt: "桌上的茶杯",
    },
    LibrarySeed {
        id: "b1",
        kind: LibraryKind::Image,
        title: "绿意放空",
        cover: "/assets/stock/plant.jpg",
        src: "/assets/stock/plant.jpg",
        seconds: 0,
        badge: "",
        alt: "窗边绿植",
    },
    LibrarySeed {
        id: "b2",
        kind: LibraryKind::Image,
        title: "桌面茶歇",
        cover: "/assets/stock/tea.jpg",
        src: "/assets/stock/tea.jpg",
        seconds: 0,
        badge: "",
        alt: "桌上的茶杯",
    },
    LibrarySeed {
        id: "b3",
        kind: LibraryKind::Image,
        title: "水边留白",
        cover: "/assets/stock/water2.jpg",
        src: "/assets/stock/water2.jpg",
        seconds: 0,
        badge: "",
        alt: "水边远景",
    },
    LibrarySeed {
        id: "b4",
        kind: LibraryKind::Image,
        title: "肩颈拉伸",
        cover: "/assets/stock/stretch.jpg",
        src: "/assets/stock/stretch.jpg",
        seconds: 0,
        badge: "",
        alt: "肩颈拉伸练习",
    },
    LibrarySeed {
        id: "b5",
        kind: LibraryKind::Image,
        title: "坐姿自查",
        cover: "/assets/stock/posture.jpg",
        src: "/assets/stock/posture.jpg",
        seconds: 0,
        badge: "",
        alt: "伏案坐姿",
    },];

/// 首次启动的六个共享域。
///
/// 设置的两份副本内容一致但各自持有独立数组；提醒的保存快照同样是独立列表，
/// 避免运行期修改一处牵连另一处。
pub fn shared() -> SharedData {
    let config = AppConfig::default();
    SharedData {
        config_saved: config.clone(),
        config_applied: config,
        reminders_saved: reminders(),
        library: library(),
        templates: templates(),
        board: board(),
        today: today(),
    }
}

/// 一条提醒的公共基底，各条只覆盖差异字段。
fn reminder_base(id: &str, name: &str) -> Reminder {
    Reminder {
        id: id.to_string(),
        name: name.to_string(),
        kind: ReminderKind::Lock,
        enabled: true,
        mode: ReminderMode::Fixed,
        gap: 50,
        gap_unit: None,
        from: "09:00".to_string(),
        to: "18:00".to_string(),
        times: Vec::new(),
        advance: 0,
        advance_unit: None,
        title: String::new(),
        pre_body: String::new(),
        body: String::new(),
        show_video: true,
        content_video: RANDOM_CONTENT.to_string(),
        content_bg: RANDOM_CONTENT.to_string(),
        popup_hold: 0,
        noise_enabled: false,
        noise_id: "default".to_string(),
    }
}

/// 提醒种子 r1–r5。
fn reminders() -> Vec<Reminder> {
    vec![
        Reminder {
            gap: 50,
            times: vec!["12:30".to_string()],
            advance: 300,
            title: "该起来活动一下了".to_string(),
            pre_body: "还有 {remaining}就要休息了，先把手上的事收个尾。".to_string(),
            body: "离开屏幕，站起来走一走，让眼睛和肩颈都松下来。".to_string(),
            ..reminder_base("r1", "午间健康锁屏")
        },
        Reminder {
            kind: ReminderKind::Popup,
            mode: ReminderMode::Interval,
            gap: 45,
            from: "09:30".to_string(),
            times: vec!["10:30".to_string(), "15:30".to_string()],
            title: "喝口水吧".to_string(),
            body: "已经专注 45 分钟，起身接杯水。".to_string(),
            popup_hold: 30,
            ..reminder_base("r2", "喝水提醒")
        },
        Reminder {
            kind: ReminderKind::Popup,
            enabled: false,
            mode: ReminderMode::Interval,
            gap: 60,
            from: "10:00".to_string(),
            to: "17:30".to_string(),
            times: vec!["11:00".to_string()],
            title: "把肩膀放下来".to_string(),
            body: "肩沉、脚实、屏幕与视线齐平。".to_string(),
            popup_hold: 30,
            ..reminder_base("r3", "坐姿自查")
        },
        Reminder {
            kind: ReminderKind::Popup,
            mode: ReminderMode::Interval,
            gap: 20,
            to: "19:00".to_string(),
            times: vec!["10:00".to_string()],
            title: "看向 6 米外".to_string(),
            body: "20 秒后再回到屏幕，眼睛会舒服很多。".to_string(),
            show_video: false,
            content_video: NO_VIDEO.to_string(),
            content_bg: "b1".to_string(),
            popup_hold: 10,
            ..reminder_base("r4", "20-20-20 护眼")
        },
        Reminder {
            kind: ReminderKind::Popup,
            gap: 60,
            times: vec!["09:30".to_string()],
            title: "今天想完成什么".to_string(),
            body: "用两分钟写下今天最重要的三件事。".to_string(),
            content_video: "v3".to_string(),
            ..reminder_base("r5", "今日任务")
        },
    ]
}

/// 内容库 v1–v5、b1–b5：视频在前、背景图在后。
fn library() -> Library {
    Library {
        items: LIBRARY_ITEMS
            .iter()
            .map(
                |item| LibraryItem {
                    id: item.id.to_string(),
                    kind: item.kind,
                    title: item.title.to_string(),
                    cover: item.cover.to_string(),
                    src: item.src.to_string(),
                    duration: item.seconds,
                    tip: item.badge.to_string(),
                    alt: item.alt.to_string(),
                },
            )
            .collect(),
        default_video_id: Some(DEFAULT_VIDEO_ID.to_string()),
    }
}

/// 看板：分组 l1–l4 与任务 t1–t10。
fn board() -> Value {
    json!({
        "lanes": [
            lane("l1", "今日重点", LANE_COLORS[0], 0, false, vec![
                task("t1", "完成看板拖拽交互", 1, false, "high", "2026-11-20", &["交互"]),
                task("t2", "跨组移动与落点提示", 2, true, "mid", "2026-11-20", &[]),
                task("t3", "组内排序", 2, true, "mid", "2026-11-20", &[]),
                task(
                    "t4",
                    "把提醒管理里的文案、视频与背景图串成一条真正能用的配置链路",
                    2, false, "high", "2026-11-21", &[],
                ),
                task("t5", "整理 M3 需求清单", 1, false, "mid", "2026-11-22", &["需求"]),
            ]),
            lane("l2", "本周交付", LANE_COLORS[1], 0, false, vec![
                task("t6", "锁屏播放器白噪音", 1, false, "high", "2026-11-23", &["播放器"]),
                task("t7", "音量与静音联动", 2, true, "mid", "2026-11-23", &[]),
                task("t8", "休息完成三种策略", 2, false, "low", "2026-11-24", &[]),
            ]),
            lane("l3", "例行维护", LANE_COLORS[2], 1, false, vec![
                task("t9", "清理旧配置迁移脚本", 1, true, "low", "2026-11-25", &["技术债"]),
            ]),
            lane("l4", "想法收集", LANE_COLORS[3], 1, true, vec![
                task("t10", "语音提醒文案库", 1, false, "low", "", &["灵感"]),
            ]),
        ],
        "lines": DEFAULT_BOARD_LINES,
        "laneWidth": DEFAULT_LANE_WIDTH,
    })
}

/// 组装一个看板分组。
fn lane(id: &str, name: &str, color: &str, row: u8, folded: bool, tasks: Vec<Value>) -> Value {
    json!({
        "id": id,
        "name": name,
        "color": color,
        "row": row,
        "folded": folded,
        "mode": "card",
        "tasks": tasks,
    })
}

/// 今日清单 n1–n4。
fn today() -> Value {
    json!({
        "items": [
            task("n1", "把提醒管理的信息架构收尾", 1, false, "high", "2026-11-19", &["设计"]),
            task("n2", "整理本周内容管理素材", 2, true, "mid", "2026-11-19", &["内容"]),
            task("n3", "给锁屏补上今日任务浮层", 2, false, "high", "2026-11-20", &["锁屏"]),
            task("n4", "晚上跑步 40 分钟", 1, false, "low", "", &["健康"]),
        ],
    })
}

/// 今日任务模板 tp1–tp3，每个模板三条条目且条目自带稳定 id。
fn templates() -> Value {
    json!([
        template(
            "tp1",
            "专注三件事",
            [
                "列出今天最重要的三件事",
                "先做最难的 90 分钟",
                "留出一段不看屏幕的休息",
            ],
            [1, 2, 1],
        ),
        template(
            "tp2",
            "例会日",
            [
                "会前整理要同步的三点",
                "会中记录待办与负责人",
                "会后发出会议结论",
            ],
            [1, 1, 1],
        ),
        template(
            "tp3",
            "身体照顾",
            [
                "每小时起身活动两分钟",
                "午间做一组肩颈拉伸",
                "晚上散步 30 分钟",
            ],
            [1, 1, 1],
        ),
    ])
}

/// 组装一条种子任务：保留原型里的优先级、截止日期与标签，界面暂不展示。
fn task(
    id: &str,
    title: &str,
    level: u8,
    done: bool,
    pri: &str,
    due: &str,
    tags: &[&str],
) -> Value {
    json!({
        "id": id,
        "title": title,
        "level": level,
        "done": done,
        "pri": pri,
        "due": due,
        "tags": tags,
    })
}

/// 组装一个模板；条目标题与层级一一对应，条目 id 为 `<模板 id>-i<序号>`。
fn template(id: &str, name: &str, titles: [&str; 3], levels: [u8; 3]) -> Value {
    let items: Vec<Value> = titles
        .iter()
        .zip(levels)
        .enumerate()
        .map(|(index, (title, level))| {
            json!({
                "id": format!("{id}-i{}", index + 1),
                "title": title,
                "level": level,
                "done": false,
            })
        })
        .collect();
    json!({ "id": id, "name": name, "items": items })
}
