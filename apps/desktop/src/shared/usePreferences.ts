import { useEffect, useMemo, useState } from "react";
import { resolveLocale, type LanguageSetting } from "../i18n";
import {
  applyDocumentPreferences,
  createTranslator,
  getInitialLanguage,
  readTheme,
  resolveTheme,
  storageKeys,
  systemLanguages,
  type ThemeId,
} from "./preferences";

export function usePreferences() {
  const [language, setLanguage] = useState<LanguageSetting>(getInitialLanguage);
  const [system, setSystem] = useState(systemLanguages);
  const locale = resolveLocale(language, system);
  const [theme, setTheme] = useState<ThemeId>(() => readTheme(localStorage.getItem(storageKeys.theme)));
  const [systemDark, setSystemDark] = useState(() => matchMedia("(prefers-color-scheme: dark)").matches);
  const resolvedTheme = resolveTheme(theme, systemDark);

  useEffect(() => {
    const media = matchMedia("(prefers-color-scheme: dark)");
    const update = (event: MediaQueryListEvent) => setSystemDark(event.matches);
    const updateLanguages = () => setSystem(systemLanguages());
    media.addEventListener("change", update);
    addEventListener("languagechange", updateLanguages);
    return () => {
      media.removeEventListener("change", update);
      removeEventListener("languagechange", updateLanguages);
    };
  }, []);

  useEffect(() => {
    applyDocumentPreferences(locale, resolvedTheme);
    localStorage.setItem(storageKeys.locale, language);
    localStorage.setItem(storageKeys.theme, theme);
  }, [language, locale, resolvedTheme, theme]);

  return useMemo(() => ({
    language, setLanguage, locale, theme, setTheme, resolvedTheme, t: createTranslator(locale),
  }), [language, locale, resolvedTheme, theme]);
}

export type Preferences = ReturnType<typeof usePreferences>;
