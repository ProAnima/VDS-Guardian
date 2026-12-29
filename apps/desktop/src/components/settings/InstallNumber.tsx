import { useId, useLayoutEffect, useRef, useState } from "react";
import type { Translate } from "../../i18n";
import { closePreviousInstallId } from "../../shared/commands";
import type { AppSettingsState } from "../../shared/useAppSettings";
import { tip } from "../../shared/tip";
import { Icon } from "../Icon";

/**
 * The install number under the statistics switch (stat-number): the studio finds this install's
 * data only by it. When turning statistics off replaced it, the previous number takes its place
 * until the person closes the message (stat-number-old): two numbers are never shown together.
 */
export function InstallNumber({ app, t }: { app: AppSettingsState; t: Translate }) {
  const current = app.settings?.installId;
  const previous = app.settings?.previousInstallId;
  const region = useRef<HTMLDivElement>(null);
  const closed = useRef(false);
  // The focused cross goes away with its message: the focus moves to what took its place.
  useLayoutEffect(() => {
    if (closed.current) region.current?.querySelector("button")?.focus();
    closed.current = false;
  }, [previous]);
  const close = async (id: string) => { closed.current = true; if (!await app.apply(() => closePreviousInstallId(id))) closed.current = false; };
  return (
    <div className="install-number-place" role="status" aria-atomic="false" ref={region}>
      {previous ? <PreviousNumber key={previous} id={previous} onClose={() => void close(previous)} t={t} />
        : current ? <CurrentNumber key={current} id={current} t={t} /> : null}
    </div>
  );
}

function CurrentNumber({ id, t }: { id: string; t: Translate }) {
  const label = useId();
  return (
    <div className="setting-row install-number">
      <span><span id={label}>{t("settings.install_id.label")}</span><bdi dir="ltr">{id}</bdi><small>{t("settings.install_id.hint")}</small></span>
      <CopyNumber id={id} label={label} t={t} />
    </div>
  );
}

function PreviousNumber({ id, onClose, t }: { id: string; onClose: () => void; t: Translate }) {
  const label = useId();
  return (
    <div className="install-number install-number--previous">
      <header>
        <strong id={label}>{t("settings.install_id.old")}</strong>
        <CopyNumber id={id} label={label} t={t} />
        <button className="icon-button" type="button" onClick={onClose} {...tip(t("action.close"))}><Icon name="x" size={16} /></button>
      </header>
      <bdi dir="ltr">{id}</bdi>
      <small>{t("settings.install_id.old_hint").replace("{email}", "info@proanima.net")}</small>
    </div>
  );
}

function CopyNumber({ id, label, t }: { id: string; label: string; t: Translate }) {
  const [copied, setCopied] = useState(false);
  const copy = () => void navigator.clipboard.writeText(id).then(() => setCopied(true), () => setCopied(false));
  return (
    <button className="button button--secondary" type="button" aria-describedby={label} onClick={copy}>{copied ? t("settings.install_id.copied") : t("action.copy")}</button>
  );
}
