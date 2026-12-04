/**
 * 视图接收器登记表：让命令返回值里的 `also` 附带视图落到对应 store。
 *
 * 每个 store 在创建时登记自己的 `setView`；某命令除了返回本模块视图，
 * 还可以用 `also: { today: TodayView }` 的形式携带其他模块的最新视图，
 * 由发起命令的 store 调 {@link applyAlsoViews} 统一下发，避免 store 之间
 * 互相 import 造成循环依赖。
 */

/** 单个分组的视图接收函数：把该分组的视图整体写入对应 store。 */
type ViewSink = (view: unknown) => void;

/** 分组名 → 接收函数。分组名与命令表的分组、`also` 的键一致。 */
const sinks = new Map<string, ViewSink>();

/**
 * 登记一个分组的视图接收函数；同名重复登记时后者覆盖前者。
 *
 * @param group 命令分组名，例如 `today`。
 * @param sink 接收函数，参数为该分组的完整视图对象。
 */
export function registerViewSink(group: string, sink: ViewSink): void {
  sinks.set(group, sink);
}

/**
 * 把命令返回的 `also` 逐个分发给已登记的 store。
 *
 * 未登记的分组直接跳过；`also` 不是对象时不做任何事。
 *
 * @param also 命令返回值里的附带视图集合，键为命令分组名。
 */
export function applyAlsoViews(also: unknown): void {
  if (also === null || typeof also !== 'object') return;
  for (const [group, view] of Object.entries(also as Record<string, unknown>)) {
    sinks.get(group)?.(view);
  }
}

/** 命令返回值的解码结果：模块视图本体与附带视图分开。 */
export interface CommandView {
  /** 模块视图本体，不含 `also` 与失败字段。 */
  view: Record<string, unknown>;
  /** 附带下发的其它模块视图集合。 */
  also: unknown;
}

/**
 * 解析命令返回值：失败对象与非对象返回一律视为「没有视图」，调用方保留原状态。
 *
 * @param result 命令的原始返回值。
 * @returns 视图本体与 `also`；不是可展示的视图时返回 `null`。
 */
export function decodeCommandResult(result: unknown): CommandView | null {
  if (result === null || typeof result !== 'object') return null;
  const record = result as Record<string, unknown>;
  if (record.ok === false) return null;
  const { also, ...view } = record;
  return { view, also };
}

/**
 * 把命令返回值收窄成模块视图；失败对象与非对象返回得到 `null`。
 *
 * 供 `load()` 使用：拉取失败时保留原状态（首次加载即保持 `null` 空态）。
 *
 * @param result 命令的原始返回值。
 * @returns 模块视图，或 `null`。
 */
export function asView<T>(result: unknown): T | null {
  const decoded = decodeCommandResult(result);
  return decoded ? (decoded.view as unknown as T) : null;
}
