import { describe, expect, it } from "vitest";
import { placeCard } from "./placement";

const view = { width: 1200, height: 800 };
const card = { width: 340, height: 180 };

describe("tour card placement", () => {
  it("stands after a sidebar button, level with it", () => {
    expect(placeCard({ x: 4, y: 100, width: 48, height: 48 }, card, view)).toEqual({ x: 64, y: 100 });
  });

  it("goes below a part at the end of the top bar, kept on screen", () => {
    expect(placeCard({ x: 1080, y: 2, width: 110, height: 34 }, card, view)).toEqual({ x: 848, y: 48 });
  });

  it("goes above a part at the bottom right corner", () => {
    expect(placeCard({ x: 1100, y: 740, width: 90, height: 50 }, card, view)).toEqual({ x: 848, y: 548 });
  });

  it("sits in the middle when there is nothing to point at or the part fills the window", () => {
    expect(placeCard(null, card, view)).toEqual({ x: 430, y: 310 });
    expect(placeCard({ x: 60, y: 40, width: 1140, height: 760 }, card, view)).toEqual({ x: 430, y: 310 });
  });

  it("never leaves the window, even when it is narrower than the card", () => {
    const position = placeCard(null, card, { width: 300, height: 150 });
    expect(position).toEqual({ x: 12, y: 12 });
  });
});
