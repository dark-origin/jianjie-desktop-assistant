//! 会话状态机：锁屏预提醒卡、弹窗提醒卡、整屏预览页与健康锁屏。
//!
//! 一次只允许一个会话。这里只算状态与文案，返回副作用事件列表（开窗、关窗、
//! 提示条、重排提醒、播放提示音），由应用层执行。计时全部用传入的时间戳计算，
//! 不累加，因此暂停、拖动进度、自动关闭都能精确复现。

use crate::domain::model::{
    AppConfig, CommandError, DurationUnit, ExitMethod, ExitReason, Id, Library, LibraryItem,
    LibraryKind, LockMode, LockSessionView, PopupPosition, PreviewRequest, Reminder,
    ReminderCardView, ReminderKind, SessionForm, SessionKind, SessionView, ToastKind,
};
use crate::domain::pick::{Picked, pick_content};
use crate::domain::scheduler::FirePlan;
use crate::domain::text;

/// 预览锁屏的固定时长（秒）：视频 60 秒。
pub const PREVIEW_VIDEO_SEC: u32 = 60;
/// 预览背景图的固定时长（秒）。
pub const PREVIEW_IMAGE_SEC: u32 = 45;
/// 正式休息完成后自动关闭的秒数。
pub const COMPLETE_AUTO_CLOSE_SEC: u32 = 15;
/// 没有可用内容时的兜底封面。
const FALLBACK_COVER: &str = "/assets/stock/plant.jpg";
/// 没有可用背景时的兜底底图。
const FALLBACK_BG: &str = "/assets/stock/plant.jpg";
/// 预览模式的固定底部提示。
const PREVIEW_HINT: &str = "预览态可随时按 ESC 退出，不计入休息时长";

/// 会话对外的副作用。
#[derive(Debug, Clone, PartialEq)]
pub enum SessionEffect {
    /// 打开卡片窗口。
    OpenCard {
        /// 窗口标识：`prelock` 或 `popup`。
        label: String,
        /// 卡片形态。
        form: SessionForm,
        /// 落点。
        position: PopupPosition,
    },
    /// 关闭卡片窗口。
    CloseCard {
        /// 窗口标识。
        label: String,
    },
    /// 打开健康锁屏窗口。
    OpenLock,
    /// 关闭健康锁屏窗口。
    CloseLock,
    /// 推一条提示条。
    Toast {
        /// 语义色。
        kind: ToastKind,
        /// 标题。
        title: String,
        /// 正文。
        body: String,
    },
    /// 舞台全屏开始：暂停全部提醒。
    PauseAll,
    /// 舞台全屏结束：只解除全屏这一层。
    ResumeStage,
    /// 重排某条提醒的下次触发。
    Reschedule {
        /// 提醒 id。
        reminder_id: Id,
    },
    /// 稍后提醒：把下次触发改成现在加分钟数。
    Snooze {
        /// 提醒 id。
        reminder_id: Id,
        /// 分钟数。
        minutes: u32,
    },
    /// 播放提示音。
    Cue {
        /// `true` 为开始音，`false` 为结束音。
        start: bool,
    },
}

/// 会话运行时的私有计时状态。
#[derive(Debug, Default)]
struct Timing {
    /// 卡片倒计时归零时刻（弹窗卡自动收起、预提醒进锁屏）。
    card_deadline: Option<i64>,
    /// 锁屏开始时刻。
    lock_started: Option<i64>,
    /// 本次暂停的起点。
    paused_at: Option<i64>,
    /// 累计暂停毫秒数。
    paused_total: i64,
    /// 进入完成层的时刻。
    completed_at: Option<i64>,
    /// 进入锁屏前的会话是否带来源提醒。
    reminder_id: Option<Id>,
}

/// 当前会话。
#[derive(Debug, Default)]
pub struct Session {
    /// 形态。
    kind: Option<SessionKind>,
    /// 卡片显示形态。
    form: SessionForm,
    /// 是否预览。
    preview: bool,
    /// 卡片数据。
    card: Option<ReminderCardView>,
    /// 锁屏数据。
    lock: Option<LockSessionView>,
    /// 私有计时。
    timing: Timing,
}

/// 把秒数折算成卡片倒计时用的整数秒。
fn card_seconds(value: u32) -> u32 {
    value
}

/// 从内容库与提醒里挑出的展示内容。
struct Content {
    /// 展示形态。
    mode: LockMode,
    /// 视频。
    video: Option<LibraryItem>,
    /// 背景图。
    bg: Option<LibraryItem>,
}

