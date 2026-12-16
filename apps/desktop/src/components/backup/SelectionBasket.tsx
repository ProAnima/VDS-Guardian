import type { ReactNode } from "react";
import type { Translate } from "../../i18n";
import type { BackupSelectionItem } from "../../shared/commands";
import { tip } from "../../shared/tip";
import { leafName } from "../explorer/format";
import { itemKey, pathsForItem } from "../explorer/selection";
import { WorkCore } from "../WorkCore";
import { Icon, type IconName } from "../Icon";

interface SelectionBasketProps {
  items: BackupSelectionItem[];
  sqlitePath: string;
  reviewing: boolean;
  onSqliteChange: (value: string) => void;
  onRemove: (item: BackupSelectionItem) => void;
  onClear: () => void;
  onReview: () => void;
  /** Placed above the review button: the storage to write to. */
  children?: ReactNode;
  /** No storage to write to yet. */
  blocked?: boolean;
  t: Translate;
}

export function SelectionBasket(props: SelectionBasketProps) {
  const { items, t } = props;
  const pathCount = new Set(items.flatMap(pathsForItem)).size;
  return (
    <aside className="basket" aria-label={t("browserSelected")}>
      <header className="basket__header">
        <Icon name="folder-check" size={16} />
        <strong>{items.length}</strong>
        <span className="basket__paths" {...tip(`${pathCount} ${t("dockerPathsCount")}`)}>{pathCount}</span>
        <button className="icon-button" type="button" disabled={items.length === 0} onClick={props.onClear} {...tip(t("selectionClear"))}><Icon name="trash" size={16} /></button>
      </header>
      <ul className="basket__list">
        {items.map((item) => <BasketRow item={item} key={itemKey(item)} onRemove={props.onRemove} t={t} />)}
        {items.length === 0 && <li className="basket__empty" data-tip={t("selectionEmptyHint")}><Icon name="folder-check" size={24} /><span className="sr-only">{t("selectionEmptyHint")}</span></li>}
      </ul>
      <label className="basket__sqlite" data-tip={t("captureDatabaseHint")} data-tip-side="start">
        <Icon name="database" size={16} />
        <input value={props.sqlitePath} onChange={(event) => props.onSqliteChange(event.target.value)} placeholder="/srv/app/app.sqlite" aria-label={t("captureDatabasePath")} spellCheck={false} />
      </label>
      {props.children}
      <button className="button button--primary basket__go" type="button" disabled={items.length === 0 || props.reviewing || props.blocked} onClick={props.onReview}>
        {props.reviewing ? <WorkCore size={16} /> : <Icon name="check" size={16} />}
        {props.reviewing ? t("captureReviewing") : t("backupReview")}
      </button>
    </aside>
  );
}

function BasketRow({ item, onRemove, t }: { item: BackupSelectionItem; onRemove: (item: BackupSelectionItem) => void; t: Translate }) {
  const view = describe(item);
  return (
    <li className="basket__row" data-tip={view.paths} data-tip-side="start">
      <span className="basket__icon" data-tone={view.tone}><Icon name={view.icon} size={16} /></span>
      <span className="basket__name">{view.name}</span>
      <button className="icon-button" type="button" onClick={() => onRemove(item)} {...tip(`${t("browserRemove")} ${view.name}`)}><Icon name="x" size={16} /></button>
    </li>
  );
}

function describe(item: BackupSelectionItem): { icon: IconName; tone: string; name: string; paths: string } {
  if (item.kind === "remote_path") return { icon: "folder-check", tone: "folder", name: leafName(item.absolutePath), paths: item.absolutePath };
  if (item.kind === "docker_mount") return { icon: "container", tone: "docker", name: item.mountDestination, paths: item.capturablePath };
  return { icon: "boxes", tone: "docker", name: item.groupId, paths: item.capturablePaths.join("\n") };
}
