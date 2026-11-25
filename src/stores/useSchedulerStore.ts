/**
 * 提醒展示状态镜像：整屏提醒页（弹窗页 / 预提醒页）与角落提醒卡。
 *
 * 两处界面共用同一个展示域，因此放在一个 store 里；具体卡片内容与倒计时
 * 全部由 Mock 的提醒调度产出，本 store 不做任何推导。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { callCommand } from '../api/commands';
import { EVENT_NAMES, onEvent as subscribe, type Unsubscribe } from '../api/events';
import type { CornerCardView, PageSceneView } from '../api/types';
import { applyAlsoViews, decodeCommandResult, registerViewSink } from './viewSink';

/** `scheduler://tick` 的载荷：下次触发时间表与当前角落卡。 */
interface SchedulerTickPayload {
  /** 提醒 id → 下次触发时间戳（毫秒）。 */
  nextFireAt: Record<string, number>;
  /** 当前角落卡视图。 */
  corner: CornerCardView;
}

export const useSchedulerStore = defineStore('scheduler', () => {
  /** 整屏提醒页视图；`null` 表示尚未加载。 */
  const state = ref<PageSceneView | null>(null);

  /** 角落提醒卡视图；`null` 表示当前没有卡片。 */
  const corner = ref<CornerCardView | null>(null);

  /**
   * 整体替换整屏提醒页视图，供事件与 `also` 下发使用。
   *
   * @param view 新的整屏提醒页视图。
   */
  function setView(view: unknown): void {
    state.value = view as PageSceneView;
  }

  /**
   * 整体替换角落提醒卡视图。
   *
   * 每次换成新对象：Mock 会原地递减倒计时再广播同一份对象，直接赋值同引用
   * 触发不了 Vue 的更新。
   *
   * @param view 新的角落卡视图，`null` 表示收起。
   */
  function setCorner(view: unknown): void {
    corner.value = view ? { ...(view as CornerCardView) } : null;
  }

  registerViewSink('pages', setView);
  registerViewSink('corner', setCorner);

  /** 拉取一次提醒页视图，`also` 里的角落卡与提示条一并落到各自 store。 */
  async function load(): Promise<void> {
    const decoded = decodeCommandResult(await callCommand<unknown>('pages.get'));
    if (!decoded) return;
    applyAlsoViews(decoded.also);
    state.value = decoded.view as unknown as PageSceneView;
  }

  /**
   * 执行一个提醒页命令，并把返回视图整体替换到本 store。
   *
   * @param name 命令 id，取值见命令表 `pages` 分组。
   * @param args 命令入参。
   * @returns 命令原始返回值，调用方按命令签名收窄。
   */
  async function dispatch<T = unknown>(name: string, args?: Record<string, unknown>): Promise<T> {
    const result = await callCommand<unknown>(name, args);
    const decoded = decodeCommandResult(result);
    if (decoded) {
      applyAlsoViews(decoded.also);
      state.value = decoded.view as unknown as PageSceneView;
    }
    return result as T;
  }

  /**
   * 订阅提醒页变更与调度快照：页面走 `page://changed`，角落卡取自调度载荷。
   *
   * @returns 取消订阅函数。
   */
  async function onEvent(): Promise<Unsubscribe> {
    const offPage = await subscribe<PageSceneView>(EVENT_NAMES.pageChanged, setView);
    const offTick = await subscribe<SchedulerTickPayload>(EVENT_NAMES.schedulerTick, (payload) => {
      setCorner(payload.corner);
    });
    return () => {
      offPage();
      offTick();
    };
  }

  return { state, corner, setView, setCorner, load, dispatch, onEvent };
});
