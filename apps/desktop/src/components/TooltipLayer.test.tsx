import { act, useState } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useDrawerFocus } from "../shared/useDrawerFocus";
import { TooltipLayer } from "./TooltipLayer";

(globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

describe("tooltip layer", () => {
  let container: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    vi.useFakeTimers();
    container = document.createElement("div"); document.body.append(container); root = createRoot(container);
  });

  afterEach(async () => {
    await act(async () => root.unmount()); container.remove(); vi.useRealTimers();
  });

  const bubble = () => document.querySelector<HTMLElement>("[role='tooltip']");

  it("shows the hint on keyboard focus, not only on hover, and hides it on Escape", async () => {
    await act(async () => root.render(<><TooltipLayer /><span tabIndex={0} role="img" aria-label="Why" data-tip="Because">?</span></>));
    const hint = container.querySelector<HTMLElement>("[data-tip]");
    await act(async () => { hint?.focus(); vi.advanceTimersByTime(500); });
    expect(bubble()?.textContent).toBe("Because");
    await act(async () => { document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" })); });
    expect(bubble()).toBeNull();
  });

  it("does not pop the focus hint up when the element was just clicked", async () => {
    await act(async () => root.render(<><TooltipLayer /><button type="button" data-tip="Backups">B</button></>));
    const target = container.querySelector<HTMLElement>("[data-tip]");
    await act(async () => { document.dispatchEvent(new Event("pointerdown")); target?.focus(); vi.advanceTimersByTime(500); });
    expect(bubble()).toBeNull();
  });

  it("finds the hint from an inner icon and keeps the bubble inside the window", async () => {
    await act(async () => root.render(<><TooltipLayer /><button type="button" data-tip="Refresh"><svg data-testid="icon" /></button></>));
    const icon = container.querySelector("svg");
    await act(async () => { icon?.dispatchEvent(new Event("pointerover", { bubbles: true })); vi.advanceTimersByTime(500); });
    const shown = bubble();
    expect(shown?.textContent).toBe("Refresh");
    expect(Number.parseFloat(shown?.style.left ?? "-1")).toBeGreaterThanOrEqual(8);
    expect(Number.parseFloat(shown?.style.top ?? "-1")).toBeGreaterThanOrEqual(8);
  });
});

describe("drawer focus", () => {
  let container: HTMLDivElement;
  let root: Root;

  beforeEach(() => { container = document.createElement("div"); document.body.append(container); root = createRoot(container); });
  afterEach(async () => { await act(async () => root.unmount()); container.remove(); });

  function Drawer() {
    const ref = useDrawerFocus<HTMLDialogElement>();
    return <dialog ref={ref} tabIndex={-1}><form><input aria-label="first" /></form></dialog>;
  }

  function Host() {
    const [open, setOpen] = useState(false);
    return (
      <>
        <button type="button" onClick={() => setOpen(!open)}>toggle</button>
        {open && <Drawer />}
      </>
    );
  }

  it("opens the drawer as a modal dialog, moves focus into it and returns focus to the opener", async () => {
    await act(async () => root.render(<Host />));
    const opener = container.querySelector("button");
    opener?.focus();
    await act(async () => opener?.click());
    expect(container.querySelector("dialog")?.open).toBe(true);
    expect(document.activeElement?.getAttribute("aria-label")).toBe("first");
    await act(async () => opener?.click());
    expect(container.querySelector("dialog")).toBeNull();
    expect(document.activeElement).toBe(opener);
  });

  it("shows the tooltip as a popover when the browser has them, so it stays above a modal drawer", async () => {
    vi.useFakeTimers();
    const shown = vi.fn();
    const original = HTMLElement.prototype.showPopover;
    HTMLElement.prototype.showPopover = function showPopover() { shown(); };
    const matches = Element.prototype.matches;
    Element.prototype.matches = function patched(this: Element, selector: string) { return selector === ":popover-open" ? false : matches.call(this, selector); };
    try {
      await act(async () => root.render(<><TooltipLayer /><button type="button" data-tip="Close">x</button></>));
      await act(async () => { container.querySelector("button")?.dispatchEvent(new Event("pointerover", { bubbles: true })); vi.advanceTimersByTime(500); });
      expect(document.querySelector("[role='tooltip']")?.getAttribute("popover")).toBe("manual");
      expect(shown).toHaveBeenCalled();
    } finally {
      HTMLElement.prototype.showPopover = original; Element.prototype.matches = matches; vi.useRealTimers();
    }
  });
});
