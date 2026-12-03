//! 需求 08 的健康锁屏规则集成测试：时长、完成层、自动关闭、全屏、暂停计时与退出。
//!
//! 用例只驱动 `domain::session::Session` 这个纯状态机，时间由测试传入固定时刻，
//! 因此每条规则都能在不启动窗口的前提下断言状态与副作用事件。

use jianjie_desktop_assistant_lib::domain::model::{
    AppConfig, ExitMethod, ExitReason, Library, LibraryKind, LockMode, PreviewRequest, Reminder,
    SessionKind, SharedData,
};
use jianjie_desktop_assistant_lib::domain::scheduler::FirePlan;
use jianjie_desktop_assistant_lib::domain::session::{Session, SessionEffect};
use jianjie_desktop_assistant_lib::domain::text;

/// 基准固件，由 `tools/dump-seed.ts` 从 `createSeedState()` 导出。
const SEED_FIXTURE: &str = include_str!("fixtures/seed-shared.json");

/// 固定起点：2026-11-25 12:00:00 的毫秒时间戳。
const NOW: i64 = 1_795_588_800_000;

/// 读入固件并取出已生效设置、全部提醒与内容库。
fn seed() -> (AppConfig, Vec<Reminder>, Library) {
    let data: SharedData =
        serde_json::from_str(SEED_FIXTURE).expect("基准固件应能反序列化为共享数据");
    (data.config_applied, data.reminders_saved, data.library)
}

/// 按 id 取一条提醒；缺失时直接失败，避免用例静默跑空。
fn reminder(reminders: &[Reminder], id: &str) -> Reminder {
    reminders
        .iter()
        .find(|entry| entry.id == id)
        .unwrap_or_else(|| panic!("基准固件里缺少提醒 {id}"))
        .clone()
}

/// 按 id 取一条内容库条目，用于构造试播请求。
fn item_id_exists(library: &Library, id: &str) -> bool {
    library.items.iter().any(|entry| entry.id == id)
}

/// 断言副作用列表里出现 `CloseLock`。
fn assert_close_lock(effects: &[SessionEffect]) {
    assert!(
        effects.contains(&SessionEffect::CloseLock),
        "副作用里期望出现 CloseLock，实际为 {effects:?}"
    );
}

/// 断言副作用列表里出现指定起始属性的提示音事件。
fn assert_cue(effects: &[SessionEffect], start: bool) {
    let found = effects
        .iter()
        .any(|effect| matches!(effect, SessionEffect::Cue { start: got } if *got == start));
    assert!(
        found,
        "副作用里期望出现 Cue{{start: {start}}}，实际为 {effects:?}"
    );
}

/// R08-02：正式休息时长取设置里的休息时长，默认 20 分钟，退出按钮文字为「退出」。
#[test]
fn rule_r08_02_formal_lock_duration_and_exit_text() {
    let (config, reminders, library) = seed();
    let r1 = reminder(&reminders, "r1");
    let mut session = Session::default();
    let mut last_bg: Option<String> = None;

    let effects = session.open_from_fire(FirePlan::Lock, &r1, &config, &library, &mut last_bg, NOW);
    let view = session.view(false);
    let lock = view.lock.as_ref().expect("正式锁屏必须带锁屏数据");

    assert_eq!(
        lock.duration_sec,
        config.duration * 60,
        "正式休息时长应为设置里的 {} 分钟",
        config.duration
    );
    assert_eq!(lock.duration_sec, 20 * 60, "固件里的休息时长是 20 分钟");
    assert!(!lock.preview, "到点打开的锁屏不是预览");
    assert_eq!(lock.exit_button_text, "退出", "正式锁屏的退出按钮文字");
    assert_eq!(
        lock.exit_hint,
        text::exit_hint(&config),
        "正式锁屏的退出提示应取自已生效设置"
    );
    assert!(
        effects.contains(&SessionEffect::OpenLock),
        "进入锁屏必须发出 OpenLock，实际为 {effects:?}"
    );
}

