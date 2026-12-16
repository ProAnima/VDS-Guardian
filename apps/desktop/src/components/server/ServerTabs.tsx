import type { KeyboardEvent } from "react";
import type { Translate } from "../../i18n";
import { Icon } from "../Icon";
import { serverTabs, tabId, type ServerTab } from "./server-tabs";

/** WAI-ARIA tabs: one tab stop, arrows/Home/End move between tabs and open them. */
export function ServerTabs({ profileId, tab, onSelect, t }: { profileId: string; tab: ServerTab; onSelect: (tab: ServerTab) => void; t: Translate }) {
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const index = serverTabs.findIndex((item) => item.id === tab);
    const rtl = document.documentElement.dir === "rtl";
    const step = { ArrowRight: rtl ? -1 : 1, ArrowLeft: rtl ? 1 : -1 }[event.key];
    const next = event.key === "Home" ? 0 : event.key === "End" ? serverTabs.length - 1 : step === undefined ? undefined : (index + step + serverTabs.length) % serverTabs.length;
    if (next === undefined) return;
    event.preventDefault();
    onSelect(serverTabs[next]?.id ?? tab);
    event.currentTarget.querySelectorAll<HTMLElement>("[role='tab']")[next]?.focus();
  };
  return (
    <div className="server-tabs" role="tablist" aria-label={t("serverManagerTitle")} onKeyDown={onKeyDown}>
      {serverTabs.map((item) => (
        <button
          key={item.id} id={`${tabId(profileId, item.id)}-tab`} className="server-tabs__tab" type="button" role="tab"
          aria-selected={item.id === tab} aria-controls={tabId(profileId, item.id)} tabIndex={item.id === tab ? 0 : -1}
          onClick={() => onSelect(item.id)}
        ><Icon name={item.icon} size={16} />{t(item.label)}</button>
      ))}
    </div>
  );
}
