//! 需求 08 中尚未被现有测试覆盖的锁屏规则：休息时长随设置、预览到点结束、
//! 视频文件标记、退出全屏先退全屏、五种退出方式各自生效。

use jianjie_desktop_assistant_lib::domain::model::{
    AppConfig, ExitMethod, ExitReason, Library, LockMode, PreviewRequest, Reminder, SessionKind,
    SharedData,
};
use jianjie_desktop_assistant_lib::domain::scheduler::FirePlan;
use jianjie_desktop_assistant_lib::domain::session::{Session, SessionEffect};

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

/// 按 id 取一条提醒。
fn reminder(reminders: &[Reminder], id: &str) -> Reminder {
    reminders
        .iter()
        .find(|entry| entry.id == id)
        .unwrap_or_else(|| panic!("基准固件里缺少提醒 {id}"))
        .clone()
}

/// 打开一次正式锁屏，返回会话与副作用。
fn open_formal(config: &AppConfig, library: &Library, reminders: &[Reminder]) -> Session {
    let r1 = reminder(reminders, "r1");
    let mut session = Session::default();
    let mut last_bg = None;
    session.open_from_fire(FirePlan::Lock, &r1, config, library, &mut last_bg, NOW);
    session
}

/// R08-02：正式休息时长取设置里的休息时长并按秒换算。
#[test]
fn rule_r08_02_duration_follows_settings() {
    let (mut config, reminders, library) = seed();
    for (minutes, expected_sec) in [(45_u32, 2700_u32), (1, 60), (180, 10_800)] {
        config.duration = minutes;
        let session = open_formal(&config, &library, &reminders);
        let lock = session.view(false).lock.expect("正式锁屏应带锁屏数据");
        assert_eq!(
            lock.duration_sec, expected_sec,
            "休息 {minutes} 分钟应换算成 {expected_sec} 秒"
        );
        assert!(!lock.preview, "到点打开的是正式休息");
    }
}

/// R08-03 / B-04：预览到点即结束，视频 60 秒、背景图 45 秒。
#[test]
fn rule_r08_03_preview_tick_ends_at_duration() {
    let (config, reminders, library) = seed();
    let mut video = Session::default();
    let video_request = PreviewRequest {
        kind: SessionKind::Lock,
        form: None,
        reminder: None,
        reminder_id: Some("r1".to_string()),
        item_id: None,
    };
    video
        .open_preview(&video_request, &config, &reminders, &library, NOW)
        .expect("视频预览应能打开");
    assert_eq!(
        video
            .view(false)
            .lock
            .expect("预览应带锁屏数据")
            .duration_sec,
        60,
        "视频预览固定 60 秒"
    );
    video.tick(&config, &reminders, &library, NOW + 59_000);
    assert!(
        !video.view(false).lock.expect("预览应带锁屏数据").complete,
        "第 59 秒仍在预览"
    );
    video.tick(&config, &reminders, &library, NOW + 60_000);
    let lock = video.view(false).lock.expect("预览应带锁屏数据");
    assert!(lock.complete, "第 60 秒应进入完成层");
    assert_eq!(lock.complete_title, "预览结束");
    assert_eq!(lock.mode, LockMode::Video);

    let mut image = Session::default();
    let image_request = PreviewRequest {
        kind: SessionKind::Lock,
        form: None,
        reminder: None,
        reminder_id: None,
        item_id: Some("b1".to_string()),
    };
    image
        .open_preview(&image_request, &config, &reminders, &library, NOW)
        .expect("背景图预览应能打开");
    assert_eq!(
        image
            .view(false)
            .lock
            .expect("预览应带锁屏数据")
            .duration_sec,
        45,
        "背景图预览固定 45 秒"
    );
    image.tick(&config, &reminders, &library, NOW + 44_000);
    assert!(
        !image.view(false).lock.expect("预览应带锁屏数据").complete,
        "第 44 秒仍在预览"
    );
    image.tick(&config, &reminders, &library, NOW + 45_000);
    let lock = image.view(false).lock.expect("预览应带锁屏数据");
    assert!(lock.complete, "第 45 秒应进入完成层");
    assert_eq!(lock.duration_sec, 45, "背景图会话不会被拉成 60 秒");
}

