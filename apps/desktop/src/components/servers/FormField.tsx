import type { ReactNode } from "react";
import { Icon } from "../Icon";

export function Field({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <label className="field">
      <span className="field__label">{label}{hint && <span className="field__hint" data-tip={hint} data-tip-side="start" tabIndex={0} role="img" aria-label={hint}><Icon name="circle-question-mark" size={16} /></span>}</span>
      {children}
    </label>
  );
}
