/**
 * 把前端控制器里的种子数据导出成 Rust 测试固件。
 *
 * 产物写入 `src-tauri/tests/fixtures/seed-shared.json`，供 `src-tauri/tests/` 下的规则单测
 * 直接反序列化使用。只导出六个共享域（settings、reminders、library、templates、board、today），
 * 因为本次改造后 Rust 只负责这些共享域的存放与调度、会话规则，草稿、页签、热键录入等
 * 窗口私有状态不进 Rust，也不该进固件。
 *
 * 看板与今日任务只取 Rust 关心的字段：`board` 去掉窗口私有字段 `maxed`，`today` 只留 `items`。
 *
 * 脚本幂等：同一份种子重复执行产出的字节完全一致，不写时间戳。
 *
 * 执行：`bun tools/dump-seed.ts`
 */

import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { createSeedState } from '../src/mock/seed';

/** 固件产物相对仓库根的路径。 */
const OUTPUT_PATH = join(import.meta.dir, '..', 'src-tauri', 'tests', 'fixtures', 'seed-shared.json');

/**
 * 组装导出用的共享数据对象。
 *
 * @returns 六个共享域组成的普通对象，可直接序列化为 JSON
 */
function buildSharedData() {
  const state = createSeedState();
  return {
    configSaved: state.configSaved,
    configApplied: state.configApplied,
    remindersSaved: state.remindersSaved,
    library: state.library,
    templates: state.templates,
    board: {
      lanes: state.board.lanes,
      lines: state.board.lines,
      laneWidth: state.board.laneWidth,
    },
    today: { items: state.today.items },
  };
}

/** 写入固件文件；目录不存在时先递归创建。 */
function main(): void {
  const data = buildSharedData();
  mkdirSync(dirname(OUTPUT_PATH), { recursive: true });
  writeFileSync(OUTPUT_PATH, `${JSON.stringify(data, null, 2)}\n`, 'utf8');
  console.log(`seed shared data written to ${OUTPUT_PATH}`);
}

main();
