import { locales, type LocaleId } from "../i18n";
import { themeIds, type ThemeId } from "../shared/preferences";
import { tip } from "../shared/tip";
import type { Preferences } from "../shared/usePreferences";
import { Icon, type IconName } from "./Icon";

const themeView: Record<ThemeId, { icon: IconName; label: "themeSystem" | "themeLight" | "themeDark" }> = {
  system: { icon: "laptop", label: "themeSystem" },
  light: { icon: "sun", label: "themeLight" },
  dark: { icon: "moon", label: "themeDark" },
};

export function AppHeader({ preferences }: { preferences: Preferences }) {
  const { locale, setLocale, theme, setTheme, t } = preferences;
  const next = themeIds[(themeIds.indexOf(theme) + 1) % themeIds.length] ?? "system";
  const { icon: themeIcon, label } = themeView[theme];
  return (
    <header className="topbar">
      <label className="locale-control" data-tip={t("language")} data-tip-side="stop">
        <Icon name="globe" size={16} />
        <select value={locale} onChange={(event) => setLocale(event.target.value as LocaleId)} aria-label={t("language")}>
          {locales.map((option) => <option key={option.id} value={option.id}>{option.label}</option>)}
        </select>
      </label>
      <button className="icon-button icon-button--large" type="button" data-tip-side="stop" onClick={() => setTheme(next)} {...tip(`${t("theme")}: ${t(label)}`)}>
        <Icon name={themeIcon} size={16} />
      </button>
    </header>
  );
}