impl Content {
    /// 由挑选结果构造。
    fn from_picked(picked: Picked) -> Self {
        Self {
            mode: picked.mode,
            video: picked.video,
            bg: picked.bg,
        }
    }

    /// 封面地址：背景图优先，其次视频封面，最后兜底。
    fn cover(&self) -> String {
        self.bg
            .as_ref()
            .map(|item| item.src.clone())
            .filter(|src| !src.is_empty())
            .or_else(|| self.video.as_ref().map(|item| item.cover.clone()))
            .unwrap_or_else(|| FALLBACK_COVER.to_string())
    }

    /// 封面替代文本。
    fn alt(&self, fallback_title: &str) -> String {
        self.bg
            .as_ref()
            .map(|item| item.alt.clone())
            .filter(|alt| !alt.is_empty())
            .unwrap_or_else(|| {
                if fallback_title.is_empty() {
                    String::new()
                } else {
                    fallback_title.to_string()
                }
            })
    }
}

impl Session {
    /// 当前会话形态。
    pub fn kind(&self) -> SessionKind {
        self.kind.unwrap_or(SessionKind::None)
    }

    /// 是否是打开着的健康锁屏。
    pub fn is_locked(&self) -> bool {
        self.kind() == SessionKind::Lock
    }

    /// 是否开着卡片或整屏预览页（会挡住到点触发）。
    pub fn is_card_open(&self) -> bool {
        matches!(self.kind(), SessionKind::Prelock | SessionKind::Popup)
    }

    /// 组装会话视图。
    ///
    /// 白噪音库由应用层在 [`SessionView::noises`] 上补充，这里留空。
    pub fn view(&self, paused: bool) -> SessionView {
        SessionView {
            kind: self.kind(),
            form: self.form,
            preview: self.preview,
            card: self.card.clone(),
            lock: self.lock.clone(),
            paused,
            noises: Vec::new(),
            noise_default_id: String::new(),
        }
    }

    /// 进入锁屏前的来源提醒 id。
    pub fn reminder_id(&self) -> Option<&str> {
        self.timing.reminder_id.as_deref()
    }

    /// 关闭当前会话，返回需要执行的关窗副作用。
    fn clear(&mut self) -> Vec<SessionEffect> {
        let effects = match self.kind() {
            SessionKind::Prelock => vec![SessionEffect::CloseCard {
                label: "prelock".into(),
            }],
            SessionKind::Popup => vec![SessionEffect::CloseCard {
                label: "popup".into(),
            }],
            SessionKind::Lock => vec![SessionEffect::CloseLock],
            SessionKind::None => Vec::new(),
        };
        self.kind = None;
        self.card = None;
        self.lock = None;
        self.preview = false;
        self.timing = Timing::default();
        effects
    }

    /// 拼一张锁屏预提醒卡。
    fn prelock_card(
        reminder: &Reminder,
        content: &Content,
        config: &AppConfig,
        seconds: u32,
    ) -> ReminderCardView {
        let template = if config.pre_body.is_empty() {
            reminder.body.clone()
        } else {
            config.pre_body.clone()
        };
        let text = template.replace("{remaining}", &text::fmt_span(f64::from(seconds)));
        let title = if reminder.title.is_empty() {
            "该休息一下了".to_string()
        } else {
            reminder.title.clone()
        };
        ReminderCardView {
            kind: ReminderKind::Lock,
            reminder_id: reminder.id.clone(),
            flag: reminder.name.clone(),
            img: content.cover(),
            alt: content.alt(&title),
            title_count: title.chars().count() as u32,
            title,
            text,
            kicker: "锁屏预提醒".into(),
            position: config.position,
            position_label: text::position_label(config.position).to_string(),
            countdown_sec: seconds,
            hold_sec: 0,
            snooze: config.snooze.clone(),
            videos: Vec::new(),
            pre_body: template,
            noise_enabled: reminder.noise_enabled,
            noise_id: reminder.noise_id.clone(),
        }
    }

