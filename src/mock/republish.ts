/**
 * 视图重发登记表：共享数据被其它窗口改动后，本窗口要把受影响的域重新广播一次。
 *
 * 各 handler 模块在加载时登记自己的广播函数；`sync.ts` 收到 `data://changed`
 * 时按域调用，界面因此看到的是最新数据，而不是旧镜像。
 */

/** 单个域的重发函数。 */
export type Republisher = () => void;

/** 域 → 重发函数。 */
const republishers = new Map<string, Republisher>();

/**
 * 登记一个域的重发函数；重复登记时后者覆盖前者。
 *
 * @param domain 域名，与共享数据的六个键一致。
 * @param fn 重发函数，内部应重新拼视图并广播。
 */
export function registerRepublisher(domain: string, fn: Republisher): void {
  republishers.set(domain, fn);
}

/**
 * 逐个重发受影响的域。
 *
 * @param changed 发生变化的域名列表。
 */
export function republishAll(changed: readonly string[]): void {
  for (const domain of changed) {
    const fn = republishers.get(domain);
    if (!fn) {
      console.warn(`[sync] 没有登记重发函数：${domain}`);
      continue;
    }
    try {
      fn();
    } catch (error) {
      console.error(`[sync] 重发视图失败：${domain}`, error);
    }
  }
}

/**
 * 重发全部已登记的域，供首次拉取数据后使用。
 */
export function republishEverything(): void {
  republishAll([...republishers.keys()]);
}

/**
 * 已登记的域名清单，测试与调试用。
 *
 * @returns 域名数组。
 */
export function registeredDomains(): string[] {
  return [...republishers.keys()];
}
