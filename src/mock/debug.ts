/**
 * Mock 调试接口。
 *
 * 只给 `tools/ui-check/` 的截图配方与界面用例使用，界面代码不得引用。每个动作要么
 * 直接改状态后重新拉视图，要么经命令通道；需要页面级表现的（角落卡、视频弹窗）由
 * 07 页面模块用 `registerDebugAction()` 注册实现，本文件不承载业务规则。
 */
import { callCommand } from '../api/commands';
import { EVENT_NAMES } from '../api/events';
import type { PopupPosition, SessionView, ToastKind } from '../api/types';
import { emit } from './emitter';
import { debugSessionView, resetNative } from './native';
import { resetModuleState } from './ops/reset';
import { resetState, state, type MockState } from './state';
import { localToastList, queueToast } from './sync';

/** 调试提示条的入参，字段沿用原型 `toast()` 的调用形状。 */
export interface DebugToastPayload {
  /** 语义色，省略为 `ok`。 */
  kind?: ToastKind;
  /** 标题。 */
  title: string;
  /** 正文，省略为空串。 */
  body?: string;
  /** 是否延长显示时间。 */
  sticky?: boolean;
  /** 操作按钮文案。 */
  action?: { label: string; act?: string } | null;
}

/** 需要页面模块注册的调试动作名。 */
export type DebugVisualAction = 'openVideoModal';

/** 调试动作实现，参数是提醒 id 或内容 id。 */
export type DebugAction = (id: string) => void;

/** 调试接口的形状，挂在 `window.__jjMock` 上。 */
export interface DebugApi {
  /** 实时的状态单例。 */
  readonly state: MockState;
  /** 恢复基准数据。 */
  seed(): void;
  /** 打开指定提醒的角落卡。 */
  showCornerCard(id: string): void;
  /** 打开指定内容的视频弹窗。 */
  openVideoModal(id: string): void;
  /** 推一条提示条。 */
  toast(payload: DebugToastPayload): void;
  /** 修改锁屏型提醒的提前秒数。 */
  setAdvance(id: string, sec: number): void;
  /** 清空今日清单。 */
  clearToday(): void;
  /** 修改弹窗落点。 */
  setPosition(pos: PopupPosition): void;
}

declare global {
  interface Window {
    /** Mock 调试接口，只在 `installMock()` 后存在。 */
    __jjMock?: DebugApi;
  }
}

/** 页面模块注册的调试动作表。 */
const actions = new Map<DebugVisualAction, DebugAction>();

/**
 * 注册一个页面级调试动作。
 *
 * @param name 动作名
 * @param action 实现：接收提醒 id 或内容 id
 * @returns 注销函数，重复调用无副作用
 */
export function registerDebugAction(name: DebugVisualAction, action: DebugAction): () => void {
  actions.set(name, action);
  return () => {
    if (actions.get(name) === action) {
      actions.delete(name);
    }
  };
}

/**
 * 取出已注册的调试动作。
 *
 * @param name 动作名
 * @returns 动作实现
 * @throws {Error} 页面模块尚未注册该动作
 */
function requireAction(name: DebugVisualAction): DebugAction {
  const action = actions.get(name);
  if (!action) {
    throw new Error(`[mock] 调试动作「${name}」尚未注册：由 07 页面模块调用 registerDebugAction() 提供`);
  }
  return action;
}

/** 命令失败对象的形状，用于区分并从视图里排除。 */
interface CommandFailure {
  ok: false;
  message: string;
}

/**
 * 判断命令返回值是否失败对象。
 *
 * @param value 命令返回值
 * @returns 是失败对象时为 `true`
 */
function isFailure(value: unknown): value is CommandFailure {
  if (typeof value !== 'object' || value === null || !('ok' in value)) {
    return false;
  }
  return value.ok === false;
}

/**
 * 重新拉取某个分组的视图并广播，调试改动后界面立即跟上。
 *
 * @param command 视图命令，如 `today.get`
 * @param eventName 对应事件名
 */
