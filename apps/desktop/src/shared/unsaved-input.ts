import { createContext, useContext, useEffect, useId } from "react";

/** What each part of an open drawer reports: whether it holds typed input that closing would lose. */
export const UnsavedInputContext = createContext<Map<string, boolean> | null>(null);

/**
 * A form inside a drawer says whether closing the drawer now would throw away something the
 * operator typed (ProAnima Brand `dlg-keep`). The drawer asks "Close without saving?" only then.
 * Outside a drawer this does nothing.
 */
export function useUnsavedInput(dirty: boolean) {
  const fields = useContext(UnsavedInputContext);
  const id = useId();
  useEffect(() => {
    if (!fields) return;
    fields.set(id, dirty);
    return () => { fields.delete(id); };
  }, [fields, id, dirty]);
}

export function hasUnsavedInput(fields: Map<string, boolean>): boolean {
  return [...fields.values()].some(Boolean);
}