    /// 拼一张弹窗提醒卡。
    fn popup_card(
        reminder: &Reminder,
        content: &Content,
        config: &AppConfig,
        library: &Library,
    ) -> ReminderCardView {
        let title = if reminder.title.is_empty() {
            "该休息一下了".to_string()
        } else {
            reminder.title.clone()
        };
        let videos: Vec<_> = library
            .items
            .iter()
            .filter(|item| item.kind == LibraryKind::Video)
            .cloned()
            .collect();
        let position = reminder.position.unwrap_or(config.position);
        ReminderCardView {
            kind: ReminderKind::Popup,
            reminder_id: reminder.id.clone(),
            flag: reminder.name.clone(),
            img: content.cover(),
            alt: content.alt(&title),
            title_count: title.chars().count() as u32,
            text: reminder.body.clone(),
            title,
            kicker: text::schedule_text(reminder),
            position,
            position_label: text::position_label(position).to_string(),
            countdown_sec: reminder.popup_hold,
            hold_sec: reminder.popup_hold,
            snooze: config.snooze.clone(),
            videos,
            pre_body: config.pre_body.clone(),
            noise_enabled: reminder.noise_enabled,
            noise_id: reminder.noise_id.clone(),
        }
    }
}

/// 把视频列表里当前视频提到首位。
fn order_videos(videos: &[LibraryItem], featured: Option<&LibraryItem>) -> Vec<LibraryItem> {
    let Some(featured) = featured else {
        return videos.to_vec();
    };
    let mut ordered = vec![featured.clone()];
    ordered.extend(videos.iter().filter(|item| item.id != featured.id).cloned());
    ordered
}

