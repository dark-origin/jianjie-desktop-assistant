/**
 * 配色应用：把设计稿的浅色/深色/跟随系统落到 `body[data-theme]` 与 `html.dark`。
 *
 * 原型的全部 CSS 变量都挂在 `body[data-theme]` 上，Element Plus 则认 `html.dark`，
 * 两者必须同时切换。跟随系统时监听 `prefers-color-scheme`，系统切换立即重算。
 */
import type { ThemeMode } from '../api/types';

/** 可直接接受的配色入参：模式字符串，或带配色字段的视图对象。 */
export type ThemeInput = ThemeMode | { themeMode?: ThemeMode; theme?: 'light' | 'dark' };

/** 系统深色偏好的媒体查询，浏览器环境外为 null。 */
const darkQuery = typeof window === 'undefined' ? null : window.matchMedia('(prefers-color-scheme: dark)');

/** 最近一次设置的模式，用于系统配色变化时判断是否需要重算。 */
let lastMode: ThemeMode = 'light';

/** 把解析后的浅/深色写到 DOM 上。 */
function paint(theme: 'light' | 'dark'): void {
  document.body.dataset.theme = theme;
  document.documentElement.classList.toggle('dark', theme === 'dark');
}

/** 解析入参：显式主题优先，否则按模式换算，最后回落到浅色。 */
function resolveMode(input: ThemeInput): ThemeMode {
  if (typeof input === 'string') return input;
  if (input.themeMode) return input.themeMode;
  if (input.theme) return input.theme;
  return 'light';
}

/**
 * 应用配色。
 *
 * @param view 配色模式；也可直接传设置视图或外壳视图（带 `themeMode` 或已解析的 `theme`）。
 */
export function applyTheme(view: ThemeInput): void {
  const mode = resolveMode(view);
  lastMode = mode;

  if (mode === 'system') {
    paint(darkQuery?.matches ? 'dark' : 'light');
    return;
  }
  paint(mode);
}

/** 系统配色变化时，仅在「跟随系统」模式下重新落盘。 */
function onSystemChange(): void {
  if (lastMode === 'system') paint(darkQuery?.matches ? 'dark' : 'light');
}

if (darkQuery) darkQuery.addEventListener('change', onSystemChange);

/**
 * 组合式入口，供组件按需触发配色应用。
 *
 * @returns 应用配色函数。
 */
export function useTheme(): { applyTheme: typeof applyTheme } {
  return { applyTheme };
}