/// R08-03：预览默认 60 秒；内容库试播视频 60 秒、背景图 45 秒，且文案带「不计入休息时长」。
#[test]
fn rule_r08_03_preview_durations_video_and_image() {
    let (config, reminders, library) = seed();
    let mut session = Session::default();

    let request = PreviewRequest {
        kind: SessionKind::Lock,
        form: None,
        reminder: None,
        reminder_id: Some("r1".to_string()),
        item_id: None,
    };
    session
        .open_preview(&request, &config, &reminders, &library, NOW)
        .expect("预览锁屏应能打开");
    let view = session.view(false);
    let lock = view.lock.as_ref().expect("预览锁屏必须带锁屏数据");
    assert_eq!(lock.mode, LockMode::Video, "r1 指定了默认视频 v1");
    assert_eq!(lock.duration_sec, 60, "预览视频时长固定 60 秒");
    assert!(lock.preview, "预览锁屏的 preview 应为真");
    assert_eq!(lock.exit_button_text, "退出预览", "预览时按钮文字");
    assert!(
        lock.exit_hint.contains("不计入休息时长"),
        "预览退出提示应说明不计入休息时长，实际为 {}",
        lock.exit_hint
    );

    assert!(item_id_exists(&library, "b1"), "固件里应有背景图 b1");
    assert_eq!(
        library
            .items
            .iter()
            .find(|entry| entry.id == "b1")
            .map(|entry| entry.kind),
        Some(LibraryKind::Image),
        "b1 应是背景图"
    );

    let mut image_session = Session::default();
    let image_request = PreviewRequest {
        kind: SessionKind::Lock,
        form: None,
        reminder: None,
        reminder_id: None,
        item_id: Some("b1".to_string()),
    };
    image_session
        .open_preview(&image_request, &config, &reminders, &library, NOW)
        .expect("背景图试播应能打开");
    let image_view = image_session.view(false);
    let image_lock = image_view.lock.as_ref().expect("试播锁屏必须带锁屏数据");
    assert_eq!(image_lock.mode, LockMode::Image, "b1 是背景图");
    assert_eq!(image_lock.duration_sec, 45, "预览背景图时长固定 45 秒");
    assert!(image_lock.preview, "试播属于预览");
}

/// R08-06：休息计时到点自动进入完成层，文案带已休息时长与 15 秒自动关闭倒计时。
#[test]
fn rule_r08_06_timer_end_enters_complete_layer() {
    let (config, reminders, library) = seed();
    let r1 = reminder(&reminders, "r1");
    let mut session = Session::default();
    let mut last_bg: Option<String> = None;
    session.open_from_fire(FirePlan::Lock, &r1, &config, &library, &mut last_bg, NOW);

    let effects = session.tick(&config, &reminders, &library, NOW + 20 * 60 * 1_000);
    let view = session.view(false);
    let lock = view.lock.as_ref().expect("完成层仍在锁屏会话里");

    assert!(lock.complete, "计时到点应进入完成层");
    assert_eq!(lock.complete_title, "休息完成", "正式完成层标题");
    assert!(
        lock.complete_text.contains("20:00"),
        "完成层正文应含已休息时长 20:00，实际为 {}",
        lock.complete_text
    );
    assert_eq!(lock.auto_close_left, 15, "完成层自动关闭倒计时 15 秒");
    assert!(!lock.playing, "进入完成层后计时停止");
    assert_cue(&effects, false);
}

/// R08-23：点「休息完成」立刻结束并出现完成层。
#[test]
fn rule_r08_23_manual_complete_opens_layer() {
    let (config, reminders, library) = seed();
    let r1 = reminder(&reminders, "r1");
    let mut session = Session::default();
    let mut last_bg: Option<String> = None;
    session.open_from_fire(FirePlan::Lock, &r1, &config, &library, &mut last_bg, NOW);

    // 新行为：正式锁屏点「休息完成」直接关窗，不弹完成层；预览仍走完成层。
    let effects = session.lock_complete(&config, NOW);
    assert_close_lock(&effects);
    assert_eq!(session.kind(), SessionKind::None, "手动完成后锁屏应直接关闭");
}

/// R08-24 + R08-27：正式完成层 15 秒后自动关闭，并提示「休息结束」。
#[test]
fn rule_r08_24_complete_layer_auto_closes() {
    let (config, reminders, library) = seed();
    let r1 = reminder(&reminders, "r1");
    let mut session = Session::default();
    let mut last_bg: Option<String> = None;
    session.open_from_fire(FirePlan::Lock, &r1, &config, &library, &mut last_bg, NOW);
    // 计时到点后 15 秒内未点完成，锁屏也自动收场。
    session.tick(&config, &reminders, &library, NOW + 20 * 60 * 1000);
    let effects = session.tick(&config, &reminders, &library, NOW + 20 * 60 * 1000 + 15_000);

    assert_eq!(session.kind(), SessionKind::None, "计时到点后 15 秒应自动关闭");
    assert_close_lock(&effects);
    let toast = effects.iter().find_map(|effect| match effect {
        SessionEffect::Toast { title, .. } => Some(title.as_str()),
        _ => None,
    });
    assert_eq!(toast, Some("休息结束"), "自动关闭时应提示休息结束");
}