/// 拼一份锁屏视图。
///
/// 两种来源：内容库条目（试播）与提醒。预览时长固定 60 秒（背景图 45 秒），
/// 正式休息取设置里的休息时长。
fn build_lock(
    reminder: Option<&Reminder>,
    item: Option<&LibraryItem>,
    config: &AppConfig,
    library: &Library,
    preview: bool,
) -> LockSessionView {
    let videos: Vec<LibraryItem> = library
        .items
        .iter()
        .filter(|entry| entry.kind == LibraryKind::Video)
        .cloned()
        .collect();

    if let Some(item) = item {
        let is_video = item.kind == LibraryKind::Video;
        let featured = if is_video {
            videos
                .iter()
                .find(|entry| entry.id == item.id)
                .cloned()
                .or_else(|| Some(item.clone()))
        } else {
            None
        };
        let duration = if preview {
            if is_video {
                PREVIEW_VIDEO_SEC
            } else {
                PREVIEW_IMAGE_SEC
            }
        } else if is_video {
            item.duration
        } else {
            PREVIEW_VIDEO_SEC
        };
        return LockSessionView {
            preview,
            mode: if is_video {
                LockMode::Video
            } else {
                LockMode::Image
            },
            kicker: if is_video {
                "内容管理试播".into()
            } else {
                "背景图试播".into()
            },
            when: if is_video {
                format!("视频 · {}", text::fmt_clock(f64::from(item.duration)))
            } else {
                "背景图".into()
            },
            title: item.title.clone(),
            body: if is_video {
                item.tip.clone()
            } else {
                "这张图会作为锁屏背后的整屏底图。".into()
            },
            img: if is_video {
                item.cover.clone()
            } else {
                item.src.clone()
            },
            bg: if is_video {
                String::new()
            } else {
                item.src.clone()
            },
            alt: item.alt.clone(),
            media_title: item.title.clone(),
            duration_sec: duration,
            elapsed_sec: 0,
            playing: true,
            complete: false,
            complete_title: String::new(),
            complete_text: String::new(),
            auto_close_left: 0,
            exit_hint: if preview {
                PREVIEW_HINT.into()
            } else {
                text::exit_hint(config)
            },
            exit_button_text: if preview {
                "退出预览".into()
            } else {
                "退出".into()
            },
            videos: order_videos(&videos, featured.as_ref()),
            video_duration: featured.as_ref().map(|entry| entry.duration).unwrap_or(0),
            video_has_file: featured
                .as_ref()
                .map(|entry| !entry.src.is_empty())
                .unwrap_or(false),
            stage_fullscreen: false,
            exit_method: config.exit_method,
            cue_start: config.cue_start,
            cue_end: config.cue_end,
            volume: config.volume,
            cue_volume: config.cue_volume,
            noise_enabled: false,
            noise_id: "default".into(),
        };
    }

    let fallback = Reminder {
        id: String::new(),
        name: String::new(),
        kind: ReminderKind::Lock,
        enabled: true,
        mode: crate::domain::model::ReminderMode::Interval,
        gap: 45,
        gap_unit: None,
        from: String::new(),
        to: String::new(),
        times: Vec::new(),
        lock_duration: 0,
        lock_duration_unit: DurationUnit::Min,
        title: "休息一下".into(),
        body: "离开屏幕走动一下，让眼睛放松。".into(),
        content_bg: crate::domain::pick::RANDOM_CONTENT.into(),
        popup_hold: 20,
        popup_hold_unit: DurationUnit::Min,
        noise_enabled: false,
        noise_id: "default".into(),
        position: None,
    };
    let chosen = reminder.unwrap_or(&fallback);
    let (picked, _) = pick_content(chosen, config, library, None);
    let content = Content::from_picked(picked);
    let mode = content.mode;
    let writing = chosen.body.clone();
    let fallback_body = if mode == LockMode::Image {
        "把视线从屏幕移开，慢慢呼吸。".to_string()
    } else {
        content
            .video
            .as_ref()
            .map(|entry| entry.tip.clone())
            .filter(|tip| !tip.is_empty())
            .unwrap_or_else(|| "跟着视频慢慢活动，把呼吸放慢。".to_string())
    };
    let body = if writing.contains("{remaining}") || writing.is_empty() {
        fallback_body
    } else {
        writing
    };
    let duration = if preview {
        if mode == LockMode::Image {
            PREVIEW_IMAGE_SEC
        } else {
            PREVIEW_VIDEO_SEC
        }
    } else if chosen.lock_duration > 0 {
        // 锁屏时长按每条提醒独立设置；0 表示跟随默认值。
        chosen.lock_duration * 60
    } else {
        config.duration.max(1) * 60
    };
    LockSessionView {
        preview,
        mode,
        kicker: chosen.name.clone(),
        when: if mode == LockMode::Image {
            "背景图 · 整屏铺满".into()
        } else {
            format!(
                "视频 · {}",
                text::fmt_clock(f64::from(
                    content
                        .video
                        .as_ref()
                        .map(|entry| entry.duration)
                        .unwrap_or(0)
                ))
            )
        },
        title: chosen.title.clone(),
        body,
        img: if mode == LockMode::Image {
            content
                .bg
                .as_ref()
                .map(|entry| entry.src.clone())
                .filter(|src| !src.is_empty())
                .unwrap_or_else(|| FALLBACK_BG.to_string())
        } else {
            content.cover()
        },
        bg: content
            .bg
            .as_ref()
            .map(|entry| entry.src.clone())
            .unwrap_or_default(),
        alt: content.alt(&chosen.title),
        media_title: content
            .video
            .as_ref()
            .map(|entry| entry.title.clone())
            .or_else(|| content.bg.as_ref().map(|entry| entry.title.clone()))
            .unwrap_or_default(),
        duration_sec: duration,
        elapsed_sec: 0,
        playing: true,
        complete: false,
        complete_title: String::new(),
        complete_text: String::new(),
        auto_close_left: 0,
        exit_hint: if preview {
            PREVIEW_HINT.into()
        } else {
            text::exit_hint(config)
        },
        exit_button_text: if preview {
            "退出预览".into()
        } else {
            "退出".into()
        },
        videos: if mode == LockMode::Video {
            order_videos(&videos, content.video.as_ref())
        } else {
            Vec::new()
        },
        video_duration: content
            .video
            .as_ref()
            .map(|entry| entry.duration)
            .unwrap_or(0),
        video_has_file: content
            .video
            .as_ref()
            .map(|entry| !entry.src.is_empty())
            .unwrap_or(false),
        stage_fullscreen: false,
        exit_method: config.exit_method,
        cue_start: config.cue_start,
        cue_end: config.cue_end,
        volume: config.volume,
        cue_volume: config.cue_volume,
        noise_enabled: chosen.noise_enabled,
        noise_id: chosen.noise_id.clone(),
    }
}

impl Session {
    /// 按调度事件打开会话：预提醒卡、直接锁屏或弹窗卡。
    pub fn open_from_fire(
        &mut self,
        plan: FirePlan,
        reminder: &Reminder,
        config: &AppConfig,
        library: &Library,
        last_random_bg: &mut Option<String>,
        now: i64,
    ) -> Vec<SessionEffect> {
        let label = match plan {
            FirePlan::Prelock => "prelock",
            FirePlan::Popup => "popup",
            FirePlan::Lock => "lock",
        };
        if plan == FirePlan::Lock {
            return self.start_lock(Some(reminder), None, config, library, now, false);
        }

        // 先关掉上一张卡片：同一时间只允许一个会话，旧卡片窗口不能残留。
        let mut effects = self.clear();
        let (picked, next_random) =
            pick_content(reminder, config, library, last_random_bg.as_deref());
        *last_random_bg = next_random;
        let content = Content::from_picked(picked);
        let card = if plan == FirePlan::Prelock {
            Self::prelock_card(reminder, &content, config, config.advance)
        } else {
            Self::popup_card(reminder, &content, config, library)
        };
        let seconds = card_seconds(card.countdown_sec);
        self.kind = Some(if plan == FirePlan::Prelock {
            SessionKind::Prelock
        } else {
            SessionKind::Popup
        });
        self.form = SessionForm::Fullscreen;
        self.preview = false;
        self.card = Some(card);
        self.lock = None;
        self.timing = Timing {
            card_deadline: if seconds > 0 {
                Some(now + i64::from(seconds) * 1000)
            } else {
                None
            },
            reminder_id: Some(reminder.id.clone()),
            ..Timing::default()
        };
        effects.push(SessionEffect::OpenCard {
            label: label.into(),
            form: SessionForm::Fullscreen,
            position: config.position,
        });
        effects
    }