function refresh<T>(command: string, eventName: string): void {
  void callCommand<T>(command)
    .then((view) => {
      if (isFailure(view)) {
        console.warn(`[mock] 调试刷新失败：${command} → ${view.message}`);
        return;
      }
      emit(eventName, view);
    })
    .catch((error: unknown) => {
      console.warn(`[mock] 调试刷新失败：${command}`, error);
    });
}

/** 调试接口实现。 */
const api: DebugApi = {
  state,
  seed(): void {
    resetState();
    resetModuleState();
    resetNative();
  },
  showCornerCard(id: string): void {
    const reminder = state.reminders.find((item) => item.id === id);
    if (!reminder) {
      console.warn(`[mock] 找不到提醒：${id}`);
      return;
    }
    void callCommand<SessionView>('session_open_preview', {
      request: {
        kind: reminder.kind === 'popup' ? 'popup' : 'prelock',
        form: 'corner',
        reminderId: id,
      },
    }).catch((error: unknown) => {
      console.warn(`[mock] 打开角落卡失败：${id}`, error);
    });
  },
  openVideoModal(id: string): void {
    requireAction('openVideoModal')(id);
  },
  toast(payload: DebugToastPayload): void {
    queueToast({
      kind: payload.kind,
      title: payload.title,
      body: payload.body,
      sticky: payload.sticky,
      actionLabel: payload.action?.label ?? null,
      actionAct: payload.action?.act ?? null,
    });
  },
  setAdvance(id: string, sec: number): void {
    const reminder = state.reminders.find((item) => item.id === id);
    if (!reminder) {
      throw new Error(`[mock] 找不到提醒：${id}`);
    }
    reminder.advance = sec;
    refresh('reminders.get', EVENT_NAMES.reminderChanged);
  },
  clearToday(): void {
    state.today.items = [];
    refresh('today.get', EVENT_NAMES.todayChanged);
  },
  setPosition(pos: PopupPosition): void {
    state.configDraft.position = pos;
    state.configApplied.position = pos;
    refresh('settings.get', EVENT_NAMES.settingsChanged);
    refresh('shell.get', EVENT_NAMES.shellChanged);
  },
};

/** 挂载调试接口，已挂载时直接返回。 */
export function installDebug(): void {
  if (typeof window === 'undefined') {
    return;
  }
  installCompatGetters();
  window.__jjMock = api;
}

/**
 * 把旧用例读取的 `state.page`、`state.corner`、`state.player`、`state.toasts` 映射到会话。
 *
 * 会话与提示条已经搬进后端，`MockState` 上不再有这些字段；这里用取值器把它们
 * 还原成旧形状，`tools/ui-check/cases` 里既有的断言因此不必逐条改写。
 */
function installCompatGetters(): void {
  const target = state as unknown as Record<string, unknown>;
  if (Object.prototype.hasOwnProperty.call(target, 'page')) {
    return;
  }
  Object.defineProperty(target, 'page', {
    configurable: true,
    get: () => {
      const session = debugSessionView();
      const open = session.kind === 'prelock' || session.kind === 'popup';
      return {
        open,
        variant: session.kind === 'popup' ? 'popup' : 'prelock',
        card: session.card,
        video: state.videoModal,
      };
    },
  });
  Object.defineProperty(target, 'corner', {
    configurable: true,
    get: () => {
      const session = debugSessionView();
      const open = session.kind === 'prelock' || session.kind === 'popup';
      return { open, ...(session.card ?? {}) };
    },
  });
  Object.defineProperty(target, 'player', {
    configurable: true,
    get: () => {
      const session = debugSessionView();
      return session.lock
        ? { open: true, ...session.lock }
        : { open: false, preview: false };
    },
  });
  Object.defineProperty(target, 'toasts', {
    configurable: true,
    get: () => localToastList(),
  });
}

/** 撤下调试接口。 */
export function uninstallDebug(): void {
  if (typeof window === 'undefined') {
    return;
  }
  delete window.__jjMock;
}
