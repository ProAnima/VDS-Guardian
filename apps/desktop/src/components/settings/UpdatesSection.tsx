import type { Translate } from "../../i18n";
import { setStatistics, setUpdates, type UpdateChannel } from "../../shared/commands";
import type { AppSettingsState, UpdateState } from "../../shared/useAppSettings";
import { Icon } from "../Icon";
import { InstallNumber } from "./InstallNumber";
import { updateFailureKey } from "./update-text";

interface UpdatesProps { app: AppSettingsState; update: UpdateState; t: Translate }

/** Updates (upd-settings): automatic checks, channel, current version and Check for updates. */
export function UpdatesSection({ app, update, t }: UpdatesProps) {
  const settings = app.settings;
  if (!settings) return null;
  if (!settings.updatesAvailable) return <p className="settings-note">{t("updatesUnavailable")}</p>;
  const save = (auto: boolean, channel: UpdateChannel) => void app.apply(() => setUpdates(auto, channel));
  return (
    <div className="settings-group">
      <label className="setting-row">
        <span>{t("settings.updates.auto.label")}</span>
        <input type="checkbox" checked={settings.updatesAuto} onChange={(event) => save(event.target.checked, settings.updatesChannel)} />
      </label>
      <div className="setting-row">
        <span>{t("settings.updates.channel.label")}</span>
        <div className="segmented" role="radiogroup" aria-label={t("settings.updates.channel.label")}>
          {(["stable", "beta"] as const).map((channel) => (
            <button key={channel} type="button" role="radio" aria-checked={settings.updatesChannel === channel} data-active={settings.updatesChannel === channel || undefined} onClick={() => save(settings.updatesAuto, channel)}>
              {t(channel === "stable" ? "settings.updates.stable" : "settings.updates.beta")}
            </button>
          ))}
        </div>
      </div>
      <UpdateCheck version={settings.version} update={update} t={t} />
      {app.failed && <p className="settings-error" role="alert">{t("settingSaveFailed")}</p>}
    </div>
  );
}

function UpdateCheck({ version, update, t }: { version: string; update: UpdateState; t: Translate }) {
  const { state, check, install } = update;
  const found = state.phase === "ready" || state.phase === "installing" || state.phase === "failed" ? state.update : undefined;
  const status = state.phase === "current" ? t("settings.updates.current")
    : state.phase === "failed" ? t(updateFailureKey(state.code))
    : found ? t("updateReady").replace("{version}", found.version) : "";
  return (
    <div className="setting-row setting-row--stack">
      <span>{t("about.version").replace("{version}", version)}{status && <small role="status" data-failed={state.phase === "failed" || undefined}>{status}</small>}</span>
      {found
        ? <button className="button button--primary" type="button" disabled={state.phase === "installing"} onClick={() => void install(found)}><Icon name="circle-arrow-up" size={16} />{state.phase === "installing" ? t("updateInstalling") : t("updateInstall")}</button>
        : <button className="button button--secondary" type="button" disabled={state.phase === "checking"} onClick={() => void check()}><Icon name="refresh-cw" size={16} />{state.phase === "checking" ? t("updateChecking") : t("settings.updates.check")}</button>}
    </div>
  );
}

/** Privacy: the statistics switch and the install number; nothing about servers ever leaves (ADR 0025). */
export function PrivacySection({ app, t }: { app: AppSettingsState; t: Translate }) {
  const settings = app.settings;
  if (!settings) return null;
  return (
    <div className="settings-group">
      <label className="setting-row">
        <span>{t("settings.statistics.enabled.label")}<small>{t("settings.statistics.hint")}</small></span>
        <input type="checkbox" checked={settings.statisticsEnabled} onChange={(event) => void app.apply(() => setStatistics(event.target.checked))} />
      </label>
      <InstallNumber app={app} t={t} />
      <p className="settings-note"><Icon name="lock-keyhole" size={16} />{t("privacyNothing")}</p>
      {app.failed && <p className="settings-error" role="alert">{t("settingSaveFailed")}</p>}
    </div>
  );
}
