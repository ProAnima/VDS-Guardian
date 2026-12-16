import { useId, useLayoutEffect, useRef, type KeyboardEvent } from "react";
import type { Translate } from "../i18n";

interface KeepQuestionProps { title: string; body: string; keep: string; leave: string; onKeep: () => void; onLeave: () => void }

/**
 * A keep-or-leave question (ProAnima Brand `dlg-keep`): *keep* is focused and is what Esc answers;
 * a click beside it does nothing.
 */
export function KeepQuestion({ title, body, keep, leave, onKeep, onLeave }: KeepQuestionProps) {
  const id = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const keepButton = useRef<HTMLButtonElement>(null);
  useLayoutEffect(() => {
    const element = dialog.current;
    if (element && !element.open) element.showModal();
    keepButton.current?.focus();
    return () => { if (element?.open) element.close(); };
  }, []);
  // Esc is handled on keydown so it never reaches what is underneath.
  const onKeyDown = (event: KeyboardEvent<HTMLDialogElement>) => {
    if (event.key !== "Escape") return;
    event.preventDefault(); event.stopPropagation(); onKeep();
  };
  return (
    <dialog ref={dialog} className="unsaved-question pa-pop" role="alertdialog" aria-labelledby={`${id}title`} aria-describedby={`${id}body`}
      onKeyDown={onKeyDown} onCancel={(event) => { event.preventDefault(); event.stopPropagation(); onKeep(); }}>
      <h2 id={`${id}title`}>{title}</h2>
      <p id={`${id}body`}>{body}</p>
      <footer className="unsaved-question__actions">
        <button className="button button--secondary" type="button" onClick={onLeave}>{leave}</button>
        <button className="button button--primary" type="button" ref={keepButton} onClick={onKeep}>{keep}</button>
      </footer>
    </dialog>
  );
}

/** "Close without saving?", asked when a drawer with something typed in it is closed. */
export function UnsavedQuestion({ onKeep, onDiscard, t }: { onKeep: () => void; onDiscard: () => void; t: Translate }) {
  return <KeepQuestion title={t("dialog.unsaved.title")} body={t("dialog.unsaved.body")} keep={t("dialog.unsaved.keep")} leave={t("dialog.unsaved.discard")} onKeep={onKeep} onLeave={onDiscard} />;
}