/// R08-11：单视频进度条与全屏按钮跟着内容是否带视频文件走。
#[test]
fn rule_r08_11_video_controls_follow_content_file() {
    let (config, reminders, library) = seed();
    let formal = open_formal(&config, &library, &reminders);
    let lock = formal.view(false).lock.expect("正式锁屏应带锁屏数据");
    assert!(
        lock.video_has_file,
        "v1 带真实视频文件，应有进度条与全屏按钮"
    );
    assert_eq!(
        lock.videos.first().map(|item| item.id.as_str()),
        Some("v1"),
        "当前视频应排在候选首位"
    );

    let request = PreviewRequest {
        kind: SessionKind::Lock,
        form: None,
        reminder: None,
        reminder_id: None,
        item_id: Some("v2".to_string()),
    };
    let mut bare = Session::default();
    bare.open_preview(&request, &config, &reminders, &library, NOW)
        .expect("v2 应能试播");
    let lock = bare.view(false).lock.expect("试播应带锁屏数据");
    assert!(
        !lock.video_has_file,
        "v2 只有封面，不应出现进度条与全屏入口"
    );
    assert_eq!(lock.video_duration, 120, "v2 的固件时长是 120 秒");
}

/// R08-12 / R08-26：全屏时退出锁屏先退全屏，再关锁屏。
#[test]
fn rule_r08_12_exit_fullscreen_before_lock() {
    let (config, reminders, library) = seed();
    let mut session = open_formal(&config, &library, &reminders);

    let on = session.stage_fullscreen(true).expect("视频画面可以全屏");
    assert_eq!(on, vec![SessionEffect::PauseAll], "开全屏应暂停全部提醒");
    assert!(
        session
            .view(false)
            .lock
            .expect("锁屏应带数据")
            .stage_fullscreen,
        "全屏标记应为真"
    );

    let effects = session.lock_exit(&config, Some(ExitReason::Button));
    assert!(
        effects.contains(&SessionEffect::ResumeStage),
        "退出锁屏前应先退出全屏，实际为 {effects:?}"
    );
    assert!(
        effects.contains(&SessionEffect::CloseLock),
        "随后应关闭锁屏，实际为 {effects:?}"
    );
    assert_eq!(session.kind(), SessionKind::None, "退出后没有会话");
}

/// R08-21：五种退出方式只有对应的动作放行，预览态 Esc 一律可退。
#[test]
fn rule_r08_21_five_exit_methods() {
    let (mut config, reminders, library) = seed();
    let pairs = [
        (ExitMethod::Button, ExitReason::Button),
        (ExitMethod::Esc, ExitReason::Esc),
        (ExitMethod::Click, ExitReason::Click),
        (ExitMethod::DoubleClick, ExitReason::DoubleClick),
        (ExitMethod::Hotkey, ExitReason::Hotkey),
    ];
    for (method, matching) in pairs {
        config.exit_method = method;

        let mut session = open_formal(&config, &library, &reminders);
        let mismatch = if matching == ExitReason::Esc {
            ExitReason::Button
        } else {
            ExitReason::Esc
        };
        let rejected = session.lock_exit(&config, Some(mismatch));
        assert!(
            rejected.is_empty(),
            "退出方式 {method:?} 时 {mismatch:?} 不应退出，实际为 {rejected:?}"
        );
        assert_eq!(session.kind(), SessionKind::Lock, "被拒绝后锁屏仍在");

        let accepted = session.lock_exit(&config, Some(matching));
        assert!(
            accepted.contains(&SessionEffect::CloseLock),
            "退出方式 {method:?} 时 {matching:?} 应退出，实际为 {accepted:?}"
        );
        assert_eq!(session.kind(), SessionKind::None, "{method:?} 应关掉锁屏");
    }

    // 预览态：任何退出方式下 Esc 都能退。
    for (method, _) in pairs {
        config.exit_method = method;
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
            .expect("预览锁屏应能打开");
        let effects = session.lock_exit(&config, Some(ExitReason::Esc));
        assert!(
            effects.contains(&SessionEffect::CloseLock),
            "预览态在 {method:?} 下 Esc 都应退出，实际为 {effects:?}"
        );
    }
}