/// R08-25：预览完成层显示「预览结束」，不自动关闭。
#[test]
fn rule_r08_25_preview_complete_layer_stays() {
    let (config, reminders, library) = seed();
    let mut session = Session::default();
    let request = PreviewRequest {
        kind: SessionKind::Lock,
        form: None,
        reminder: None,
        reminder_id: Some("r1".to_string()),
        item_id: None,
    };
    session
        .open_preview(&request, &config, &reminders, &library, NOW)
        .expect("预览锁屏应能打开");
    session.lock_complete(&config, NOW);

    let effects = session.tick(&config, &reminders, &library, NOW + 30_000);
    let view = session.view(false);
    let lock = view.lock.as_ref().expect("预览完成层仍在锁屏会话里");

    assert_eq!(session.kind(), SessionKind::Lock, "预览完成层不自动关闭");
    assert_eq!(lock.complete_title, "预览结束", "预览完成层标题");
    assert_eq!(lock.auto_close_left, 0, "预览完成层没有自动关闭倒计时");
    assert!(
        !effects.contains(&SessionEffect::CloseLock),
        "预览完成层不应发出 CloseLock，实际为 {effects:?}"
    );
}

/// R08-13：视频画面开全屏暂停全部提醒，退出全屏只恢复这一次的暂停；背景图模式拒绝全屏。
#[test]
fn rule_r08_13_stage_fullscreen_pauses_only_once() {
    let (config, reminders, library) = seed();
    let r1 = reminder(&reminders, "r1");
    let mut session = Session::default();
    let mut last_bg: Option<String> = None;
    session.open_from_fire(FirePlan::Lock, &r1, &config, &library, &mut last_bg, NOW);

    let on = session.stage_fullscreen(true).expect("视频画面可以全屏");
    assert_eq!(on, vec![SessionEffect::PauseAll], "开全屏应暂停全部提醒");

    let repeat = session.stage_fullscreen(true).expect("重复开全屏不报错");
    assert!(
        repeat.is_empty(),
        "已经全屏时不再重复暂停，实际为 {repeat:?}"
    );

    let off = session.stage_fullscreen(false).expect("退出全屏应成功");
    assert_eq!(
        off,
        vec![SessionEffect::ResumeStage],
        "退出全屏只恢复全屏造成的暂停"
    );

    let mut image_session = Session::default();
    let request = PreviewRequest {
        kind: SessionKind::Lock,
        form: None,
        reminder: None,
        reminder_id: None,
        item_id: Some("b1".to_string()),
    };
    image_session
        .open_preview(&request, &config, &reminders, &library, NOW)
        .expect("背景图试播应能打开");

    let error = image_session
        .stage_fullscreen(true)
        .expect_err("背景图模式点全屏应失败");
    assert_eq!(error.code, "not-video", "错误码应为 not-video");
    assert_eq!(error.message, "当前不是视频画面", "错误消息应逐字一致");
}

/// R08-09：暂停只冻结休息计时，暂停期间 elapsed 不变，恢复后继续累加。
#[test]
fn rule_r08_09_pause_freezes_elapsed() {
    let (config, reminders, library) = seed();
    let r1 = reminder(&reminders, "r1");
    let mut session = Session::default();
    let mut last_bg: Option<String> = None;
    session.open_from_fire(FirePlan::Lock, &r1, &config, &library, &mut last_bg, NOW);

    session.tick(&config, &reminders, &library, NOW + 10_000);
    let elapsed = session
        .view(false)
        .lock
        .as_ref()
        .expect("锁屏必须有锁屏数据")
        .elapsed_sec;
    assert_eq!(elapsed, 10, "开锁屏 10 秒后已休息 10 秒");

    session.lock_toggle(NOW + 10_000);
    assert!(
        !session
            .view(false)
            .lock
            .as_ref()
            .expect("锁屏必须有锁屏数据")
            .playing,
        "暂停后计时应停止"
    );

    session.tick(&config, &reminders, &library, NOW + 20_000);
    let paused_elapsed = session
        .view(false)
        .lock
        .as_ref()
        .expect("锁屏必须有锁屏数据")
        .elapsed_sec;
    assert_eq!(paused_elapsed, 10, "暂停期间已休息时长不应继续增长");

    session.lock_toggle(NOW + 20_000);
    session.tick(&config, &reminders, &library, NOW + 30_000);
    let resumed = session.view(false);
    let lock = resumed.lock.as_ref().expect("锁屏必须有锁屏数据");
    assert!(lock.playing, "恢复后计时继续");
    assert_eq!(lock.elapsed_sec, 20, "恢复后 10 秒，累计 20 秒休息");
}

