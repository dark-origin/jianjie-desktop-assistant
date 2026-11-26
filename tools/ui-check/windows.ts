#!/usr/bin/env bun
/**
 * @file 真机窗口用例：连 WebView2 的调试端口，按地址里的 `win=` 参数找到七个窗口，
 * 在窗口里发原生命令并按窗口几何/状态断言。
 *
 * 运行前提：
 * - 另开终端设置两个环境变量后执行 `bun run tauri dev`：
 *   `WEBVIEW2_USER_DATA_FOLDER=C:/Users/n0tf0/.omp/tmp/jj-windows/uidir`
 *   `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9223`
 * - 桌面已登录，首次启动今日任务窗口应当自动出现。
 *
 * 用法：`bun tools/ui-check/windows.ts [--port 9223]`。
 */
/** 调试端口默认值。 */
const DEFAULT_PORT = 9223;

/** 一个页面目标。 */
interface Target {
  id: string;
  type: string;
  title: string;
  url: string;
  webSocketDebuggerUrl?: string;
}

/** 单条用例结果。 */
interface CaseResult {
  name: string;
  ok: boolean;
  detail: string;
}

/**
 * 从命令行读端口。
 *
 * @param argv 参数列表。
 * @returns 端口号。
 */
function readPort(argv: readonly string[]): number {
  const index = argv.indexOf('--port');
  const value = index >= 0 ? Number(argv[index + 1]) : Number.NaN;
  return Number.isInteger(value) && value > 0 ? value : DEFAULT_PORT;
}

/**
 * 列出全部页面目标。
 *
 * @param port 调试端口。
 * @returns 页面目标数组。
 * @throws 端口不可达时抛错。
 */
async function listTargets(port: number): Promise<Target[]> {
  const res = await fetch(`http://127.0.0.1:${port}/json/list`);
  if (!res.ok) throw new Error(`调试端口返回 ${res.status}`);
  const list = (await res.json()) as Target[];
  return list.filter((item) => item.type === 'page');
}

/**
 * 按窗口标识找目标。
 *
 * @param targets 页面目标。
 * @param label 窗口标识。
 * @returns 命中的目标；找不到时为 `undefined`。
 */
function targetOf(targets: readonly Target[], label: string): Target | undefined {
  return targets.find((item) => item.url.includes(`win=${label}`));
}

/**
 * 在某个页面里执行表达式并取回 JSON 结果。
 *
 * @param target 页面目标。
 * @param expression 表达式源码（同步）。
 * @returns 表达式结果。
 */
async function evaluate<T>(target: Target, expression: string): Promise<T> {
  const ws = connect(target);
  try {
    const reply = await send(ws, 'Runtime.evaluate', {
      expression,
      awaitPromise: true,
      returnByValue: true,
    });
    return reply as T;
  } finally {
    ws.close();
  }
}

/** 建立一条最小可用的 CDP 连接。 */
function connect(target: Target): WebSocket {
  const url = target.webSocketDebuggerUrl;
  if (!url) throw new Error(`目标缺少 webSocketDebuggerUrl：${target.url}`);
  return new WebSocket(url);
}

/**
 * 发一条 CDP 命令并等回应。
 *
 * @param ws 连接。
 * @param method 方法名。
 * @param params 参数。
 * @returns `result` 字段。
 */
async function send(ws: WebSocket, method: string, params: Record<string, unknown>): Promise<unknown> {
  const id = Math.floor(Math.random() * 1_000_000);
  const payload = JSON.stringify({ id, method, params });
  const done = new Promise<unknown>((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error(`${method} 超时`)), 8000);
    ws.addEventListener('message', (event) => {
      const data = JSON.parse(String(event.data)) as { id?: number; result?: { result?: { value?: unknown } }; error?: { message?: string } };
      if (data.id !== id) return;
      clearTimeout(timer);
      if (data.error) {
        reject(new Error(data.error.message ?? `${method} 失败`));
        return;
      }
      resolve(data.result?.result?.value);
    });
    ws.addEventListener('open', () => {
      ws.send(payload);
    });
  });
  return done;
}

/**
 * 在指定窗口里调一条原生命令。
 *
 * @param target 页面目标。
 * @param name 命令 id。
 * @param args 命令入参。
 * @returns 命令返回值。
 */
async function callInWindow<T>(target: Target, name: string, args: Record<string, unknown> = {}): Promise<T> {
  const script = `(async () => {
    const mod = await import('/src/api/commands.ts');
    return await mod.callCommand(${JSON.stringify(name)}, ${JSON.stringify(args)});
  })()`;
  return evaluate<T>(target, script);
}

