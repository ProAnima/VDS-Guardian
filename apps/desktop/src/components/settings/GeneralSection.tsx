import { localeIds, localeNames, type LanguageSetting } from "../../i18n";
import { themeIds, type ThemeId } from "../../shared/preferences";
import type { Preferences } from "../../shared/usePreferences";
import { Icon, type IconName } from "../Icon";

const themes: Record<ThemeId, { icon: IconName; label: "settings.theme.system" | "settings.theme.light" | "settings.theme.dark" }> = {
  system: { icon: "laptop", label: "settings.theme.system" },
  light: { icon: "sun", label: "settings.theme.light" },
  dark: { icon: "moon", label: "settings.theme.dark" },
};

/** General and Appearance: the interface language, the theme and the tour again. */
export function GeneralSection({ preferences, onTour }: { preferences: Preferences; onTour: () => void }) {
  const { language, setLanguage, theme, setTheme, t } = preferences;
  return (
    <div className="settings-group">
      <label className="setting-row">
        <span>{t("settings.language.label")}</span>
        <select value={language} onChange={(event) => setLanguage(event.target.value as LanguageSetting)}>
          <option value="system">{t("settings.language.system")}</option>
          {localeIds.map((id) => <option key={id} value={id} lang={id}>{localeNames[id]}</option>)}
        </select>
      </label>
      <div className="setting-row">
        <span>{t("settings.theme.mode.label")}</span>
        <div className="segmented" role="radiogroup" aria-label={t("settings.theme.mode.label")}>
          {themeIds.map((id) => (
            <button key={id} type="button" role="radio" aria-checked={theme === id} data-active={theme === id || undefined} onClick={() => setTheme(id)}>
              <Icon name={themes[id].icon} size={16} />{t(themes[id].label)}
            </button>
          ))}
        </div>
      </div>
      <button className="button button--secondary settings-tour" type="button" onClick={onTour}><Icon name="circle-play" size={16} />{t("tour.start")}</button>
    </div>
  );
}
