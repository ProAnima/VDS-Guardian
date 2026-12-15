import { useLayoutEffect, useRef } from "react";

const FOCUSABLE = "input:not([disabled]), select:not([disabled]), textarea:not([disabled]), button:not([disabled]), [tabindex]:not([tabindex='-1'])";

/**
 * A side drawer is a modal window (ProAnima Brand `dlg-outside`, `dlg-how`): it opens with
 * `showModal()`, so a click beside it reaches nothing and nothing behind it can be used. Focus moves
 * into the drawer when it opens (the first field, or the drawer itself) and returns to whatever
 * opened it once it closes. Esc and the cross are the drawer's own business (`ModalDrawer`).
 */
export function useDrawerFocus<T extends HTMLDialogElement>() {
  const ref = useRef<T>(null);
  useLayoutEffect(() => {
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const drawer = ref.current;
    if (drawer && !drawer.open) drawer.showModal();
    const first = drawer?.querySelector<HTMLElement>(`form ${FOCUSABLE}, .drawer__content ${FOCUSABLE}`);
    (first ?? drawer)?.focus({ preventScroll: true });
    return () => {
      if (drawer?.open) drawer.close();
      if (opener?.isConnected) opener.focus({ preventScroll: true });
    };
  }, []);
  return ref;
}