/** 等待条件成立。 */
async function until(predicate: () => Promise<boolean>, timeoutMs = 5000): Promise<boolean> {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (await predicate()) return true;
    await Bun.sleep(120);
  }
  return false;
}

/** 取窗口状态。 */
async function stateOf(target: Target, label: string): Promise<{ visible: boolean; focused: boolean; maximized: boolean; size: [number, number]; position: [number, number] } | null> {
  return callInWindow(target, 'window_get_state', { label });
}

/**
 * 跑完全部用例，输出 PASS/FAIL。
 */
async function main(): Promise<void> {
  const port = readPort(Bun.argv.slice(2));
  const results: CaseResult[] = [];
  const record = (name: string, ok: boolean, detail: string): void => {
    results.push({ name, ok, detail });
    console.log(`${ok ? 'PASS' : 'FAIL'} ${name}  ${detail}`);
  };

  let targets: Target[];
  try {
    targets = await listTargets(port);
  } catch (err) {
    console.log(`FAIL 连接调试端口 ${port} 失败：${err instanceof Error ? err.message : String(err)}`);
    console.log('请先按 README 设置两个环境变量再执行 bun run tauri dev。');
    process.exitCode = 1;
    return;
  }

  const labels = ['today', 'settings', 'board', 'prelock', 'popup', 'lock', 'toast'];
  const missing = labels.filter((label) => !targetOf(targets, label));
  record('W01 七个窗口已建立', missing.length === 0, missing.length === 0 ? `${targets.length} 个页面目标` : `缺少 ${missing.join('、')}`);
  const today = targetOf(targets, 'today');
  if (!today) {
    process.exitCode = 1;
    return;
  }

  // W01：今日任务可见、其余隐藏
  // 先在上一次运行留下的窗口里各自关掉自己（window_close 只关调用窗口），确保可重复跑。
  for (const label of ['settings', 'board', 'lock', 'popup', 'prelock', 'toast']) {
    const target = targetOf(targets, label);
    if (!target) continue;
    if (label === 'lock') {
      await callInWindow(target, 'session_lock_exit');
    } else if (label === 'popup' || label === 'prelock') {
      await callInWindow(target, 'session_dismiss');
    } else if (label === 'toast') {
      await callInWindow(target, 'toast_fit', { width: 372, height: 1 });
    } else {
      await callInWindow(target, 'window_close');
    }
  }
  await callInWindow(today, 'window_open', { target: 'today' });
  const others = labels.filter((label) => label !== 'today');
  const hiddenOk = await until(async () => {
    for (const label of others) {
      const state = await stateOf(today, label);
      if (state?.visible) return false;
    }
    const self = await stateOf(today, 'today');
    return self?.visible === true;
  });
  let detail = '其余六个窗口均隐藏';
  if (!hiddenOk) {
    const visible: string[] = [];
    for (const label of labels) {
      const state = await stateOf(today, label);
      if (state?.visible) visible.push(label);
    }
    detail = `实际可见：${visible.join('、') || '无'}`;
  }
  record('W01 启动后只有今日任务可见', hiddenOk, detail);

  // W02：打开看板
  await callInWindow(today, 'window_open', { target: 'board' });
  const board = targetOf(await listTargets(port), 'board') ?? today;
  const boardOk = await until(async () => {
    const state = await stateOf(board, 'board');
    return state?.visible === true && state.focused === true;
  });
  record('W02 打开看板并聚焦', boardOk, boardOk ? 'board 可见且聚焦' : 'board 未显示或未聚焦');

  // W03：关闭即隐藏
  await callInWindow(board, 'window_close');
  const closedOk = await until(async () => {
    const state = await stateOf(today, 'board');
    return state?.visible === false;
  });
  record('W03 关闭后窗口仍在但隐藏', closedOk && Boolean(targetOf(await listTargets(port), 'board')), closedOk ? '窗口目标保留、可见性为假' : '隐藏失败');

  // W04：托盘菜单项
  await callInWindow(today, 'debug_tray_item', { item: 'settings' });
  const settingsOk = await until(async () => {
    const state = await stateOf(today, 'settings');
    return state?.visible === true;
  });
  record('W04 托盘菜单打开设置中心', settingsOk, settingsOk ? 'settings 可见' : 'settings 未显示');

  // W05：预提醒角落卡
  await callInWindow(today, 'session_open_preview', {
    request: { kind: 'prelock', form: 'corner', reminderId: 'r1' },
  });
  const cardState = await until(async () => {
    const state = await stateOf(today, 'prelock');
    return state?.visible === true;
  });
  const cardGeom = await stateOf(today, 'prelock');
  const cardOk = Boolean(cardState && cardGeom && cardGeom.size[0] <= 420 && cardGeom.position[0] > 900 && cardGeom.position[1] > 200);
  record('W05 预提醒卡贴在右下角', cardOk, cardGeom ? `位置 ${cardGeom.position.join(',')} 尺寸 ${cardGeom.size.join('×')}` : '取不到几何');

  // W06：现在锁屏（覆盖整块屏幕，包含系统任务栏）
  const prelock = targetOf(await listTargets(port), 'prelock') ?? today;
  await callInWindow(prelock, 'session_lock_now');
  const lockOk = await until(async () => {
    const state = await stateOf(today, 'lock');
    return state?.visible === true;
  });
  const lockGeom = await stateOf(today, 'lock');
  const lockScreen = targetOf(await listTargets(port), 'lock');
  const screenSize = lockScreen
    ? await evaluate<[number, number]>(lockScreen, 'JSON.stringify([screen.width, screen.height])').then((text) => JSON.parse(String(text)) as [number, number])
    : null;
  const coversScreen =
    lockGeom !== null &&
    screenSize !== null &&
    lockGeom.position[0] === 0 &&
    lockGeom.position[1] === 0 &&
    lockGeom.size[0] >= screenSize[0] &&
    lockGeom.size[1] >= screenSize[1];
  const prelockHidden = await stateOf(today, 'prelock');
  record(
    'W06 现在锁屏铺满整屏（含任务栏）',
    Boolean(lockOk && coversScreen && prelockHidden?.visible === false),
    lockGeom && screenSize ? `位置 ${lockGeom.position.join(',')} 尺寸 ${lockGeom.size.join('×')} / 屏幕 ${screenSize.join('×')}` : '取不到几何',
  );

  // W07：锁屏挡住热键
  const beforeTask = await stateOf(today, 'today');
  await callInWindow(today, 'debug_hotkey', { key: 'task' });
  await Bun.sleep(600);
  const afterTask = await stateOf(today, 'today');
  const blocked = beforeTask?.visible === afterTask?.visible && beforeTask?.focused === afterTask?.focused;
  record('W07 锁屏时快捷键不响应', blocked, blocked ? '今日任务可见性与聚焦未变' : '今日任务被意外唤起');

  // W08：退出锁屏
  const lockWin = targetOf(await listTargets(port), 'lock') ?? today;
  await callInWindow(lockWin, 'session_lock_exit');
  const exited = await until(async () => {
    const state = await stateOf(today, 'lock');
    return state?.visible === false;
  });
  record('W08 退出锁屏', exited, exited ? 'lock 已隐藏' : 'lock 仍可见');

  // W09：手动暂停与恢复
  await callInWindow(today, 'scheduler_pause');
  const paused = await callInWindow<{ paused: boolean; pauseStatusText: string }>(today, 'scheduler_get', {});
  const trayPaused = await callInWindow<{ dotState: string; present: boolean }>(today, 'tray_get_state', {});
  await callInWindow(today, 'scheduler_resume');
  const resumed = await callInWindow<{ paused: boolean; pauseStatusText: string }>(today, 'scheduler_get', {});
  const trayNormal = await callInWindow<{ dotState: string }>(today, 'tray_get_state', {});
  const pauseOk =
    paused?.paused === true &&
    paused.pauseStatusText === '已暂停' &&
    trayPaused?.present === true &&
    trayPaused?.dotState === 'paused' &&
    resumed?.paused === false &&
    resumed.pauseStatusText === '运行中' &&
    trayNormal?.dotState === 'normal';
  record('W09 暂停与恢复的状态文字和圆点', pauseOk, pauseOk ? '托盘图标存在，五态文字与四态圆点一致' : '状态不符');

  // W10：唤醒
  await callInWindow(today, 'window_close');
  await until(async () => (await stateOf(today, 'today'))?.visible === false);
  await callInWindow(today, 'debug_resume');
  const resumedToday = await until(async () => {
    const state = await stateOf(today, 'today');
    return state?.visible === true && state.focused === true;
  });
  record('W10 唤醒后打开今日任务', resumedToday, resumedToday ? 'today 可见且聚焦' : 'today 未打开');

  // W11：快捷键切换看板
  await callInWindow(today, 'debug_hotkey', { key: 'board' });
  const hotkeyOpen = await until(async () => (await stateOf(today, 'board'))?.visible === true);
  await callInWindow(today, 'debug_hotkey', { key: 'board' });
  const hotkeyClosed = await until(async () => (await stateOf(today, 'board'))?.visible === false);
  const hotkeyOk = hotkeyOpen && hotkeyClosed;
  record('W11 快捷键切换看板显示与隐藏', hotkeyOk, hotkeyOk ? '第一次显示，第二次隐藏' : 'board 未按切换语义响应');

  // W12：共享数据版本冲突
  const snapshot = await callInWindow<{ revision: number; data: unknown }>(today, 'data_pull');
  const stale = await callInWindow<{ ok?: boolean; code?: string; stale?: { revision: number } }>(
    today,
    'data_commit',
    { baseRevision: (snapshot?.revision ?? 0) + 99, data: snapshot?.data },
  );
  const staleOk = stale?.ok === false && stale.code === 'stale' && typeof stale.stale?.revision === 'number';
  record('W12 过期版本提交返回 stale', staleOk, staleOk ? `stale 快照版本 ${stale.stale?.revision}` : '未返回 stale');

  // W13：提示条窗口
  await callInWindow(today, 'toast_push', {
    cfg: { title: '测试提示', body: '来自真机用例' },
  });
  const toastShown = await until(async () => (await stateOf(today, 'toast'))?.visible === true);
  const toastCount = await callInWindow<{ title: string }[]>(today, 'toast_list');
  const hasTitle = Array.isArray(toastCount) && toastCount.some((item) => item.title === '测试提示');
  const toastGone = await until(async () => {
    const state = await stateOf(today, 'toast');
    const list = await callInWindow<unknown[]>(today, 'toast_list');
    return state?.visible === false && Array.isArray(list) && list.length === 0;
  }, 9000);
  const toastOk = toastShown && hasTitle && toastGone;
  record('W13 提示条窗口显示后自动收起', toastOk, toastOk ? '显示并含目标提示，队列清空后隐藏' : '提示条窗口行为不符');

  // W14：托盘「页面预览」已移除
  const sessionBefore = await callInWindow<{ kind: string }>(today, 'session_get');
  await callInWindow(today, 'debug_tray_item', { item: 'preview-lock' });
  await Bun.sleep(400);
  const sessionAfter = await callInWindow<{ kind: string }>(today, 'session_get');
  const previewGone = sessionBefore?.kind === 'none' && sessionAfter?.kind === 'none';
  record('W14 托盘页面预览已移除', previewGone, previewGone ? '旧菜单项无任何会话动作' : `会话被启动：${sessionAfter?.kind}`);

  // W15：配色跨窗口同步
  const settingsWin = targetOf(await listTargets(port), 'settings');
  const themeOk = settingsWin
    ? await (async () => {
        await callInWindow(settingsWin, 'value', { key: 'themeMode', value: 'dark' });
        await callInWindow(settingsWin, 'settings-apply');
        await Bun.sleep(600);
        const dark = await evaluate<string>(today, 'document.body.dataset.theme');
        await callInWindow(settingsWin, 'value', { key: 'themeMode', value: 'light' });
        await callInWindow(settingsWin, 'settings-apply');
        await Bun.sleep(400);
        const light = await evaluate<string>(today, 'document.body.dataset.theme');
        return dark === 'dark' && light === 'light';
      })()
    : false;
  record('W15 配色改动同步到其它窗口', themeOk, themeOk ? '今日任务窗口随设置切到深色并还原' : '今日任务窗口未跟随配色');

  // W16：锁屏视频拖动不重播
  await callInWindow(today, 'session_open_preview', { request: { kind: 'lock' } });
  const lockReady = await until(async () => {
    const list = await listTargets(port);
    return Boolean(targetOf(list, 'lock'));
  });
  const lockTarget = targetOf(await listTargets(port), 'lock');
  const seekProbe = lockReady && lockTarget
    ? await evaluate<string>(
        lockTarget,
        `(async () => {
          const s = document.querySelector('#p-seek');
          if (!s) return JSON.stringify({ err: 'no-seek' });
          s.value = '55';
          s.dispatchEvent(new Event('input', { bubbles: true }));
          await new Promise((r) => setTimeout(r, 600));
          const v = document.querySelector('#p-video');
          return JSON.stringify({
            media: Boolean(document.querySelector('#p-media')),
            time: v ? Number(v.currentTime.toFixed(2)) : -1,
            bottomBar: Boolean(document.querySelector('#p-progress')),
          });
        })()`,
      )
    : '{"err":"no-lock"}';
  const seek = JSON.parse(seekProbe) as { media?: boolean; time?: number; bottomBar?: boolean };
  const seekOk = seek.media === true && (seek.time ?? 0) > 1 && seek.bottomBar === false;
  record('W16 拖动视频进度不重播且底部进度条已移除', seekOk, seekOk ? `画面保留，播放位置 ${seek.time}s` : `异常：${seekProbe}`);
  if (lockTarget) await callInWindow(lockTarget, 'session_lock_exit');

  const passed = results.filter((item) => item.ok).length;
  console.log(`汇总：共 ${results.length} 条，PASS ${passed} 条，FAIL ${results.length - passed} 条。`);
  if (passed !== results.length) process.exitCode = 1;
}

await main();
