/**
 * 原生 dialog 的「点击遮罩关闭」。
 *
 * 弹窗都用 `<dialog>.showModal()`，浏览器把 `::backdrop` 上的按下派发到 dialog
 * 元素本身。这里监听 dialog 的 pointerdown：只有按下点就是 dialog 自己
 * （`event.target === dialog`）才视为点到遮罩或边框外区域；按在内容里的任何子元素
 * （标题、输入框、按钮、滚动区）都不关闭。用 pointerdown 而不是 click，是因为
 * 拖选文本后松手也会产生 click，容易误关。
 *
 * 组件挂载后自动绑定，dialogRef 换元素或组件卸载时自动解绑。
 */
import { onBeforeUnmount, watch, type Ref } from 'vue';

/**
 * 给一个原生 dialog 装上遮罩点击关闭。
 *
 * @param dialogRef 原生 dialog 的模板引用。
 * @param onClose 判定为遮罩点击时执行，通常传 `() => emit('close')` 或组件的关闭函数。
 */
export function useBackdropClose(
  dialogRef: Ref<HTMLDialogElement | null>,
  onClose: () => void,
): void {
  /** 只处理主键按下，右键与中键不触发关闭。 */
  function onPointerDown(event: PointerEvent): void {
    if (event.button !== 0) return;
    const dialog = dialogRef.value;
    if (!dialog || event.target !== dialog) return;
    onClose();
  }

  /** 从元素上摘掉监听，元素已销毁时传 null。 */
  function detach(dialog: HTMLDialogElement | null): void {
    dialog?.removeEventListener('pointerdown', onPointerDown);
  }

  watch(
    dialogRef,
    (dialog, previous) => {
      detach(previous ?? null);
      dialog?.addEventListener('pointerdown', onPointerDown);
    },
    { flush: 'post' },
  );

  onBeforeUnmount(() => detach(dialogRef.value));
}
