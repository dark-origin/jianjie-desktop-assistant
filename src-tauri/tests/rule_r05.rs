//! 需求 05 中尚未被现有测试覆盖的模板规则：新建模板、Markdown 回写、空条目命名、
//! 子任务层级，以及空清单生成模板与全部重复时的追加计数。

use std::collections::BTreeSet;

use serde_json::json;

use jianjie_desktop_assistant_lib::app::commands::task_shared::{self, TaskItem, TemplateData};
use jianjie_desktop_assistant_lib::app::commands::tpl_cmd;

/// 用 JSON 构造一份模板列表，复用命令层的解析口径。
fn templates_of(value: serde_json::Value) -> Vec<TemplateData> {
    task_shared::parse_templates(&value).expect("模板 JSON 应能解析")
}

/// 一个含三条条目（一级、二级已完成、一级）的模板。
fn sample_template() -> TemplateData {
    templates_of(json!([{
        "id": "tp1",
        "name": "专注三件事",
        "items": [
            { "id": "a", "title": "收集素材", "level": 1, "done": false },
            { "id": "a1", "title": "写提纲", "level": 2, "done": true },
            { "id": "b", "title": "发布", "level": 1, "done": false }
        ]
    }]))
    .remove(0)
}

/// 扁平条目的标题顺序。
fn titles(items: &[TaskItem]) -> Vec<&str> {
    items.iter().map(|item| item.title.as_str()).collect()
}

/// R05-04：新建模板叫「新模板」，内含一条一级条目「第一件事」，追加在末尾。
#[test]
fn rule_r05_04_create_default_template() {
    let mut templates = templates_of(json!([{ "id": "tp1", "name": "旧模板", "items": [] }]));
    let id = tpl_cmd::op_add(&mut templates);

    assert_eq!(templates.len(), 2, "新模板追加在列表末尾");
    let made = templates.last().expect("应有新模板");
    assert_eq!(made.id, id, "返回的 id 应指向新模板");
    assert_eq!(made.name, "新模板");
    assert_eq!(made.items.len(), 1, "新模板默认只有一条条目");
    assert_eq!(made.items[0].title, "第一件事");
    assert_eq!(made.items[0].level, 1, "默认条目是一级");
    assert!(!made.items[0].done, "新条目未完成");
}

/// R05-07 / R05-08：模板的卡片与 Markdown 是同一份内容，回写后标题、层级与完成态都不丢。
#[test]
fn rule_r05_07_template_markdown_roundtrip() {
    let mut template = sample_template();
    let text = task_shared::markdown_of(&template.items);
    assert!(
        text.starts_with("- [ ] 收集素材"),
        "卡片导出为「- 」开头的任务行，实际为 {text}"
    );

    tpl_cmd::op_load_markdown(
        &mut template,
        "- 收集素材\n  - [x] 写提纲\n- 发布\n- 整理桌面\n",
    );

    assert_eq!(
        titles(&template.items),
        vec!["收集素材", "写提纲", "发布", "整理桌面"],
        "回写后多出「整理桌面」，原有条目顺序不变"
    );
    let levels: Vec<u8> = template.items.iter().map(TaskItem::depth).collect();
    assert_eq!(levels, vec![1, 2, 1, 1], "缩进两格降一级，新条目为一级");
    assert!(template.items[1].done, "「写提纲」的完成标记应保留");
    assert!(!template.items[3].done, "新条目未完成");
}

/// R05-09 / R05-11：空输入回车得到「新任务」；添加子任务比父条目降一级。
#[test]
fn rule_r05_09_empty_entry_becomes_new_task() {
    let mut template = sample_template();
    tpl_cmd::op_item_add(&mut template, "   ").unwrap();
    let added = template.items.last().expect("应新增一条条目");
    assert_eq!(added.title, "新任务", "空输入应得到默认标题");
    assert_eq!(added.level, 1, "回车添加的是一级条目");
    assert_eq!(template.items.len(), 4);

    tpl_cmd::op_item_child(&mut template, &"a".to_string()).expect("一级条目可以加子任务");
    let child = template
        .items
        .iter()
        .find(|item| item.title == "新子任务")
        .expect("应插入一条子任务");
    assert_eq!(child.level, 2, "子任务比一级父条目降一级");
}

/// R05-09 / B-01：条目最长 80 字，超出按字符截断。
#[test]
fn rule_r05_09_entry_title_capped_at_80() {
    let mut template = sample_template();
    let long = "字".repeat(81);
    tpl_cmd::op_item_add(&mut template, &long).unwrap();
    let added = template.items.last().expect("应新增一条条目");
    assert_eq!(added.title.chars().count(), 80, "第 81 个字应被丢弃");
}

/// B-04：今天没有任务时不生成空模板。
#[test]
fn rule_r05_05_capture_empty_today_returns_none() {
    let mut templates = templates_of(json!([{ "id": "tp1", "name": "旧模板", "items": [] }]));
    let before = templates.len();
    let made = tpl_cmd::op_capture(&mut templates, &[]);

    assert!(made.is_none(), "今日清单为空时应返回 None");
    assert_eq!(templates.len(), before, "模板数量不应变化");
    assert!(
        templates
            .iter()
            .all(|template| template.name != "今日清单 0 条"),
        "不应生成「今日清单 0 条」这样的空模板"
    );
}

/// B-06：勾选条目全部与今天重名时，追加只跳过、不新增。
#[test]
fn rule_r05_13_all_duplicates_are_skipped() {
    let template = sample_template();
    let mut today: Vec<TaskItem> = template
        .items
        .iter()
        .map(|item| {
            TaskItem::new(
                format!("t-{}", item.id),
                item.title.clone(),
                item.depth(),
                false,
            )
        })
        .collect();
    let before = today.len();
    let checked: BTreeSet<String> = template.items.iter().map(|item| item.id.clone()).collect();

    let (added, skipped) = tpl_cmd::append_to_today(&checked, &template, &mut today);

    assert_eq!((added, skipped), (0, 3), "三条都重名时应全部跳过");
    assert_eq!(today.len(), before, "今日清单长度不应变化");
}
