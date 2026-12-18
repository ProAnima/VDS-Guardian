import { useLayoutEffect, useState, type RefObject } from "react";
import { placeCard, type Box } from "./placement";

const PAD = 4;

/** The visible box of the part named by `data-tour`, or null when it is not on screen. */
function findPart(name: string | undefined): Box | null {
  if (!name) return null;
  const rect = document.querySelector(`[data-tour="${name}"]`)?.getBoundingClientRect();
  if (!rect || rect.width === 0 || rect.height === 0) return null;
  // Padded, but kept inside the window so the ring is never cut by its edge.
  const x = Math.max(2, rect.left - PAD);
  const y = Math.max(2, rect.top - PAD);
  return { x, y, width: Math.min(window.innerWidth - 2, rect.right + PAD) - x, height: Math.min(window.innerHeight - 2, rect.bottom + PAD) - y };
}

/** The highlighted part and where the card stands, kept right when the window is resized. */
export function useStepLayout(part: string | undefined, card: RefObject<HTMLElement | null>, step: number) {
  const [layout, setLayout] = useState<{ part: Box | null; x: number; y: number }>({ part: null, x: 0, y: 0 });
  useLayoutEffect(() => {
    const place = () => {
      const box = findPart(part);
      const size = { width: card.current?.offsetWidth ?? 0, height: card.current?.offsetHeight ?? 0 };
      setLayout({ part: box, ...placeCard(box, size, { width: window.innerWidth, height: window.innerHeight }) });
    };
    place();
    window.addEventListener("resize", place);
    return () => window.removeEventListener("resize", place);
  }, [part, card, step]);
  return layout;
}