    /// 打开一个预览会话。
    ///
    /// # Errors
    /// 锁屏进行中再要求开锁屏时返回 `session-busy`；请求里没有可用内容时返回
    /// `session-empty`。
    pub fn open_preview(
        &mut self,
        request: &PreviewRequest,
        config: &AppConfig,
        reminders: &[Reminder],
        library: &Library,
        now: i64,
    ) -> Result<Vec<SessionEffect>, CommandError> {
        if self.is_locked() {
            return Err(CommandError {
                ok: false,
                code: "session-busy".into(),
                message: "健康锁屏已在进行。".into(),
                stale: None,
            });
        }
        let item = request
            .item_id
            .as_deref()
            .and_then(|id| library.items.iter().find(|entry| entry.id == id));

        if request.kind == SessionKind::Lock || item.is_some() {
            let owned = request.reminder.clone();
            let reminder = owned
                .as_ref()
                .or_else(|| self.resolve_reminder(request, reminders));
            return Ok(self.start_lock(reminder, item, config, library, now, true));
        }

        let owned = request.reminder.clone();
        let Some(reminder) = owned
            .as_ref()
            .or_else(|| self.resolve_reminder(request, reminders))
        else {
            return Err(CommandError {
                ok: false,
                code: "session-empty".into(),
                message: "还没有这类提醒。".into(),
                stale: None,
            });
        };
        let form = request.form.unwrap_or(SessionForm::Fullscreen);
        let kind = if request.kind == SessionKind::Popup {
            SessionKind::Popup
        } else {
            SessionKind::Prelock
        };
        let (picked, _) = pick_content(reminder, config, library, None);
        let content = Content::from_picked(picked);
        let card = if kind == SessionKind::Popup {
            Self::popup_card(reminder, &content, config, library)
        } else {
            Self::prelock_card(reminder, &content, config, config.advance)
        };
        // 卡片类预览顶掉已有卡片，旧卡片窗口先关掉。
        let position = card.position;
        let mut effects = self.clear();
        let seconds = card_seconds(card.countdown_sec);
        self.kind = Some(kind);
        self.form = form;
        self.preview = true;
        self.card = Some(card);
        self.lock = None;
        self.timing = Timing {
            card_deadline: if seconds > 0 {
                Some(now + i64::from(seconds) * 1000)
            } else {
                None
            },
            reminder_id: Some(reminder.id.clone()),
            ..Timing::default()
        };
        effects.push(SessionEffect::OpenCard {
            label: if kind == SessionKind::Popup {
                "popup".into()
            } else {
                "prelock".into()
            },
            form,
            // 落点以卡片数据为准：弹窗提醒可单独设置位置，未设置时已回退到全局。
            position,
        });
        Ok(effects)
    }

