import { act, useState } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useUnsavedInput } from "../shared/unsaved-input";
import { ModalDrawer } from "./ModalDrawer";
import { FeedbackForm } from "./settings/FeedbackForm";

(globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const t = (key: string) => key;

function Fields() {
  const [value, setValue] = useState("");
  useUnsavedInput(value !== "");
  return <form><input aria-label="name" value={value} onChange={(event) => setValue(event.target.value)} /></form>;
}

describe("modal drawer (ProAnima Brand dialogs)", () => {
  let container: HTMLDivElement;
  let root: Root;
  const onClose = vi.fn();

  beforeEach(() => { container = document.createElement("div"); document.body.append(container); root = createRoot(container); });
  afterEach(async () => { await act(async () => root.unmount()); container.remove(); vi.clearAllMocks(); });

  const render = (unsaved?: () => boolean) => act(async () => root.render(
    <ModalDrawer title="Settings" icon="settings-2" onClose={onClose} unsaved={unsaved} t={t}><Fields /></ModalDrawer>,
  ));
  const drawer = () => container.querySelector<HTMLDialogElement>("dialog.drawer") as HTMLDialogElement;
  const question = () => container.querySelector<HTMLDialogElement>("dialog.unsaved-question");
  const escape = (target: Element) => act(async () => { target.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true })); });
  const type = (value: string) => act(async () => {
    const input = container.querySelector("input") as HTMLInputElement;
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(input, value);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
  const button = (label: string) => [...container.querySelectorAll("button")].find((item) => item.textContent === label || item.getAttribute("aria-label") === label) as HTMLButtonElement;

  it("opens with showModal and has no backdrop handler: a click beside it does nothing", async () => {
    await render();
    expect(drawer().open).toBe(true);
    await act(async () => { drawer().dispatchEvent(new MouseEvent("click", { bubbles: true })); document.body.click(); });
    expect(onClose).not.toHaveBeenCalled();
    expect(drawer().open).toBe(true);
  });

  it("closes at once on Esc or the cross when nothing was typed", async () => {
    await render();
    await escape(drawer());
    expect(onClose).toHaveBeenCalledOnce();
    await act(async () => button("action.close").click());
    expect(onClose).toHaveBeenCalledTimes(2);
    expect(question()).toBeNull();
  });

  it("asks before Esc throws typed input away; Keep editing is focused and keeps it", async () => {
    await render();
    await type("vds-1");
    await escape(container.querySelector("input") as HTMLInputElement);
    expect(onClose).not.toHaveBeenCalled();
    expect(question()?.open).toBe(true);
    expect(question()?.textContent).toContain("dialog.unsaved.title");
    expect(document.activeElement?.textContent).toBe("dialog.unsaved.keep");
    await escape(question() as HTMLDialogElement);
    expect(question()).toBeNull();
    expect(onClose).not.toHaveBeenCalled();
    expect((container.querySelector("input") as HTMLInputElement).value).toBe("vds-1");
  });

  it("counts unsent feedback text as typed", async () => {
    await act(async () => root.render(<ModalDrawer title="Settings" icon="settings-2" onClose={onClose} t={t}><FeedbackForm locale="en" t={t} /></ModalDrawer>));
    const text = container.querySelector("textarea") as HTMLTextAreaElement;
    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")?.set?.call(text, "The tour hides a button");
      text.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await escape(text);
    expect(question()?.open).toBe(true);
    expect(onClose).not.toHaveBeenCalled();
  });

  it("closes after Close without saving, and asks for the cross as for Esc", async () => {
    await render();
    await type("vds-1");
    await act(async () => button("action.close").click());
    expect(question()).not.toBeNull();
    await act(async () => button("dialog.unsaved.discard").click());
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("refuses the native cancel event and asks when the drawer itself reports unsaved input", async () => {
    await render(() => true);
    const cancel = new Event("cancel", { cancelable: true });
    await act(async () => { drawer().dispatchEvent(cancel); });
    expect(cancel.defaultPrevented).toBe(true);
    expect(question()).not.toBeNull();
    expect(onClose).not.toHaveBeenCalled();
  });
});
