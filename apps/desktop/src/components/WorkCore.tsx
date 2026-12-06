import type { CSSProperties } from "react";

/**
 * The indicator of work: the core of ProAnima Brand, pulsing (`.pa-core[data-state="working"]` in
 * `brand/proanima-motion.css`). It takes the box of the icon it stands in for (`size`), so a button
 * or a row keeps its size, and it always stands next to a word that says what is going on.
 */
export function WorkCore({ size = 16 }: { size?: number }) {
  return <i className="pa-core work-core" data-state="working" aria-hidden="true" style={{ "--work-box": `${size}px` } as CSSProperties} />;
}
