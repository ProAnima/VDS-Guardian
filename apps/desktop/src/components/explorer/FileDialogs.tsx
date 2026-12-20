import { useId, useLayoutEffect, useRef, useState, type FormEvent, type ReactNode } from "react";
import type { Translate } from "../../i18n";
import { byteSize } from "../servers/backup-status";
import { UnsavedQuestion } from "../UnsavedQuestion";
import { WorkCore } from "../WorkCore";
import { Icon } from "../Icon";
import { leafName } from "./format";
import type { FileActions } from "./useFileActions";

/** The open file-manager question, if any: a name to type, or a deletion to confirm. */
export function FileDialogs({ actions, t }: { actions: FileActions; t: Translate }) {
  const { dialog } = actions;
  if (!dialog) return null;
  if (dialog.kind === "delete") return <DeleteQuestion actions={actions} t={t} />;
  const create = dialog.kind === "create";
  return <NameDialog title={t(create ? "fmNewFolder" : "fmRename")} initial={create ? "" : dialog.name} submit={t(create ? "fmCreate" : "fmSave")} actions={actions} t={t} />;
}

interface NameDialogProps { title: string; initial: string; submit: string; actions: FileActions; t: Translate }

/** A name to type. Esc with a changed name asks first (dlg-keep); Cancel is a choice and just closes. */
function NameDialog({ title, initial, submit, actions, t }: NameDialogProps) {
  const [name, setName] = useState(initial);
  const [asking, setAsking] = useState(false);
  const valid = name.trim() !== "" && !name.includes("/") && name !== "." && name !== "..";
  const send = (event: FormEvent) => { event.preventDefault(); if (valid) void actions.confirm(name.trim()); };
  const escape = () => (name.trim() !== "" && name !== initial ? setAsking(true) : actions.close());
  return (
    <Modal title={title} onCancel={escape}>
      <form onSubmit={send}>
        <label className="field"><span className="field__label">{t("fmName")}</span>
          <input value={name} onChange={(event) => setName(event.target.value)} autoFocus spellCheck={false} maxLength={255} aria-invalid={(name !== "" && !valid) || undefined} />
        </label>
        {actions.failure && <p className="server-form__warning" role="alert"><Icon name="circle-exclamation-point" size={16} />{actions.failure}</p>}
        <footer className="unsaved-question__actions">
          <button className="button button--secondary" type="button" onClick={actions.close}>{t("fmCancel")}</button>
          <button className="button button--primary" type="submit" disabled={!valid || actions.busy}>{actions.busy && <WorkCore size={16} />}{submit}</button>
        </footer>
      </form>
      {asking && <UnsavedQuestion onKeep={() => setAsking(false)} onDiscard={actions.close} t={t} />}
    </Modal>
  );
}

function DeleteQuestion({ actions, t }: { actions: FileActions; t: Translate }) {
  const dialog = actions.dialog?.kind === "delete" ? actions.dialog : undefined;
  if (!dialog) return null;
  const { preview } = dialog;
  return (
    <Modal title={t("fmDeleteTitle")} onCancel={actions.close}>
      <p className="file-delete__path"><Icon name="trash" size={16} /><code>{dialog.path}</code></p>
      {preview
        ? <p className="file-delete__count"><strong>{preview.entries.toLocaleString()}</strong> {t("fmDeleteItems")} · {byteSize(preview.kib * 1024)}</p>
        : !actions.failure && <p className="file-delete__count"><WorkCore size={16} />{t("fmDeleteCounting")}</p>}
      <p>{t("fmDeleteIrreversible")}</p>
      {actions.failure && <p className="server-form__warning" role="alert"><Icon name="circle-exclamation-point" size={16} />{actions.failure}</p>}
      <footer className="unsaved-question__actions">
        <button className="button button--primary" type="button" autoFocus onClick={actions.close}>{t("fmCancel")}</button>
        <button className="button button--danger" type="button" disabled={!preview || actions.busy} onClick={() => void actions.confirm(leafName(dialog.path))}>
          {actions.busy ? <WorkCore size={16} /> : <Icon name="trash" size={16} />}{t("fmDeleteConfirm")}
        </button>
      </footer>
    </Modal>
  );
}

/**
 * A small modal window; Esc and Cancel close it, a click beside it does nothing. Esc is taken on
 * keydown: a webview may refuse to let a page cancel a second `cancel` event.
 */
function Modal({ title, onCancel, children }: { title: string; onCancel: () => void; children: ReactNode }) {
  const id = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  useLayoutEffect(() => {
    const element = dialog.current;
    if (element && !element.open) element.showModal();
    return () => { if (element?.open) element.close(); };
  }, []);
  return (
    <dialog ref={dialog} className="unsaved-question file-dialog pa-pop" aria-labelledby={`${id}title`}
      onKeyDown={(event) => { if (event.key === "Escape" && !event.defaultPrevented) { event.preventDefault(); onCancel(); } }}
      onCancel={(event) => { event.preventDefault(); onCancel(); }}>
      <h2 id={`${id}title`}>{title}</h2>
      {children}
    </dialog>
  );
}
