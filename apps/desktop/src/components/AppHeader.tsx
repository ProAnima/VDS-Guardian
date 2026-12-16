import { localeIds, localeNames, type LanguageSetting } from "../i18n";
import { themeIds, type ThemeId } from "../shared/preferences";
import { tip } from "../shared/tip";
import type { Preferences } from "../shared/usePreferences";
import { Icon, type IconName } from "./Icon";

const themeView: Record<ThemeId, { icon: IconName; label: "settings.theme.system" | "settings.theme.light" | "settings.theme.dark" }> = {
  system: { icon: "laptop", label: "settings.theme.system" },
  light: { icon: "sun", label: "settings.theme.light" },
  dark: { icon: "moon", label: "settings.theme.dark" },
};

export function AppHeader({ preferences }: { preferences: Preferences }) {
  const { language, setLanguage, theme, setTheme, t } = preferences;
  const next = themeIds[(themeIds.indexOf(theme) + 1) % themeIds.length] ?? "system";
  const { icon: themeIcon, label } = themeView[theme];
  return (
    <header className="topbar">
      <label className="locale-control" data-tip={t("settings.language.label")} data-tip-side="stop">
        <Icon name="globe" size={16} />
        <select value={language} onChange={(event) => setLanguage(event.target.value as LanguageSetting)} aria-label={t("settings.language.label")}>
          <option value="system">{t("settings.language.system")}</option>
          {localeIds.map((id) => <option key={id} value={id} lang={id}>{localeNames[id]}</option>)}
        </select>
      </label>
      <button className="icon-button icon-button--large" type="button" data-tip-side="stop" onClick={() => setTheme(next)} {...tip(`${t("settings.theme.mode.label")}: ${t(label)}`)}>
        <Icon name={themeIcon} size={16} />
      </button>
    </header>
  );
}
