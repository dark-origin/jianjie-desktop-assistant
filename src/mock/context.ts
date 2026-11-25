/**
 * Mock 命令上下文。
 *
 * 处理函数拿到的一切副作用入口都在这里：状态单例、事件分发、提示条、失败、时钟与
 * 唯一 id。`handlers/index.ts` 每次调用命令时用 `createCtx()` 组装一份，处理函数
 * 不直接 import 状态与分发器。
 */
import { EVENT_NAMES } from '../api/events';
import type { ToastItem, ToastKind } from '../api/types';
import { emit } from './emitter';
import { state, type MockState } from './state';

/** 提示条配置，`ctx.toast()` 的入参形状。 */
export interface ToastConfig {
  /** 语义色，省略为 `ok`。 */
  kind?: ToastKind;
  /** 标题。 */
  title: string;
  /** 正文，省略为空串。 */
  body?: string;
  /** 是否延长显示时间。 */
  sticky?: boolean;
  /** 操作按钮文案，省略为无操作。 */
  actionLabel?: string | null;
  /** 操作按钮要执行的命令 id；省略表示按钮只关闭提示条。 */
  actionAct?: string | null;
  /** 操作命令的入参。 */
  actionArgs?: Record<string, unknown>;
}

/** 命令处理函数可用的上下文。 */
export interface Ctx {
  /** 唯一的状态实例。 */
  state: MockState;
  /** 同步分发一个事件。 */
  emit: (name: string, payload: unknown) => void;
  /** 推一条提示条到 `state.toasts` 并发 `toast://push`。 */
  toast: (cfg: ToastConfig) => void;
  /** 命令失败：抛出带原因的错误，由 `handle()` 转成 `{ ok: false, message }`。 */
  fail: (message: string) => never;
  /** 当前时刻的当日分钟数（0–1439），供时段判断使用。 */
  nowMins: () => number;
  /** 生成 `prefix` + 时间戳 36 进制 + 4 位随机串的唯一 id。 */
  id: (prefix: string) => string;
}

/**
 * 生成一个带前缀的唯一 id。
 *
 * @param prefix 语义前缀，如 `toast`
 * @returns 前缀 + 时间戳 36 进制 + 4 位随机串
 */
function nextId(prefix: string): string {
  return `${prefix}-${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
}

/**
 * 组装一次命令调用使用的上下文。
 *
 * @returns 指向状态单例的上下文对象
 */
export function createCtx(): Ctx {
  return {
    state,
    emit,
    toast(cfg: ToastConfig): void {
      const item: ToastItem = {
        id: nextId('toast'),
        kind: cfg.kind ?? 'ok',
        title: cfg.title,
        body: cfg.body ?? '',
        sticky: cfg.sticky ?? false,
        actionLabel: cfg.actionLabel ?? null,
        actionAct: cfg.actionAct ?? null,
        actionArgs: cfg.actionArgs,
      };
      state.toasts.push(item);
      emit(EVENT_NAMES.toastPush, item);
    },
    fail(message: string): never {
      throw new Error(message);
    },
    nowMins(): number {
      const now = new Date();
      return now.getHours() * 60 + now.getMinutes();
    },
    id: nextId,
  };
}