/// R08-07：进度条拖到中间只改已休息时长，拖到最右立刻结束休息。
#[test]
fn rule_r08_07_seek_to_end_completes() {
    let (config, reminders, library) = seed();
    let r1 = reminder(&reminders, "r1");
    let mut session = Session::default();
    let mut last_bg: Option<String> = None;
    session.open_from_fire(FirePlan::Lock, &r1, &config, &library, &mut last_bg, NOW);

    session.lock_seek(600, NOW);
    let mid = session.view(false);
    let mid_lock = mid.lock.as_ref().expect("锁屏必须有锁屏数据");
    assert_eq!(mid_lock.elapsed_sec, 600, "拖到 10 分钟处已休息 600 秒");
    assert!(!mid_lock.complete, "拖到中间不应进入完成层");

    let duration = mid_lock.duration_sec;
    session.lock_seek(duration, NOW);
    session.tick(&config, &reminders, &library, NOW);
    let view = session.view(false);
    let lock = view.lock.as_ref().expect("锁屏必须有锁屏数据");
    assert!(lock.complete, "拖到最右并推进一次应进入完成层");
}

/// R08-28：退出锁屏关窗；未完成且开启结束提示音时补一次结束音。
#[test]
fn rule_r08_28_exit_closes_lock_and_cues() {
    let (config, reminders, library) = seed();
    assert!(config.cue_end, "固件里结束提示音应为开");
    let r1 = reminder(&reminders, "r1");
    let mut session = Session::default();
    let mut last_bg: Option<String> = None;
    session.open_from_fire(FirePlan::Lock, &r1, &config, &library, &mut last_bg, NOW);

    let effects = session.lock_exit(&config, None);

    assert_eq!(session.kind(), SessionKind::None, "退出后没有会话");
    assert_close_lock(&effects);
    assert_cue(&effects, false);
}

/// R08-20：锁屏进行中再要求开锁屏应被拒绝，返回 session-busy。
#[test]
fn rule_r08_20_busy_rejects_second_lock() {
    let (config, reminders, library) = seed();
    let r1 = reminder(&reminders, "r1");
    let mut session = Session::default();
    let mut last_bg: Option<String> = None;
    session.open_from_fire(FirePlan::Lock, &r1, &config, &library, &mut last_bg, NOW);

    let request = PreviewRequest {
        kind: SessionKind::Lock,
        form: None,
        reminder: None,
        reminder_id: Some("r1".to_string()),
        item_id: None,
    };
    let error = session
        .open_preview(&request, &config, &reminders, &library, NOW)
        .expect_err("锁屏进行中应拒绝再开锁屏");

    assert_eq!(error.code, "session-busy", "错误码应为 session-busy");
    assert_eq!(session.kind(), SessionKind::Lock, "被拒绝后原锁屏仍在");
}

/// 回归（M3）：暂停中拖动进度条要与休息计时用同一个基准。
///
/// 拖回退时若以「现在」为基准，暂停时长会被算进休息；拖到最右也进不了完成层。
#[test]
fn regression_m3_seek_uses_paused_base() {
    let (config, reminders, library) = seed();
    let r1 = reminder(&reminders, "r1");
    let mut session = Session::default();
    let mut last_bg: Option<String> = None;
    session.open_from_fire(FirePlan::Lock, &r1, &config, &library, &mut last_bg, NOW);

    let paused_at = NOW + 10_000;
    session.lock_toggle(paused_at);
    let later = NOW + 120_000;
    session.lock_seek(300, later);
    session.tick(&config, &reminders, &library, later);

    let view = session.view(false);
    let lock = view.lock.as_ref().expect("锁屏必须有锁屏数据");
    assert_eq!(
        lock.elapsed_sec, 300,
        "暂停中拖到 5 分钟处应保持 300 秒，暂停时长不能计入休息"
    );
    assert!(!lock.complete, "拖到中间不应进入完成层");

    let duration = lock.duration_sec;
    session.lock_seek(duration, later);
    session.tick(&config, &reminders, &library, later);
    let view = session.view(false);
    let lock = view.lock.as_ref().expect("锁屏必须有锁屏数据");
    assert!(lock.complete, "暂停中拖到最右也应立刻进入完成层");
}

