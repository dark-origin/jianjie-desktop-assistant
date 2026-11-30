//! 共享仓库的版本与回滚行为。
//!
//! `data_commit` 在落盘失败时用 [`SharedStore::restore`] 把内存快照退回提交前，
//! 这里直接验证回滚后版本号与数据都回到提交前，保证「报错即状态未变」。

// 共享样例数据里的构造器本用例只用一部分，其余给别的测试文件用。
#[allow(dead_code)]
mod commands_support;

use commands_support as support;
use jianjie_desktop_assistant_lib::app::store::SharedStore;

#[test]
fn restore_returns_previous_snapshot_after_failed_save() {
    let mut store = SharedStore::default();
    store.init(support::shared_data());
    let before = store.snapshot();
    let previous_revision = before.revision;
    let previous_data = store.data().cloned();

    let mut next = previous_data.clone().expect("初始化后有数据");
    next.config_saved.duration = 45;
    let (snapshot, changed) = store
        .commit(previous_revision, next)
        .expect("版本一致应提交成功");
    assert_eq!(snapshot.revision, previous_revision + 1);
    assert!(changed.contains(&"settings".to_string()));

    store.restore(previous_data, previous_revision);
    let restored = store.snapshot();
    assert_eq!(
        restored.revision, previous_revision,
        "回滚要连版本号一起退回"
    );
    assert_eq!(restored.data, before.data, "回滚后共享数据与提交前一致");
    assert_eq!(
        store.data().map(|data| data.config_saved.duration),
        Some(20)
    );
}
