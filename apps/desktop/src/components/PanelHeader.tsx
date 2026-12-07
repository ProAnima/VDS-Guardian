import type { ReactNode } from "react";
import { Icon, type IconName } from "./Icon";

interface PanelHeaderProps {
  id: string;
  icon: IconName;
  title: string;
  /** Longer explanation, shown only as a tooltip so the panel stays one line tall. */
  hint?: string;
  children?: ReactNode;
}

export function PanelHeader({ id, icon, title, hint, children }: PanelHeaderProps) {
  return (
    <header className="panel-header">
      <Icon name={icon} size={16} />
      <h2 id={id}>{title}</h2>
      {hint && <span className="field__hint" data-tip={hint} data-tip-side="start" tabIndex={0} role="img" aria-label={hint}><Icon name="circle-question-mark" size={16} /></span>}
      <span className="panel-header__end">{children}</span>
    </header>
  );
}
