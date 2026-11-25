/**
 * Mock 全局状态单例。
 *
 * 全部 handler、调度与调试接口共用同一个可变对象；`resetState()` 只把字段整体换回
 * 基准数据，不更换对象引用，持有 `state` 的调用方因此不需要重新取引用。
 */
import { createSeedState, type MockState } from './seed';

/** 可写状态类型，定义在 `seed.ts`，与 `createSeedState()` 的出参完全一致。 */
export type { MockState } from './seed';

/** 全部可变状态的唯一实例，启动时装入基准数据。 */
export const state: MockState = createSeedState();

/**
 * 把状态恢复成基准数据。
 *
 * 用新对象整体覆盖同名字段（`Object.assign`），保留 `state` 自身的引用；
 * 基准数据每次都是全新副本，不存在与旧状态共享数组的情况。
 */
export function resetState(): void {
  Object.assign(state, createSeedState());
}
