import { getDirection, readLanguageSetting, type LanguageSetting, type LocaleId } from "../i18n";
export { createTranslator } from "../i18n";

export const themeIds = ["system", "light", "dark"] as const;
export type ThemeId = (typeof themeIds)[number];
export type ResolvedTheme = Exclude<ThemeId, "system">;

/** The studio's shared keys (set-keys); the keys of earlier builds are read once and then dropped. */
export const storageKeys = { language: "language", theme: "theme.mode" } as const;
const earlierKeys = { language: "vds-guardian.locale", theme: "vds-guardian.theme" } as const;

export function readStored(key: keyof typeof storageKeys): string | null {
  return localStorage.getItem(storageKeys[key]) ?? localStorage.getItem(earlierKeys[key]);
}

export function storePreferences(language: string, theme: string): void {
  localStorage.setItem(storageKeys.language, language);
  localStorage.setItem(storageKeys.theme, theme);
  localStorage.removeItem(earlierKeys.language);
  localStorage.removeItem(earlierKeys.theme);
}

export function resolveTheme(theme: ThemeId, systemDark: boolean): ResolvedTheme {
  return theme === "system" ? (systemDark ? "dark" : "light") : theme;
}

export function readTheme(value: string | null): ThemeId {
  return themeIds.find((theme) => theme === value) ?? "system";
}

export function applyDocumentPreferences(locale: LocaleId, theme: ResolvedTheme): void {
  document.documentElement.lang = locale;
  document.documentElement.dir = getDirection(locale);
  document.documentElement.dataset.theme = theme;
  document.documentElement.style.colorScheme = theme;
}

export function getInitialLanguage(): LanguageSetting {
  return readLanguageSetting(readStored("language"));
}

export function systemLanguages(): readonly string[] {
  return navigator.languages.length > 0 ? navigator.languages : [navigator.language];
}
