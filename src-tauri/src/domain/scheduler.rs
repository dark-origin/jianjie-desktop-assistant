//! 调度器：到点判定、下次触发、暂停机与到点计划。
//!
//! 全部规则的时间来源都由调用方传入（毫秒时间戳，本地时区语义），本模块不读系统
//! 时钟、不碰窗口。`tick` 与 `check_pause_window` 只返回事件列表，开窗、弹提示条、
//! 刷新托盘由应用层执行，因此每条规则都能写成断言。

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::domain::clock;
use crate::domain::model::{
    AppConfig, Id, PauseSource, Reminder, ReminderKind, ReminderMode, SchedulerView,
};

/// 过期的提醒不再补：与上次触发相差超过这个毫秒数就跳过。
pub const MISS_SKIP_MS: i64 = 60_000;

/// 暂停时段的检查间隔（毫秒），对应 R06-08。
pub const PAUSE_CHECK_MS: i64 = 20_000;

/// 到点后该打开什么。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirePlan {
    /// 锁屏型且提前时间大于零：先弹预提醒卡。
    Prelock,
    /// 锁屏型且提前时间为零：直接进锁屏。
    Lock,
    /// 弹窗型：弹角落卡。
    Popup,
}

/// 调度规则产生的事件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SchedulerEvent {
    /// 一条提醒到点。
    Fire {
        /// 提醒 id。
        reminder_id: Id,
        /// 到点去向。
        plan: FirePlan,
    },
    /// 一条提醒已过期，本次跳过。
    Missed {
        /// 提醒 id。
        reminder_id: Id,
    },
    /// 进入暂停时段。
    WindowPauseStarted {
        /// 时段结束文字，用于提示条。
        pause_to: String,
    },
    /// 离开暂停时段。
    WindowPauseEnded,
    /// 下次触发表被重排。
    Rescheduled,
}

/// 调度运行时：暂停来源、下次触发表与若干跨次调用要记住的状态。
#[derive(Debug, Default)]
pub struct Scheduler {
    /// 当前暂停来源；`None` 表示正常运行。
    reason: Option<PauseSource>,
    /// 暂停时段结束文字，跟随已生效设置。
    pause_to: String,
    /// 每个提醒的下次触发时间戳。
    next_fire: BTreeMap<Id, i64>,
    /// 每个提醒的上次触发时间戳，间隔型据此推进。
    last_fired: BTreeMap<Id, i64>,
    /// 上一次看到的间隔分钟数，用于识别改动。
    gap_seen: HashMap<Id, u32>,
    /// 用户在时段内手动恢复过的时段键，形如 `12:00-13:30`。
    suppressed: HashSet<String>,
    /// 上一次随机挑中的背景 id，避免连续重复。
    pub last_random_bg: Option<String>,
}

impl Scheduler {
    /// 当前暂停来源。
    pub fn reason(&self) -> Option<PauseSource> {
        self.reason
    }

    /// 当前是否处于暂停。
    pub fn is_paused(&self) -> bool {
        self.reason.is_some()
    }

    /// 每个提醒的下次触发时间表。
    pub fn next_fire(&self) -> &BTreeMap<Id, i64> {
        &self.next_fire
    }

    /// 某条提醒的上次触发时间。
    pub fn last_fired(&self, id: &str) -> Option<i64> {
        self.last_fired.get(id).copied()
    }

    /// 暂停时段键，与抑制集合共用。
    fn window_key(config: &AppConfig) -> String {
        format!("{}-{}", config.pause_from, config.pause_to)
    }

    /// 本时段是否已手动恢复过。
    pub fn window_suppressed(&self, config: &AppConfig) -> bool {
        self.suppressed.contains(&Self::window_key(config))
    }

    /// 此刻是否落在暂停时段内。
    pub fn in_pause_window(config: &AppConfig, now: i64) -> bool {
        if !config.pause_window {
            return false;
        }
        clock::in_window(&config.pause_from, &config.pause_to, clock::minutes_of(now))
    }

    /// 进入暂停，只记录第一个来源。
    ///
    /// # Returns
    /// 本次是否真的进入暂停；已经在暂停中返回 `false`。
    pub fn pause(&mut self, reason: PauseSource, config: &AppConfig) -> bool {
        if self.reason.is_some() {
            return false;
        }
        self.reason = Some(reason);
        self.pause_to = if reason == PauseSource::Window {
            config.pause_to.clone()
        } else {
            String::new()
        };
        true
    }

    /// 解除暂停。
    ///
    /// # Returns
    /// 指定来源时只在来源一致时解除；本次是否真的解除了暂停。
    pub fn resume(&mut self, reason: Option<PauseSource>) -> bool {
        let Some(current) = self.reason else {
            return false;
        };
        if let Some(expected) = reason
            && current != expected
        {
            return false;
        }
        self.reason = None;
        self.pause_to.clear();
        true
    }

