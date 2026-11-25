/**
 * 今日任务模板状态镜像：模板列表与当前选中的模板都读这里。
 */
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { callCommand } from '../api/commands';
import { EVENT_NAMES, onEvent as subscribe, type Unsubscribe } from '../api/events';
import type { TemplateAppendView, TemplatesView } from '../api/types';
import { applyAlsoViews, asView, decodeCommandResult, registerViewSink } from './viewSink';

export const useTemplatesStore = defineStore('templates', () => {
  /** 模板管理视图；`null` 表示尚未加载。 */
  const state = ref<TemplatesView | null>(null);
  /** 追加弹窗视图；`null` 表示弹窗未打开或模板模块还没返回数据。 */
  const appendState = ref<TemplateAppendView | null>(null);

  /**
   * 整体替换模板视图，供事件与 `also` 下发使用。
   *
   * @param view 新的模板视图。
   */
  function setView(view: unknown): void {
    state.value = view as TemplatesView;
  }

  registerViewSink('templates', setView);

  /** 拉取一次模板视图。 */
  async function load(): Promise<void> {
    const view = asView<TemplatesView>(await callCommand<unknown>('templates.get'));
    if (view) state.value = view;
  }

  /**
   * 执行一个模板命令，并把返回视图整体替换到本 store。
   *
   * @param name 命令 id，取值见命令表 `templates` 分组。
   * @param args 命令入参。
   * @returns 命令原始返回值，调用方按命令签名收窄。
   */
  async function dispatch<T = unknown>(name: string, args?: Record<string, unknown>): Promise<T> {
    const result = await callCommand<unknown>(name, args);
    const decoded = decodeCommandResult(result);
    if (decoded) {
      applyAlsoViews(decoded.also);
      state.value = decoded.view as unknown as TemplatesView;
    }
    return result as T;
  }

  /**
   * 订阅模板变更事件。
   *
   * @returns 取消订阅函数。
   */
  async function onEvent(): Promise<Unsubscribe> {
    return subscribe<TemplatesView>(EVENT_NAMES.templatesChanged, setView);
  }

  /**
   * 把追加相关命令的返回值写入 `appendState`。
   *
   * 追加命令返回的是弹窗视图而不是模板列表，因此不能走 `dispatch`（那会把
   * 弹窗视图当成模板视图覆盖掉）。
   *
   * @param result 命令原始返回值。
   * @returns 返回值可展示时为 `true`；失败对象时为 `false`。
   */
  function applyAppendResult(result: unknown): boolean {
    const view = asView<TemplateAppendView>(result);
    if (!view) return false;
    appendState.value = view;
    return true;
  }

  /**
   * 执行一条追加命令并刷新弹窗视图。
   *
   * @param name 追加相关命令 id。
   * @param args 命令入参。
   * @returns 是否得到可展示的视图。
   */
  async function runAppend(name: string, args?: Record<string, unknown>): Promise<boolean> {
    return applyAppendResult(await callCommand<unknown>(name, args));
  }

  /**
   * 打开追加弹窗：先刷新模板列表，再取一份追加视图。
   *
   * @returns 无。
   */
  async function openAppend(): Promise<void> {
    appendState.value = null;
    await load();
    await runAppend('tpl-append-open');
  }

  /**
   * 在追加弹窗里切换来源模板。
   *
   * @param id 模板 id。
   */
  async function selectAppend(id: string): Promise<void> {
    await runAppend('tpl-append-tpl', { id });
  }

  /**
   * 勾选或取消一条模板条目；今日已有的条目由 Mock 忽略。
   *
   * @param itemId 条目 id。
   */
  async function appendToggle(itemId: string): Promise<void> {
    await runAppend('tpl-append-toggle', { id: itemId });
  }

  /** 全选今日还没有的条目。 */
  async function appendAll(): Promise<void> {
    await runAppend('tpl-append-all');
  }

  /** 全不选。 */
  async function appendNone(): Promise<void> {
    await runAppend('tpl-append-none');
  }

  /**
   * 执行追加。
   *
   * @returns 追加成功（弹窗可以关闭）时为 `true`。
   */
  async function appendApply(): Promise<boolean> {
    return runAppend('tpl-append-ok');
  }

  /** 关闭追加弹窗并清空弹窗视图。 */
  function closeAppend(): void {
    appendState.value = null;
  }

  return {
    state,
    appendState,
    setView,
    load,
    dispatch,
    onEvent,
    openAppend,
    selectAppend,
    appendToggle,
    appendAll,
    appendNone,
    appendApply,
    closeAppend,
  };
});
