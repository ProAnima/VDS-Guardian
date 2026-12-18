import { useState, type FormEvent, type ReactNode } from "react";
import type { Translate } from "../../i18n";
import { tip } from "../../shared/tip";
import { WorkCore } from "../WorkCore";
import { Icon } from "../Icon";
import { ancestors, leafName, typedRemotePath } from "./format";

interface ExplorerBarProps {
  /** The current folder; absent for Docker, which has no path. */
  path?: string;
  onReveal?: (path: string) => void;
  loading: boolean;
  onReload: () => void;
  /** Extra actions before refresh (the Files tab's file manager). */
  children?: ReactNode;
  t: Translate;
}

/** Where the operator is: clickable folders down to the current one, a typed path, and refresh. */
export function ExplorerBar({ path, onReveal, loading, onReload, children, t }: ExplorerBarProps) {
  const [typing, setTyping] = useState(false);
  return (
    <div className="explorer-bar">
      {path !== undefined && onReveal && (typing
        ? <PathInput path={path} onGo={(next) => { onReveal(next); setTyping(false); }} onCancel={() => setTyping(false)} t={t} />
        : <Crumbs path={path} onReveal={onReveal} onEdit={() => setTyping(true)} t={t} />)}
      <span className="explorer-bar__spacer" />
      {children}
      <button className="icon-button" type="button" disabled={loading} onClick={onReload} {...tip(t("browserRefresh"))}>
        {loading ? <WorkCore size={16} /> : <Icon name="refresh-cw" size={16} />}
      </button>
    </div>
  );
}

function Crumbs({ path, onReveal, onEdit, t }: { path: string; onReveal: (path: string) => void; onEdit: () => void; t: Translate }) {
  const chain = ancestors(path);
  return (
    <nav className="explorer-bar__crumbs" aria-label={t("explorerPath")} onDoubleClick={onEdit}>
      {chain.map((folder, index) => (
        <span key={folder} className="explorer-bar__crumb">
          {index > 0 && <Icon name="chevron-right" size={16} />}
          <button type="button" aria-current={index === chain.length - 1 ? "location" : undefined} onClick={() => onReveal(folder)}>
            {folder === "/" ? <Icon name="hard-drive" size={16} label="/" /> : leafName(folder)}
          </button>
        </span>
      ))}
      <button className="icon-button" type="button" onClick={onEdit} {...tip(t("explorerGoTo"))}><Icon name="square-pen" size={16} /></button>
    </nav>
  );
}

function PathInput({ path, onGo, onCancel, t }: { path: string; onGo: (path: string) => void; onCancel: () => void; t: Translate }) {
  const [value, setValue] = useState(path);
  const typed = typedRemotePath(value);
  const submit = (event: FormEvent) => { event.preventDefault(); if (typed) onGo(typed); };
  return (
    <form className="explorer-bar__path" onSubmit={submit}>
      <input
        value={value} autoFocus spellCheck={false} aria-label={t("explorerGoTo")} aria-invalid={!typed || undefined}
        onChange={(event) => setValue(event.target.value)} onBlur={onCancel}
        onKeyDown={(event) => { if (event.key === "Escape") { event.preventDefault(); onCancel(); } }}
      />
    </form>
  );
}

/** Column titles aligned with the tree rows. */
export function ExplorerColumns({ t }: { t: Translate }) {
  return (
    <div className="explorer-columns" aria-hidden="true">
      <span>{t("explorerName")}</span><span>{t("explorerSize")}</span><span>{t("explorerModified")}</span>
    </div>
  );
}
