/**
 * 应用级确认框的单例状态与 Promise 接口。
 *
 * 界面在 `ConfirmDialog.vue` 里渲染原生 `<dialog id="dlg-confirm">`；
 * 业务代码只调用 `confirm()`，等用户点确认/取消后拿到布尔结果。
 */
import { reactive } from 'vue';

/** 确认框的可配置文案。 */
export interface ConfirmOptions {
  /** 标题，缺省「确认操作」。 */
  title?: string;
  /** 正文说明。 */
  body?: string;
  /** 确认按钮文字，缺省「确认」。 */
  okLabel?: string;
  /** 是否为破坏性操作，决定确认按钮用危险色。 */
  danger?: boolean;
}

/** 确认框当前展示的内容。 */
export interface ConfirmState {
  /** 是否打开。 */
  open: boolean;
  /** 标题。 */
  title: string;
  /** 正文说明。 */
  body: string;
  /** 确认按钮文字。 */
  okLabel: string;
  /** 是否为破坏性操作。 */
  danger: boolean;
}

const state = reactive<ConfirmState>({
  open: false,
  title: '确认操作',
  body: '',
  okLabel: '确认',
  danger: false,
});

/** 等待中的 Promise 决议函数；同一时间只允许一个确认框。 */
let pending: ((value: boolean) => void) | null = null;

/**
 * 打开确认框并等待用户选择。
 *
 * 若上一个确认框仍未关闭，会以 `false` 结束它，避免调用方永远悬挂。
 *
 * @param options 标题、正文、确认按钮文字与是否危险操作。
 * @returns 用户点确认时为 `true`，取消、Esc 或再次打开新确认框时为 `false`。
 */
export function confirm(options: ConfirmOptions = {}): Promise<boolean> {
  if (pending) settleConfirm(false);

  state.title = options.title ?? '确认操作';
  state.body = options.body ?? '';
  state.okLabel = options.okLabel ?? '确认';
  state.danger = options.danger ?? false;
  state.open = true;

  return new Promise<boolean>((resolve) => {
    pending = resolve;
  });
}

/**
 * 结束当前确认框。
 *
 * @param value 返回给调用方的结果；无等待中的确认框时只关闭界面。
 */
export function settleConfirm(value: boolean): void {
  const resolve = pending;
  pending = null;
  state.open = false;
  resolve?.(value);
}

/** 供组件读取状态与按钮使用。 */
export function useConfirm(): {
  /** 当前确认框状态。 */
  state: ConfirmState;
  /** 打开确认框。 */
  confirm: typeof confirm;
  /** 以指定结果结束确认框。 */
  settle: typeof settleConfirm;
} {
  return { state, confirm, settle: settleConfirm };
}
