import { setStatistics } from "../../shared/commands";
import type { Translate } from "../../i18n";
import type { AppSettingsState } from "../../shared/useAppSettings";

/** The one question about statistics (stat-consent): asked once, two equal answers, off until yes. */
export function ConsentPrompt({ app, t }: { app: AppSettingsState; t: Translate }) {
  if (!app.settings || app.settings.statisticsAsked) return null;
  const answer = (enabled: boolean) => void app.apply(() => setStatistics(enabled));
  return (
    <section className="consent pa-toast-in" role="dialog" aria-labelledby="consent-title">
      <strong id="consent-title">{t("consentTitle")}</strong>
      <p>{t("consentBody")}</p>
      <p className="consent__what">{t("settings.statistics.hint")}</p>
      {app.failed && <p className="consent__error" role="alert">{t("settingSaveFailed")}</p>}
      <div className="consent__actions">
        <button className="button button--secondary" type="button" onClick={() => answer(false)}>{t("consentNo")}</button>
        <button className="button button--secondary" type="button" onClick={() => answer(true)}>{t("consentYes")}</button>
      </div>
    </section>
  );
}