    /// 用户手动恢复：解除暂停，并记录本时段不再自动暂停（R06-11）。
    pub fn resume_by_user(&mut self, config: &AppConfig, now: i64) {
        if !self.resume(None) {
            return;
        }
        if Self::in_pause_window(config, now) {
            self.suppressed.insert(Self::window_key(config));
        }
    }

    /// 暂停时段的检查：进入时段自动暂停，离开自动恢复（R06-08）。
    pub fn check_pause_window(&mut self, config: &AppConfig, now: i64) -> Vec<SchedulerEvent> {
        if !Self::in_pause_window(config, now) {
            self.suppressed.clear();
            if self.resume(Some(PauseSource::Window)) {
                return vec![SchedulerEvent::WindowPauseEnded];
            }
            return Vec::new();
        }

        let key = Self::window_key(config);
        self.suppressed.retain(|entry| entry == &key);
        if self.reason.is_some() || self.suppressed.contains(&key) {
            return Vec::new();
        }
        if self.pause(PauseSource::Window, config) {
            return vec![SchedulerEvent::WindowPauseStarted {
                pause_to: self.pause_to.clone(),
            }];
        }
        Vec::new()
    }

    /// 锁屏型提醒的提前量（毫秒）；弹窗型或提前时间为零时为 0。
    fn advance_lead_ms(reminder: &Reminder) -> i64 {
        if reminder.kind != ReminderKind::Lock || reminder.advance == 0 {
            return 0;
        }
        i64::from(reminder.advance) * 1000
    }

    /// 定时提醒的下一次触发：今天未来最近的时间点，没有则明天最早一组。
    fn next_fixed_at(reminder: &Reminder, now: i64) -> i64 {
        let candidates: Vec<i64> = reminder
            .times
            .iter()
            .filter_map(|time| clock::next_daily_at(now, time))
            .collect();
        candidates.into_iter().min().unwrap_or(now + clock::DAY_MS)
    }

    /// 间隔提醒的下一次触发：上次触发加间隔，落在生效时段内。
    fn next_interval_at(&self, reminder: &Reminder, now: i64) -> i64 {
        let gap_ms = i64::from(reminder.gap.max(1)) * 60_000;
        let mut next = match self.last_fired.get(&reminder.id) {
            Some(last) => last + gap_ms,
            None => now + gap_ms,
        };
        if next <= now {
            next = now + gap_ms;
        }
        let minutes = clock::minutes_of(next);
        if !clock::in_window(&reminder.from, &reminder.to, minutes)
            && let Some(start) = clock::next_window_start(next, &reminder.from)
        {
            next = start;
        }
        next
    }

    /// 按模式算规则时间，再减去提前量。
    fn compute_next(&self, reminder: &Reminder, now: i64) -> i64 {
        let rule_time = match reminder.mode {
            ReminderMode::Fixed => Self::next_fixed_at(reminder, now),
            ReminderMode::Interval => self.next_interval_at(reminder, now),
        };
        rule_time - Self::advance_lead_ms(reminder)
    }

    /// 重算全部启用的提醒，停用的从表里移除（R06-14）。
    pub fn reschedule_all(&mut self, reminders: &[Reminder], now: i64) {
        let mut next: BTreeMap<Id, i64> = BTreeMap::new();
        for reminder in reminders {
            if !reminder.enabled {
                continue;
            }
            if reminder.mode == ReminderMode::Interval
                && !self.last_fired.contains_key(&reminder.id)
            {
                self.last_fired.insert(reminder.id.clone(), now);
            }
            let value = self.compute_next(reminder, now);
            next.insert(reminder.id.clone(), value);
            self.track_gap(reminder);
        }
        self.next_fire = next;
        let enabled: HashSet<&str> = reminders
            .iter()
            .filter(|reminder| reminder.enabled)
            .map(|reminder| reminder.id.as_str())
            .collect();
        self.last_fired
            .retain(|id, _| enabled.contains(id.as_str()));
    }

    /// 记录间隔取值，供下一次识别改动。
    fn track_gap(&mut self, reminder: &Reminder) {
        if reminder.mode == ReminderMode::Interval {
            self.gap_seen.insert(reminder.id.clone(), reminder.gap);
        } else {
            self.gap_seen.remove(&reminder.id);
        }
    }

    /// 识别间隔改动并立即重排：改短立刻到期，改长从现在重算。
    ///
    /// # Returns
    /// 是否改动了下次触发时间。
    fn sync_gap_change(&mut self, reminder: &Reminder, now: i64) -> bool {
        if reminder.mode != ReminderMode::Interval {
            self.gap_seen.remove(&reminder.id);
            return false;
        }
        let previous = self.gap_seen.insert(reminder.id.clone(), reminder.gap);
        let (Some(previous), true) = (previous, self.next_fire.contains_key(&reminder.id)) else {
            return false;
        };
        if previous == reminder.gap {
            return false;
        }
        if reminder.gap < previous {
            self.next_fire.insert(reminder.id.clone(), now);
        } else {
            self.last_fired.insert(reminder.id.clone(), now);
            let value = self.compute_next(reminder, now);
            self.next_fire.insert(reminder.id.clone(), value);
        }
        true
    }

