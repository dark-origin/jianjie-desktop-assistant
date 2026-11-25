/**
 * 浏览器助手：通过 CDP 驱动无界面 Chrome/Edge，对本地原型执行加载、执行脚本、
 * 取元素位置、悬停、截图，并在关闭时清理浏览器进程与临时用户目录。
 *
 * 只使用 Bun 内置能力和 Node 标准模块，不引入第三方依赖。
 */
import { existsSync } from 'node:fs';
import { mkdir, rm } from 'node:fs/promises';
import { dirname } from 'node:path';

/** 原型 index.html 的绝对路径（只读，绝不写入）。 */
export const PROTOTYPE =
  'C:/Users/n0tf0/AppData/Roaming/Open Design/namespaces/release-stable-win/data/projects/e72eab1d-9493-4ab6-b3f1-f4ffe2752192/index.html';

/** 原型文件的 file:// 地址。 */
export const PROTOTYPE_URL = Bun.pathToFileURL(PROTOTYPE).href;

/** 浏览器可执行文件的候选路径，按顺序取第一个存在的。 */
export const CHROME_CANDIDATES = [
  'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
  'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe',
];

/** 页面上的矩形位置，坐标单位是页面像素。 */
export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** 打开后的页面句柄。 */
export interface Page {
  /** 打开原型并等它加载完成。 */
  reload(): Promise<void>;
  /** 在页面里执行脚本并取回结果，脚本出错时抛异常。 */
  eval<T>(js: string): Promise<T>;
  /** 第一个有尺寸且祖先没有隐藏的匹配元素的位置，找不到时抛异常。 */
  rect(sel: string): Promise<Box>;
  /** 把鼠标移到元素中心，用于让悬停才出现的按钮显形。 */
  hover(sel: string): Promise<void>;
  /** 截图落盘，clip 单位是页面像素，省略表示整个视口。 */
  shot(path: string, clip?: Box): Promise<void>;
  /** 结束浏览器并删除临时用户目录。 */
  close(): Promise<void>;
}

/** 打开页面时的可选参数。 */
interface OpenPageOptions {
  width?: number;
  height?: number;
  dpr?: number;
}

/** CDP 单条请求的默认超时（毫秒）。 */
const CDP_TIMEOUT_MS = 15_000;
/** 等待 DevToolsActivePort 出现的上限（毫秒）。 */
const PORT_WAIT_MS = 10_000;
/** 等待页面完成加载的上限（毫秒）。 */
const LOAD_WAIT_MS = 20_000;
/** 等待图片和字体的上限（毫秒）。 */
const ASSET_WAIT_MS = 3_000;
/** 临时用户目录的根目录。 */
const TEMP_ROOT = 'C:/Users/n0tf0/.omp/tmp/jj-docs-cdp';

/** 浏览器进程句柄，只暴露本工具用到的最小能力。 */
interface BrowserProcess {
  readonly pid: number;
  readonly exitCode: number | null;
  readonly exited: Promise<number>;
  kill(): void;
}

interface CdpError {
  code: number;
  message: string;
  data?: string;
}

interface CdpResponse {
  id?: number;
  result?: unknown;
  error?: CdpError;
}

interface PendingCall {
  resolve: (value: unknown) => void;
  reject: (reason: Error) => void;
  timer: ReturnType<typeof setTimeout>;
}

interface EvaluateResult {
  result: { type: string; value?: unknown; unserializableValue?: string };
  exceptionDetails?: {
    text?: string;
    exception?: { description?: string; value?: string };
  };
}

interface TargetInfo {
  type?: string;
  url?: string;
  webSocketDebuggerUrl?: string;
}

