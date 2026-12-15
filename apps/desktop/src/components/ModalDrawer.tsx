import { useState, type KeyboardEvent, type ReactNode } from "react";
import type { Translate } from "../i18n";
import { tip } from "../shared/tip";
import { hasUnsavedInput, UnsavedInputContext } from "../shared/unsaved-input";
import { useDrawerFocus } from "../shared/useDrawerFocus";
import { Icon, type IconName } from "./Icon";
import { UnsavedQuestion } from "./UnsavedQuestion";

interface ModalDrawerProps {
  title: string;
  icon: IconName;
  onClose: () => void;
  /** Whether closing now would lose something typed, besides what the forms inside report. */
  unsaved?: () => boolean;
  children: ReactNode;
  t: Translate;
}

/**
 * A side drawer over the window (ProAnima Brand, area `dialogs`): a native `<dialog>` opened with
 * `showModal()`. A click beside it does nothing; only its cross and Esc close it. If something typed
 * would be lost, they ask "Close without saving?" first (`dlg-keep`); an untouched drawer just closes.
 */
export function ModalDrawer({ title, icon, onClose, unsaved, children, t }: ModalDrawerProps) {
  const drawer = useDrawerFocus<HTMLDialogElement>();
  const [fields] = useState(() => new Map<string, boolean>());
  const [asking, setAsking] = useState(false);
  const requestClose = () => { if (unsaved?.() || hasUnsavedInput(fields)) setAsking(true); else onClose(); };
  // Esc is taken on keydown: a webview may refuse to let a page cancel a second `cancel` event.
  const onKeyDown = (event: KeyboardEvent<HTMLDialogElement>) => {
    if (event.key !== "Escape" || event.defaultPrevented) return;
    event.preventDefault(); requestClose();
  };
  return (
    <dialog className="drawer pa-sheet" ref={drawer} tabIndex={-1} aria-label={title} onKeyDown={onKeyDown}
      onCancel={(event) => { event.preventDefault(); requestClose(); }}>
      <header className="drawer__header">
        <Icon name={icon} size={16} /><strong>{title}</strong>
        <button className="icon-button" type="button" onClick={requestClose} {...tip(t("action.close"))}><Icon name="x" size={16} /></button>
      </header>
      <UnsavedInputContext.Provider value={fields}>{children}</UnsavedInputContext.Provider>
      {asking && <UnsavedQuestion onKeep={() => setAsking(false)} onDiscard={() => { setAsking(false); onClose(); }} t={t} />}
    </dialog>
  );
}