    /// 一条提醒到点时该走哪条路（R06-04、R06-05、R06-06）。
    pub fn fire_plan(reminder: &Reminder) -> FirePlan {
        if reminder.kind == ReminderKind::Popup {
            return FirePlan::Popup;
        }
        if reminder.advance > 0 {
            FirePlan::Prelock
        } else {
            FirePlan::Lock
        }
    }

    /// 到点后的重排：预提醒时刻已到，下一次从规则时间之后算，避免同一轮再次命中。
    ///
    /// 锚点必须落在规则时间之后一秒：固定提醒在整分钟内每秒都会被 tick 到，
    /// 若从「现在」重算会得到同一个时间点，同一分钟里重复触发（R06-02）。
    pub fn mark_fired(&mut self, reminder: &Reminder, now: i64) {
        let lead = Self::advance_lead_ms(reminder);
        let rule_time = now + lead;
        self.last_fired.insert(reminder.id.clone(), rule_time);
        let base = rule_time + 1000;
        let value = self.compute_next(reminder, base);
        self.next_fire.insert(reminder.id.clone(), value);
    }

    /// 稍后提醒：下次触发改成现在加分钟数（R06-13）。
    pub fn snooze(&mut self, id: &str, minutes: u32, now: i64) {
        let target = now + i64::from(minutes.max(1)) * 60_000;
        self.next_fire.insert(id.to_string(), target);
    }

    /// 取消本次锁屏后按原规则从当下重排。
    ///
    /// 与 [`Self::mark_fired`] 一样以规则时间之后一秒为锚点，避免提前量为零时
    /// 下次触发仍停在刚刚取消的那一分钟。
    pub fn cancel_lock(&mut self, reminder: &Reminder, now: i64) {
        let lead = Self::advance_lead_ms(reminder);
        let rule_time = now + lead;
        self.last_fired.insert(reminder.id.clone(), rule_time);
        let base = rule_time + 1000;
        let value = self.compute_next(reminder, base);
        self.next_fire.insert(reminder.id.clone(), value);
    }

    /// 调度主循环：逐条判定是否到点。
    ///
    /// 暂停中、锁屏进行中、整屏预览页打开时由调用方跳过本函数；`card_open` 表示
    /// 角落卡正开着，此时其它提醒等待且不改动它们的时间表（R07-08）。
    ///
    /// # Arguments
    /// - `reminders`：全部提醒（含停用的）。
    /// - `now`：当前毫秒时间戳。
    /// - `card_open`：是否已有角落卡开着。
    pub fn tick(
        &mut self,
        reminders: &[Reminder],
        now: i64,
        card_open: bool,
    ) -> Vec<SchedulerEvent> {
        let mut events = Vec::new();
        let mut changed = false;
        for reminder in reminders {
            if !reminder.enabled {
                self.next_fire.remove(&reminder.id);
                continue;
            }
            changed |= self.sync_gap_change(reminder, now);

            let next = match self.next_fire.get(&reminder.id).copied() {
                Some(value) => value,
                None => {
                    let value = self.compute_next(reminder, now);
                    self.next_fire.insert(reminder.id.clone(), value);
                    changed = true;
                    value
                }
            };
            if card_open || now < next {
                continue;
            }
            changed = true;
            if now - next > MISS_SKIP_MS {
                // 错过的这一轮不补：从规则时间之后重排，避免下次触发仍早于现在
                // 导致每秒重复记错过、甚至永远不触发。
                let rule = next + Self::advance_lead_ms(reminder);
                self.last_fired.insert(reminder.id.clone(), rule);
                // 锚点不早于现在：只用过去时刻重算会得到仍然早于现在的下次触发，
                // 于是每秒重复记错过，间隔型甚至永远补不上。
                let base = (rule + 1000).max(now);
                let value = self.compute_next(reminder, base);
                self.next_fire.insert(reminder.id.clone(), value);
                events.push(SchedulerEvent::Missed {
                    reminder_id: reminder.id.clone(),
                });
                continue;
            }
            self.mark_fired(reminder, now);
            events.push(SchedulerEvent::Fire {
                reminder_id: reminder.id.clone(),
                plan: Self::fire_plan(reminder),
            });
        }
        if changed && events.is_empty() {
            events.push(SchedulerEvent::Rescheduled);
        }
        events
    }

    /// 组装调度视图；状态文字与圆点由 `text` 模块统一生成。
    pub fn view(&self, config: &AppConfig, now: i64) -> SchedulerView {
        let in_window = Self::in_pause_window(config, now);
        let suppressed = self.window_suppressed(config);
        let status = crate::domain::text::pause_status_text(
            self.reason,
            in_window,
            suppressed,
            &config.pause_to,
        );
        SchedulerView {
            paused: self.reason.is_some(),
            pause_reason: self.reason,
            pause_status_text: status.clone(),
            menu_pause_text: status,
            next_fire_at: self.next_fire.clone(),
        }
    }
}