/** 把未知错误转成可读文本。 */
function errorMessage(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

/** CDP 长连接：按 id 配对请求与响应，单条请求带超时，断开时让所有等待中的请求失败。 */
class CdpConnection {
  private readonly socket: WebSocket;
  private nextId = 1;
  private readonly pending = new Map<number, PendingCall>();
  private closedReason: string | null = null;

  private constructor(socket: WebSocket) {
    this.socket = socket;
    socket.addEventListener('message', (event) => this.handleMessage(event));
    socket.addEventListener('close', () => this.failAllPending('CDP 连接已关闭'));
    socket.addEventListener('error', () => this.failAllPending('CDP 连接出错'));
  }

  /** 连接指定 WebSocket 地址，等握手完成后返回连接对象。 */
  static async connect(url: string): Promise<CdpConnection> {
    const socket = new WebSocket(url);
    const connection = new CdpConnection(socket);
    const { promise, resolve, reject } = Promise.withResolvers<void>();
    const timer = setTimeout(() => {
      reject(new Error(`连接 CDP 超时（${CDP_TIMEOUT_MS} 毫秒）：${url}`));
    }, CDP_TIMEOUT_MS);
    socket.addEventListener(
      'open',
      () => {
        clearTimeout(timer);
        resolve();
      },
      { once: true },
    );
    socket.addEventListener(
      'error',
      () => {
        clearTimeout(timer);
        reject(new Error(`连接 CDP 失败：${url}`));
      },
      { once: true },
    );
    await promise;
    return connection;
  }

  /** 发一条 CDP 请求，等对应的响应，超时或出错时抛异常。 */
  send<T>(method: string, params: Record<string, unknown> = {}, timeoutMs = CDP_TIMEOUT_MS): Promise<T> {
    if (this.closedReason) return Promise.reject(new Error(this.closedReason));
    const id = this.nextId++;
    const { promise, resolve, reject } = Promise.withResolvers<T>();
    const timer = setTimeout(() => {
      this.pending.delete(id);
      reject(new Error(`CDP 调用超时（${timeoutMs} 毫秒）：${method}`));
    }, timeoutMs);
    this.pending.set(id, { resolve: resolve as (value: unknown) => void, reject, timer });
    try {
      this.socket.send(JSON.stringify({ id, method, params }));
    } catch (err) {
      clearTimeout(timer);
      this.pending.delete(id);
      reject(new Error(`发送 CDP 调用失败：${method}：${errorMessage(err)}`));
    }
    return promise;
  }

  /** 主动断开连接，并让所有等待中的请求失败。 */
  dispose(): void {
    this.failAllPending('CDP 连接已关闭');
    try {
      this.socket.close();
    } catch {
      // 连接已经断开时关闭会抛错，这里不需要再处理。
    }
  }

  private handleMessage(event: MessageEvent): void {
    if (typeof event.data !== 'string') return;
    let message: CdpResponse;
    try {
      message = JSON.parse(event.data) as CdpResponse;
    } catch {
      // 非 JSON 消息不是本工具关心的内容，直接忽略。
      return;
    }
    if (typeof message.id !== 'number') return;
    const call = this.pending.get(message.id);
    if (!call) return;
    this.pending.delete(message.id);
    clearTimeout(call.timer);
    if (message.error) {
      call.reject(new Error(`CDP 调用失败（${message.error.code}）：${message.error.message}`));
      return;
    }
    call.resolve(message.result);
  }

  private failAllPending(reason: string): void {
    if (this.closedReason) return;
    this.closedReason = reason;
    for (const call of this.pending.values()) {
      clearTimeout(call.timer);
      call.reject(new Error(reason));
    }
    this.pending.clear();
  }
}

/** 从候选路径里挑一个存在的浏览器。 */
function findBrowser(): string {
  const found = CHROME_CANDIDATES.find((candidate) => existsSync(candidate));
  if (!found) throw new Error(`找不到可用的浏览器，候选路径：${CHROME_CANDIDATES.join('、')}`);
  return found;
}

/** 创建本次运行专用的临时用户目录，避免并进用户正在使用的浏览器。 */
async function createUserDataDir(): Promise<string> {
  const random = Math.random().toString(36).slice(2, 10);
  const dir = `${TEMP_ROOT}/${process.pid}-${random}`;
  await mkdir(dir, { recursive: true });
  return dir;
}

/** 组装浏览器启动参数，路径整体作为单个参数传递，含空格的路径也不需要转义。 */
function browserArgs(browser: string, userDataDir: string): string[] {
  return [
    browser,
    '--headless=new',
    '--remote-debugging-port=0',
    `--user-data-dir=${userDataDir}`,
    '--no-first-run',
    '--no-default-browser-check',
    '--disable-extensions',
    '--autoplay-policy=no-user-gesture-required',
    '--allow-file-access-from-files',
    '--force-color-profile=srgb',
    'about:blank',
  ];
}

/** 轮询 DevToolsActivePort 拿到浏览器自己挑的调试端口。 */
async function waitForDevToolsPort(userDataDir: string, proc: BrowserProcess): Promise<number> {
  const portFile = `${userDataDir}/DevToolsActivePort`;
  const deadline = Date.now() + PORT_WAIT_MS;
  while (Date.now() < deadline) {
    if (proc.exitCode !== null) throw new Error(`浏览器启动后立即退出，退出码 ${proc.exitCode}`);
    try {
      const text = await Bun.file(portFile).text();
      const port = Number(text.split('\n')[0]?.trim());
      if (Number.isInteger(port) && port > 0) return port;
    } catch {
      // 端口文件还没生成，继续等。
    }
    await Bun.sleep(50);
  }
  throw new Error(`等待浏览器调试端口超时（${PORT_WAIT_MS} 毫秒）：${portFile}`);
}

/** 从调试端口读出页面列表，挑出 about:blank 那一页。 */
async function findPageTarget(port: number): Promise<TargetInfo> {
  const url = `http://127.0.0.1:${port}/json/list`;
  const deadline = Date.now() + 5_000;
  let lastError: unknown;
  while (Date.now() < deadline) {
    try {
      const response = await fetch(url, { signal: AbortSignal.timeout(2_000) });
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      const targets = (await response.json()) as TargetInfo[];
      const page =
        targets.find((target) => target.type === 'page' && target.url === 'about:blank') ??
        targets.find((target) => target.type === 'page');
      if (page?.webSocketDebuggerUrl) return page;
      throw new Error('页面列表里没有可连接的页面');
    } catch (err) {
      lastError = err;
      await Bun.sleep(100);
    }
  }
  throw new Error(`读取 CDP 页面列表失败（${url}）：${errorMessage(lastError)}`);
}

/** 结束浏览器进程树。 */
async function killBrowserTree(proc: BrowserProcess): Promise<void> {
  if (proc.exitCode === null && process.platform === 'win32') {
    const killer = Bun.spawn(['taskkill', '/PID', String(proc.pid), '/T', '/F'], {
      stdout: 'ignore',
      stderr: 'ignore',
    });
    await Promise.race([killer.exited, Bun.sleep(5_000)]);
  }
  try {
    proc.kill();
  } catch {
    // 进程已经退出时 kill 会抛错，这里不需要再处理。
  }
  await Promise.race([proc.exited.catch(() => 0), Bun.sleep(5_000)]);
}

/** 删除临时用户目录：失败时间隔 100 毫秒重试，最多 5 次；仍失败则带完整路径抛错。 */
async function removeDirWithRetry(dir: string): Promise<void> {
  let lastError: unknown;
  for (let attempt = 0; attempt <= 5; attempt++) {
    if (attempt > 0) await Bun.sleep(100);
    try {
      await rm(dir, { recursive: true, force: true, maxRetries: 0 });
      return;
    } catch (err) {
      lastError = err;
    }
  }
  throw new Error(`删除临时用户目录失败（${dir}）：${errorMessage(lastError)}`);
}

/** 把 CDP 的异常详情整理成一条可读的错误说明。 */
function describeException(details: EvaluateResult['exceptionDetails']): string {
  if (!details) return '未知异常';
  return details.exception?.description ?? details.exception?.value ?? details.text ?? '未知异常';
}

/** 真实页面的实现：所有操作都走同一条 CDP 连接。 */
class CdpPage implements Page {
  private readonly connection: CdpConnection;
  private readonly proc: BrowserProcess;
  private readonly userDataDir: string;
  private closed = false;

  constructor(connection: CdpConnection, proc: BrowserProcess, userDataDir: string) {
    this.connection = connection;
    this.proc = proc;
    this.userDataDir = userDataDir;
  }

  async reload(): Promise<void> {
    this.assertOpen();
    await this.connection.send('Page.navigate', { url: PROTOTYPE_URL });
    await this.waitUntilLoaded();
    await this.waitForAssets();
  }

  async eval<T>(js: string): Promise<T> {
    this.assertOpen();
    const response = await this.connection.send<EvaluateResult>('Runtime.evaluate', {
      expression: js,
      awaitPromise: true,
      returnByValue: true,
    });
    if (response.exceptionDetails) {
      throw new Error(`页面脚本执行出错：${describeException(response.exceptionDetails)}`);
    }
    return response.result.value as T;
  }

  async rect(sel: string): Promise<Box> {
    this.assertOpen();
    const script = `(() => {
      const selectors = ${JSON.stringify(sel)}.split(',').map((part) => part.trim()).filter(Boolean);
      const isVisible = (el) => {
        if (!(el instanceof Element) || el.hasAttribute('hidden')) return false;
        const rect = el.getBoundingClientRect();
        if (rect.width <= 0 || rect.height <= 0) return false;
        for (let node = el; node; node = node.parentElement) {
          if (getComputedStyle(node).display === 'none') return false;
        }
        return true;
      };
      for (const selector of selectors) {
        for (const el of document.querySelectorAll(selector)) {
          if (!isVisible(el)) continue;
          const rect = el.getBoundingClientRect();
          return {
            x: rect.x + window.scrollX,
            y: rect.y + window.scrollY,
            width: rect.width,
            height: rect.height,
          };
        }
      }
      return null;
    })()`;
    const box = await this.eval<Box | null>(script);
    if (!box) throw new Error(`找不到可见元素：${sel}`);
    return box;
  }

  async hover(sel: string): Promise<void> {
    this.assertOpen();
    const box = await this.rect(sel);
    const scroll = await this.eval<[number, number]>('[window.scrollX, window.scrollY]');
    await this.connection.send('Input.dispatchMouseEvent', {
      type: 'mouseMoved',
      x: box.x + box.width / 2 - scroll[0],
      y: box.y + box.height / 2 - scroll[1],
      button: 'none',
      buttons: 0,
    });
  }

  async shot(path: string, clip?: Box): Promise<void> {
    this.assertOpen();
    const params: Record<string, unknown> = { format: 'png' };
    if (clip) {
      params.clip = { x: clip.x, y: clip.y, width: clip.width, height: clip.height, scale: 1 };
    }
    const response = await this.connection.send<{ data: string }>('Page.captureScreenshot', params);
    await mkdir(dirname(path), { recursive: true });
    await Bun.write(path, Buffer.from(response.data, 'base64'));
  }

  async close(): Promise<void> {
    if (this.closed) return;
    this.closed = true;
    try {
      await this.connection.send('Browser.close', {}, 3_000);
    } catch {
      // 浏览器可能已经自行退出，继续强制收尾。
    }
    this.connection.dispose();
    await killBrowserTree(this.proc);
    await removeDirWithRetry(this.userDataDir);
  }

  /** 轮询三个加载条件，全部成立才算原型打开完成。 */
  private async waitUntilLoaded(): Promise<void> {
    const expected = JSON.stringify(PROTOTYPE_URL);
    const script = `(() => {
      const expected = ${expected};
      const current = location.href;
      const hrefReady = current === expected || decodeURI(current) === decodeURI(expected);
      return hrefReady && document.readyState === 'complete' && document.title.includes('简颉');
    })()`;
    const deadline = Date.now() + LOAD_WAIT_MS;
    while (Date.now() < deadline) {
      try {
        if (await this.eval<boolean>(script)) return;
      } catch {
        // 导航过程中执行上下文可能被销毁，继续等下一次。
      }
      await Bun.sleep(100);
    }
    throw new Error(`等待原型加载超时（${LOAD_WAIT_MS} 毫秒）：${PROTOTYPE_URL}`);
  }

  /** 等图片全部结束和字体就绪，最多等 3 秒。 */
  private async waitForAssets(): Promise<void> {
    const script = `(async () => {
      const pendingImages = Array.from(document.images).filter((img) => !img.complete);
      const imagesReady = pendingImages.length === 0
        ? Promise.resolve()
        : Promise.all(pendingImages.map((img) => new Promise((resolve) => {
            img.addEventListener('load', resolve, { once: true });
            img.addEventListener('error', resolve, { once: true });
          })));
      await Promise.race([
        Promise.all([document.fonts.ready, imagesReady]),
        new Promise((resolve) => setTimeout(resolve, ${ASSET_WAIT_MS})),
      ]);
      return true;
    })()`;
    await this.eval<boolean>(script);
  }

  /** 已关闭的页面不允许再操作，避免发出没有响应的 CDP 调用。 */
  private assertOpen(): void {
    if (this.closed) throw new Error('页面已关闭，不能再使用');
  }
}

/**
 * 启动无界面浏览器，打开 about:blank，并按指定视口和清晰度初始化页面。
 *
 * @param opts 视口宽度、高度和清晰度，默认 1440 × 900、清晰度 2。
 * @returns 可操作的页面句柄，用完必须调用 close()。
 */
export async function openPage(opts: OpenPageOptions = {}): Promise<Page> {
  const width = opts.width ?? 1440;
  const height = opts.height ?? 900;
  const dpr = opts.dpr ?? 2;
  const browser = findBrowser();
  const userDataDir = await createUserDataDir();
  const proc = Bun.spawn(browserArgs(browser, userDataDir), { stdout: 'ignore', stderr: 'ignore' });
  try {
    const port = await waitForDevToolsPort(userDataDir, proc);
    const target = await findPageTarget(port);
    const connection = await CdpConnection.connect(target.webSocketDebuggerUrl as string);
    try {
      await connection.send('Emulation.setDeviceMetricsOverride', {
        width,
        height,
        deviceScaleFactor: dpr,
        mobile: false,
      });
      await connection.send('Emulation.setEmulatedMedia', {
        features: [{ name: 'prefers-reduced-motion', value: 'reduce' }],
      });
    } catch (err) {
      connection.dispose();
      throw err;
    }
    return new CdpPage(connection, proc, userDataDir);
  } catch (err) {
    try {
      proc.kill();
    } catch {
      // 进程已经退出时 kill 会抛错，这里不需要再处理。
    }
    await rm(userDataDir, { recursive: true, force: true, maxRetries: 0 }).catch(() => undefined);
    throw err;
  }
}