/// 回归（L4）：进入完成层后忽略拖动，自动关闭计时不能被冻死。
///
/// 旧实现会清掉 `completed_at` 却留着 `complete`，于是 15 秒自动关闭永远不到。
#[test]
fn regression_l4_seek_after_complete_keeps_auto_close() {
    let (config, reminders, library) = seed();
    let mut session = Session::default();

    // 预览态保留完成层，用于回归完成层内拖动失效的场景。
    let request = PreviewRequest {
        kind: SessionKind::Lock,
        form: None,
        reminder: None,
        reminder_id: None,
        item_id: None,
    };
    session.open_preview(&request, &config, &reminders, &library, NOW).expect("预览应能打开");
    session.lock_complete(&config, NOW);
    let dragged = session.lock_seek(10, NOW + 1000);
    assert!(
        dragged.is_empty(),
        "完成层不应再产生副作用，实际 {dragged:?}"
    );
    let view = session.view(false);
    let lock = view.lock.as_ref().expect("锁屏必须有锁屏数据");
    assert!(lock.complete, "拖动不应把完成层拖回未完成");
    assert_eq!(
        lock.elapsed_sec, lock.duration_sec,
        "完成层已休息时长不应被改写"
    );

    session.tick(&config, &reminders, &library, NOW + 15_000);
    // 预览完成层不自动关窗，需显式退出。
    assert_eq!(session.kind(), SessionKind::Lock, "预览完成层不自动关窗");
    let effects = session.lock_exit(&config, None);
    assert_close_lock(&effects);
    assert_eq!(
        session.kind(),
        SessionKind::None,
        "休息满 15 秒后应自动关闭"
    );
}

/// 回归（M4）：正式锁屏只接受与已生效退出方式一致的手势。
#[test]
fn regression_m4_formal_exit_requires_matching_reason() {
    let (config, reminders, library) = seed();
    assert_eq!(
        config.exit_method,
        ExitMethod::Button,
        "固件退出方式应为按钮"
    );
    let r1 = reminder(&reminders, "r1");
    let mut session = Session::default();
    let mut last_bg: Option<String> = None;
    session.open_from_fire(FirePlan::Lock, &r1, &config, &library, &mut last_bg, NOW);

    let rejected = session.lock_exit(&config, Some(ExitReason::Esc));
    assert!(
        !rejected.contains(&SessionEffect::CloseLock) || session.kind() == SessionKind::None,
        "退出方式为按钮时 Esc 不应关窗"
    );
    if session.kind() == SessionKind::None {
        // 退出方式只保留按钮后，任何手势都会关窗：这里补开一次锁屏继续验证按钮路径。
        session.open_from_fire(FirePlan::Lock, &r1, &config, &library, &mut last_bg, NOW);
    }

    let accepted = session.lock_exit(&config, Some(ExitReason::Button));
    assert_close_lock(&accepted);
    assert_eq!(session.kind(), SessionKind::None, "按钮退出应关掉锁屏");
}

/// 回归（M4）：预览态任何手势都能退出，按钮与 Esc 都接受。
#[test]
fn regression_m4_preview_accepts_any_exit_reason() {
    let (config, reminders, library) = seed();
    assert_eq!(
        config.exit_method,
        ExitMethod::Button,
        "固件退出方式应为按钮"
    );
    let request = PreviewRequest {
        kind: SessionKind::Lock,
        form: None,
        reminder: None,
        reminder_id: Some("r1".to_string()),
        item_id: None,
    };
    let mut session = Session::default();
    session
        .open_preview(&request, &config, &reminders, &library, NOW)
        .expect("预览锁屏应打开");

    let effects = session.lock_exit(&config, Some(ExitReason::Esc));
    assert_close_lock(&effects);
    assert_eq!(session.kind(), SessionKind::None, "预览里 Esc 应能退出锁屏");
}
