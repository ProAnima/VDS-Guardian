import { useId, useLayoutEffect, useRef, type KeyboardEvent } from "react";
import type { Translate } from "../i18n";

/**
 * "Close without saving?" (ProAnima Brand `dlg-keep`, the shared `dialog.unsaved.*` strings): asked
 * when a drawer with something typed in it is closed by Esc or its cross. *Keep editing* is focused
 * and is what Esc answers; a click beside it does nothing.
 */
export function UnsavedQuestion({ onKeep, onDiscard, t }: { onKeep: () => void; onDiscard: () => void; t: Translate }) {
  const id = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const keep = useRef<HTMLButtonElement>(null);
  useLayoutEffect(() => {
    const element = dialog.current;
    if (element && !element.open) element.showModal();
    keep.current?.focus();
    return () => { if (element?.open) element.close(); };
  }, []);
  // Esc is handled on keydown so it never reaches the drawer underneath.
  const onKeyDown = (event: KeyboardEvent<HTMLDialogElement>) => {
    if (event.key !== "Escape") return;
    event.preventDefault(); event.stopPropagation(); onKeep();
  };
  return (
    <dialog ref={dialog} className="unsaved-question pa-pop" role="alertdialog" aria-labelledby={`${id}title`} aria-describedby={`${id}body`}
      onKeyDown={onKeyDown} onCancel={(event) => { event.preventDefault(); event.stopPropagation(); onKeep(); }}>
      <h2 id={`${id}title`}>{t("dialog.unsaved.title")}</h2>
      <p id={`${id}body`}>{t("dialog.unsaved.body")}</p>
      <footer className="unsaved-question__actions">
        <button className="button button--secondary" type="button" onClick={onDiscard}>{t("dialog.unsaved.discard")}</button>
        <button className="button button--primary" type="button" ref={keep} onClick={onKeep}>{t("dialog.unsaved.keep")}</button>
      </footer>
    </dialog>
  );
}