    /// 按请求找提醒：先给的对象、再按 id、最后该类型第一条。
    fn resolve_reminder<'a>(
        &self,
        request: &PreviewRequest,
        reminders: &'a [Reminder],
    ) -> Option<&'a Reminder> {
        let wanted = if request.kind == SessionKind::Popup {
            ReminderKind::Popup
        } else {
            ReminderKind::Lock
        };
        if let Some(found) = request
            .reminder_id
            .as_deref()
            .and_then(|id| reminders.iter().find(|entry| entry.id == id))
        {
            return Some(found);
        }
        reminders.iter().find(|entry| entry.kind == wanted)
    }

    /// 进入锁屏，重置计时。
    fn start_lock(
        &mut self,
        reminder: Option<&Reminder>,
        item: Option<&LibraryItem>,
        config: &AppConfig,
        library: &Library,
        now: i64,
        preview: bool,
    ) -> Vec<SessionEffect> {
        let mut effects = self.clear();
        let view = build_lock(reminder, item, config, library, preview);
        self.kind = Some(SessionKind::Lock);
        self.form = SessionForm::Fullscreen;
        self.preview = preview;
        self.card = None;
        self.lock = Some(view);
        self.timing = Timing {
            lock_started: Some(now),
            reminder_id: reminder.map(|entry| entry.id.clone()),
            ..Timing::default()
        };
        effects.push(SessionEffect::OpenLock);
        if config.cue_start {
            effects.push(SessionEffect::Cue { start: true });
        }
        effects
    }

    /// 每秒推进：卡片倒计时与休息计时。
    ///
    /// # Arguments
    /// - `config`：已生效设置，用于完成层的提示音开关。
    /// - `reminders`：全部提醒，预提醒归零时要按 id 找回来源提醒进正式锁屏。
    /// - `library`：内容库，进锁屏时据此填视频与背景。
    /// - `now`：当前毫秒时间戳。
    pub fn tick(
        &mut self,
        config: &AppConfig,
        reminders: &[Reminder],
        library: &Library,
        now: i64,
    ) -> Vec<SessionEffect> {
        match self.kind() {
            SessionKind::Prelock | SessionKind::Popup => {
                self.tick_card(config, reminders, library, now)
            }
            SessionKind::Lock => self.tick_lock(config, now),
            SessionKind::None => Vec::new(),
        }
    }

    /// 卡片倒计时：归零时预提醒进锁屏、弹窗卡自动收起。
    fn tick_card(
        &mut self,
        config: &AppConfig,
        reminders: &[Reminder],
        library: &Library,
        now: i64,
    ) -> Vec<SessionEffect> {
        let Some(deadline) = self.timing.card_deadline else {
            return Vec::new();
        };
        let left = ((deadline - now) as f64 / 1000.0).ceil() as u32;
        let kind = self.kind();
        if left > 0 {
            if let Some(card) = self.card.as_mut() {
                card.countdown_sec = left;
            }
            return Vec::new();
        }
        if kind == SessionKind::Prelock {
            return self.finish_prelock(config, reminders, library, now);
        }
        let mut effects = self.clear();
        effects.push(SessionEffect::Toast {
            kind: ToastKind::Ok,
            title: "弹窗提醒已收起".into(),
            body: "按弹出时长自动收起，提醒会按原计划继续。".into(),
        });
        effects
    }

    /// 预提醒倒计时归零：进入正式锁屏。
    fn finish_prelock(
        &mut self,
        config: &AppConfig,
        reminders: &[Reminder],
        library: &Library,
        now: i64,
    ) -> Vec<SessionEffect> {
        let id = self.timing.reminder_id.clone().unwrap_or_default();
        let reminder = reminders
            .iter()
            .find(|entry| entry.id == id)
            .or_else(|| {
                reminders
                    .iter()
                    .find(|entry| entry.kind == ReminderKind::Lock)
            })
            .cloned();
        let mut effects = self.clear();
        effects.push(SessionEffect::Toast {
            kind: ToastKind::Ok,
            title: "预提醒结束".into(),
            body: "倒计时归零，已进入健康锁屏。".into(),
        });
        effects.extend(self.start_lock(reminder.as_ref(), None, config, library, now, false));
        effects
    }

    /// 休息计时与完成层推进。
    fn tick_lock(&mut self, config: &AppConfig, now: i64) -> Vec<SessionEffect> {
        let Some(started) = self.timing.lock_started else {
            return Vec::new();
        };
        let mut effects = Vec::new();
        // 暂停期间计时冻结：以暂停起点作为有效「现在」，不把暂停时长算进休息。
        let effective_now = self.timing.paused_at.unwrap_or(now);
        let elapsed_ms = (effective_now - started - self.timing.paused_total).max(0);
        let Some(view) = self.lock.as_mut() else {
            return effects;
        };
        let duration = view.duration_sec;
        view.elapsed_sec = (elapsed_ms / 1000).min(i64::from(duration)) as u32;

        if !view.complete && view.elapsed_sec >= duration {
            let preview = view.preview;
            view.complete = true;
            view.playing = false;
            view.complete_title = if preview {
                "预览结束".into()
            } else {
                "休息完成".into()
            };
            view.complete_text = if preview {
                "这是一次预览，未计入休息时长。".into()
            } else {
                format!(
                    "已休息 {}，工作现场已恢复。",
                    text::fmt_clock(f64::from(view.elapsed_sec))
                )
            };
            view.auto_close_left = if preview { 0 } else { COMPLETE_AUTO_CLOSE_SEC };
            self.timing.completed_at = Some(now);
            if config.cue_end {
                effects.push(SessionEffect::Cue { start: false });
            }
        }

        let complete = view.complete;
        let preview = view.preview;
        if complete
            && !preview
            && let Some(done_at) = self.timing.completed_at
        {
            let left_ms = i64::from(COMPLETE_AUTO_CLOSE_SEC) * 1000 - (now - done_at);
            let left = (left_ms as f64 / 1000.0).ceil().max(0.0) as u32;
            if let Some(view) = self.lock.as_mut() {
                view.auto_close_left = left;
            }
            if left == 0 {
                effects.extend(self.clear());
                effects.push(SessionEffect::Toast {
                    kind: ToastKind::Ok,
                    title: "休息结束".into(),
                    body: "已恢复到进入锁屏前的工作现场。".into(),
                });
            }
        }
        effects
    }

    /// 用户关掉当前卡片或整屏页。
    pub fn dismiss(&mut self) -> Vec<SessionEffect> {
        if self.kind() == SessionKind::None {
            return Vec::new();
        }
        let mut effects = self.clear();
        effects.push(SessionEffect::Toast {
            kind: ToastKind::Ok,
            title: "提示已关闭".into(),
            body: "锁屏计划仍按原规则执行。".into(),
        });
        effects
    }

    /// 稍后提醒：关掉当前卡片，把这条提醒推到几分钟后。
    ///
    /// 推迟本身由调度器执行（调用方收到 `Snooze` 副作用后按当下重排），所以这里
    /// 不需要时间参数。
    pub fn snooze(&mut self, minutes: u32) -> Vec<SessionEffect> {
        let id = self
            .timing
            .reminder_id
            .clone()
            .or_else(|| self.card.as_ref().map(|card| card.reminder_id.clone()))
            .unwrap_or_default();
        if id.is_empty() {
            return Vec::new();
        }
        let mut effects = self.clear();
        let minutes = minutes.max(1);
        effects.push(SessionEffect::Snooze {
            reminder_id: id,
            minutes,
        });
        effects.push(SessionEffect::Toast {
            kind: ToastKind::Ok,
            title: format!("已稍后 {minutes} 分钟"),
            body: "到时会再次打开预提醒页面。".into(),
        });
        effects
    }

    /// 取消本次锁屏：关掉卡片并按原规则重排。
    pub fn cancel_lock(&mut self) -> Vec<SessionEffect> {
        let id = self.timing.reminder_id.clone().unwrap_or_default();
        if id.is_empty() {
            return Vec::new();
        }
        let mut effects = self.clear();
        effects.push(SessionEffect::Reschedule { reminder_id: id });
        effects.push(SessionEffect::Toast {
            kind: ToastKind::Ok,
            title: "本次锁屏已取消".into(),
            body: "提醒会按原规则重新计时。".into(),
        });
        effects
    }

    /// 现在锁屏：跳过倒计时，按卡片来源进入正式锁屏。
    pub fn lock_now(
        &mut self,
        config: &AppConfig,
        reminders: &[Reminder],
        library: &Library,
        now: i64,
    ) -> Vec<SessionEffect> {
        let id = self.timing.reminder_id.clone().unwrap_or_default();
        let reminder = reminders.iter().find(|entry| entry.id == id).cloned();
        self.start_lock(reminder.as_ref(), None, config, library, now, false)
    }

    /// 暂停或继续休息计时。
    pub fn lock_toggle(&mut self, now: i64) -> Vec<SessionEffect> {
        let Some(view) = self.lock.as_mut() else {
            return Vec::new();
        };
        if view.complete {
            return Vec::new();
        }
        if view.playing {
            view.playing = false;
            self.timing.paused_at = Some(now);
        } else {
            view.playing = true;
            if let Some(at) = self.timing.paused_at.take() {
                self.timing.paused_total += now - at;
            }
        }
        Vec::new()
    }

    /// 拖动进度条：按秒数改写起点，拖到最右即完成。
    ///
    /// 暂停中计时以暂停起点为准，拖动也必须用同一基准，否则回退会把暂停时长
    /// 算进休息、拖到底也进不了完成层。已经进入完成层后不再响应拖动，避免把
    /// 自动关闭计时一起清掉。
    pub fn lock_seek(&mut self, seconds: u32, now: i64) -> Vec<SessionEffect> {
        let Some(view) = self.lock.as_ref() else {
            return Vec::new();
        };
        if view.complete {
            return Vec::new();
        }
        let base = self.timing.paused_at.unwrap_or(now);
        let elapsed_ms = i64::from(seconds) * 1000;
        self.timing.lock_started = Some(base - self.timing.paused_total - elapsed_ms);
        if let Some(view) = self.lock.as_mut() {
            view.elapsed_sec = seconds.min(view.duration_sec);
            if view.elapsed_sec >= view.duration_sec {
                view.playing = false;
            }
        }
        Vec::new()
    }

    /// 点「休息完成」：正式休息直接结束锁屏，不弹完成层；预览保留完成层。
    pub fn lock_complete(&mut self, config: &AppConfig, now: i64) -> Vec<SessionEffect> {
        let Some(view) = self.lock.as_ref() else {
            return Vec::new();
        };
        if view.complete {
            return Vec::new();
        }
        if view.preview {
            // 预览态保留完成层提示，让用户看清预览已结束。
            return self.complete_preview(config, now);
        }
        let mut effects = Vec::new();
        effects.extend(self.clear());
        if config.cue_end {
            effects.push(SessionEffect::Cue { start: false });
        }
        effects
    }

    /// 预览态的完成层展示：与原逻辑一致。
    fn complete_preview(&mut self, config: &AppConfig, now: i64) -> Vec<SessionEffect> {
        let mut effects = Vec::new();
        let Some(view) = self.lock.as_mut() else {
            return effects;
        };
        view.elapsed_sec = view.duration_sec;
        view.playing = false;
        view.complete = true;
        view.complete_title = "预览结束".into();
        view.complete_text = "这是一次预览，未计入休息时长。".into();
        view.auto_close_left = 0;
        self.timing.completed_at = Some(now);
        if config.cue_end {
            effects.push(SessionEffect::Cue { start: false });
        }
        effects
    }

    /// 退出锁屏：关窗；未进完成层时补结束提示音。
    ///
    /// 预览态任何手势都接受（R08-21：预览里 Esc 始终可退）；正式态按已生效的
    /// 退出方式放行，`reason` 为 `None` 表示按钮或内部退出，一律接受。
    ///
    /// # Arguments
    /// - `config`：已生效设置，用于结束提示音开关。
    /// - `reason`：用户手势来源；`None` 为按钮/内部退出。
    pub fn lock_exit(
        &mut self,
        config: &AppConfig,
        reason: Option<ExitReason>,
    ) -> Vec<SessionEffect> {
        if !self.is_locked() {
            return Vec::new();
        }
        let Some(view) = self.lock.as_ref() else {
            return Vec::new();
        };
        if !view.preview
            && let Some(reason) = reason
            && Self::exit_method_for(reason) != view.exit_method
        {
            return Vec::new();
        }
        let completed = view.complete;
        let fullscreen = view.stage_fullscreen;
        let mut effects = Vec::new();
        if fullscreen {
            effects.push(SessionEffect::ResumeStage);
        }
        if !completed && config.cue_end {
            effects.push(SessionEffect::Cue { start: false });
        }
        effects.extend(self.clear());
        effects
    }

    /// 手势来源到退出方式的映射：规则表只有这一份，视图不必复制。
    fn exit_method_for(reason: ExitReason) -> ExitMethod {
        match reason {
            ExitReason::Button => ExitMethod::Button,
            ExitReason::Esc => ExitMethod::Button,
            ExitReason::Click => ExitMethod::Button,
            ExitReason::DoubleClick => ExitMethod::Button,
            ExitReason::Hotkey => ExitMethod::Button,
        }
    }

    /// 舞台全屏开关。背景图模式没有全屏按钮。
    ///
    /// # Errors
    /// 当前不是视频画面时返回 `not-video`。
    pub fn stage_fullscreen(&mut self, on: bool) -> Result<Vec<SessionEffect>, CommandError> {
        let Some(view) = self.lock.as_mut() else {
            return Ok(Vec::new());
        };
        if on && view.mode == LockMode::Image {
            return Err(CommandError {
                ok: false,
                code: "not-video".into(),
                message: "当前不是视频画面".into(),
                stale: None,
            });
        }
        if view.stage_fullscreen == on {
            return Ok(Vec::new());
        }
        view.stage_fullscreen = on;
        Ok(vec![if on {
            SessionEffect::PauseAll
        } else {
            SessionEffect::ResumeStage
        }])
    }
}
