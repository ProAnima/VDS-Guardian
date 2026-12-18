export interface Box { x: number; y: number; width: number; height: number }
export interface Size { width: number; height: number }

const GAP = 12;
const MARGIN = 12;

const clamp = (value: number, low: number, high: number) => Math.max(low, Math.min(value, Math.max(low, high)));

/**
 * Where a tour card goes: beside the part of the window it explains, on the first side with room
 * (after it, below, above, before), always kept on screen. Without a part to point at, or when the
 * part fills the window, the card sits in the middle.
 */
export function placeCard(anchor: Box | null, card: Size, view: Size): { x: number; y: number } {
  const keep = (x: number, y: number) => ({ x: clamp(x, MARGIN, view.width - card.width - MARGIN), y: clamp(y, MARGIN, view.height - card.height - MARGIN) });
  const middle = keep((view.width - card.width) / 2, (view.height - card.height) / 2);
  if (!anchor) return middle;
  const right = anchor.x + anchor.width;
  const bottom = anchor.y + anchor.height;
  const sides = [
    { fits: right + GAP + card.width + MARGIN <= view.width, x: right + GAP, y: anchor.y },
    { fits: bottom + GAP + card.height + MARGIN <= view.height, x: right - card.width, y: bottom + GAP },
    { fits: anchor.y - GAP - card.height >= MARGIN, x: anchor.x, y: anchor.y - GAP - card.height },
    { fits: anchor.x - GAP - card.width >= MARGIN, x: anchor.x - GAP - card.width, y: anchor.y },
  ];
  const side = sides.find((item) => item.fits);
  return side ? keep(side.x, side.y) : middle;
}
