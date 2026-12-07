import { createElement } from "react";
import { ICON_ATTRS, ICONS, type IconName } from "../brand/pa-icons.js";

export type { IconName };

/** The brand writes SVG attributes as in markup (`stroke-width`); React wants them in camelCase. */
const camel = (attrs: Readonly<Record<string, string>>) =>
  Object.fromEntries(Object.entries(attrs).map(([key, value]) => [key.replace(/-([a-z])/g, (_, letter: string) => letter.toUpperCase()), value]));
const svgAttrs = camel(ICON_ATTRS);
const shapes = new Map<IconName, ReturnType<typeof createElement>[]>();
const shapesOf = (name: IconName) => {
  let list = shapes.get(name);
  if (!list) { list = ICONS[name].map(([tag, attrs], key) => createElement(tag, { key, ...camel(attrs) })); shapes.set(name, list); }
  return list;
};

interface IconProps {
  name: IconName;
  /** Box in px. The brand's sizes: 24 by default, 16 or 20 in dense panels and buttons. */
  size?: number;
  /** A name makes the icon an image; without one it is decoration next to a word. */
  label?: string;
  className?: string;
}

/**
 * A UI icon from ProAnima Brand (Lucide, grid 24, line 2, `currentColor`; licence in
 * `brand/LICENSE-Lucide.txt`). The shapes come from `brand/pa-icons.js`: an icon that is not in
 * the brand's set does not type-check, and is added to the brand first.
 */
export function Icon({ name, size = 24, label, className }: IconProps) {
  const a11y = label ? { role: "img", "aria-label": label } : { "aria-hidden": true };
  return (
    <svg {...svgAttrs} width={size} height={size} className={className ? `pa-ui-icon ${className}` : "pa-ui-icon"} focusable="false" {...a11y}>
      {shapesOf(name)}
    </svg>
  );
}
