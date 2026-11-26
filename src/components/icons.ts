/**
 * 内置图标路径表。
 *
 * 键名与 `IconName` 一一对应，值为 `<path>` 等 SVG 子元素的原始字符串，
 * 由 `AppIcon.vue` 用 v-html 渲染进 24×24 视框。路径数据照搬交互原型，
 * 改动会直接影响截图回归，非视觉调整不要修改。
 */
import type { IconName } from '../api/types';

/** 图标名到 SVG 内部标记的映射，缺失的键由类型检查拦截。 */
export const ICONS: Record<IconName, string> = {
  plus: '<path d="M12 5v14M5 12h14"/>',
  close: '<path d="M6 6l12 12M18 6L6 18"/>',
  check: '<path d="M4 12.5l5 5L20 6.5"/>',
  clock: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>',
  edit: '<path d="M4 20h4L20 8l-4-4L4 16z"/>',
  chevron: '<path d="M9 6l6 6-6 6"/>',
  down: '<path d="M6 9l6 6 6-6"/>',
  grip:
    '<circle cx="9" cy="7" r="1.3"/><circle cx="15" cy="7" r="1.3"/>' +
    '<circle cx="9" cy="12" r="1.3"/><circle cx="15" cy="12" r="1.3"/>' +
    '<circle cx="9" cy="17" r="1.3"/><circle cx="15" cy="17" r="1.3"/>',
  play: '<path d="M8 5l11 7-11 7z"/>',
  pause: '<path d="M9 5v14M15 5v14"/>',
  code: '<path d="M9 6l-5 6 5 6M15 6l5 6-5 6"/>',
  columns:
    '<rect x="3.5" y="4" width="7" height="16" rx="1.4"/>' +
    '<rect x="13.5" y="4" width="7" height="11" rx="1.4"/>',
  sliders:
    '<path d="M4 7h8M16 7h4M4 12h3M11 12h9M4 17h10M18 17h2"/>' +
    '<circle cx="14" cy="7" r="2"/><circle cx="9" cy="12" r="2"/><circle cx="16" cy="17" r="2"/>',
  keyboard:
    '<rect x="3" y="6" width="18" height="12" rx="2"/>' +
    '<path d="M7 10h1M11 10h1M15 10h1M8 14h8"/>',
  bell: '<path d="M6 16V11a6 6 0 0 1 12 0v5l1.5 2H4.5z"/><path d="M10 20h4"/>',
  lock:
    '<rect x="5" y="10" width="14" height="10" rx="2"/>' +
    '<path d="M8.5 10V7.5a3.5 3.5 0 0 1 7 0V10"/>',
  palette:
    '<circle cx="12" cy="12" r="8.5"/><circle cx="9" cy="9.5" r="1.1"/>' +
    '<circle cx="15" cy="9.5" r="1.1"/><circle cx="9.5" cy="15" r="1.1"/>',
  data:
    '<ellipse cx="12" cy="6" rx="7" ry="3"/>' +
    '<path d="M5 6v12c0 1.7 3.1 3 7 3s7-1.3 7-3V6"/>' +
    '<path d="M5 12c0 1.7 3.1 3 7 3s7-1.3 7-3"/>',
  video: '<rect x="3" y="6" width="12" height="12" rx="2"/><path d="M15 10l6-3v10l-6-3z"/>',
  image:
    '<rect x="3" y="5" width="18" height="14" rx="2"/>' +
    '<circle cx="8.5" cy="10" r="1.6"/><path d="M21 16l-5-5-6 6"/>',
  text: '<path d="M5 6h14M5 11h14M5 16h8"/>',
  box:
    '<path d="M12 3l8 4.5v9L12 21l-8-4.5v-9z"/>' +
    '<path d="M4 7.5l8 4.5 8-4.5M12 12v9"/>',
  eye:
    '<path d="M2.5 12S6 6 12 6s9.5 6 9.5 6-3.5 6-9.5 6-9.5-6-9.5-6z"/>' +
    '<circle cx="12" cy="12" r="2.6"/>',
  trash: '<path d="M4 7h16M9 7V5h6v2M6.5 7l1 13h9l1-13"/>',
  folder:
    '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  list:
    '<path d="M9 6.5h11M9 12h11M9 17.5h11"/>' +
    '<circle cx="4.5" cy="6.5" r="1.1"/><circle cx="4.5" cy="12" r="1.1"/>' +
    '<circle cx="4.5" cy="17.5" r="1.1"/>',
  add: '<path d="M12 5v14M5 12h14"/>',
  wave: '<path d="M3 12c2-6 4-6 6 0s4 6 6 0 4-6 6 0"/>',
};
