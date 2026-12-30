import { describe, expect, it } from "vitest";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { createTranslator, getDirection, localeIds, localeNames, messages, readLanguageSetting, resolveLocale } from ".";

describe("localization registry", () => {
  it("ships every language of the brand set, complete and in the brand's order", () => {
    expect(localeIds).toEqual(["ru", "en", "de", "fr", "es", "pt-BR", "zh-Hans", "ja", "ko", "hi", "ar"]);
    const englishKeys = Object.keys(messages.en).sort();
    for (const locale of localeIds) {
      expect(Object.keys(messages[locale]).sort(), locale).toEqual(englishKeys);
      expect(Object.values(messages[locale]).every((value) => value.trim().length > 0), locale).toBe(true);
    }
    expect(localeNames.hi).toBe("हिन्दी");
  });

  it("keeps Russian complete and production components free of hard-coded Cyrillic copy", () => {
    expect(Object.keys(messages.ru).sort()).toEqual(Object.keys(messages.en).sort());
    const components = join(process.cwd(), "src", "components");
    const files = readdirSync(components)
      .filter((name) => name.endsWith(".tsx") && !name.includes(".test."));
    for (const file of files) {
      expect(readFileSync(join(components, file), "utf8"), file).not.toMatch(/[А-Яа-яЁё]/u);
    }
  });

  it("does not leak Russian or long English fallback copy into other locales", () => {
    for (const locale of localeIds.filter((id) => id !== "en" && id !== "ru")) {
      const localized = messages[locale];
      expect(Object.values(localized).join(" "), locale).not.toMatch(/[А-Яа-яЁё]/u);
      for (const key of Object.keys(messages.en) as Array<keyof typeof messages.en>) {
        if (messages.en[key].length > 20) expect(localized[key], `${locale}.${key}`).not.toBe(messages.en[key]);
      }
    }
  });

  it("has the brand's strings about the install number in every language, with a place for the address", () => {
    const keys = ["settings.install_id.label", "settings.install_id.hint", "settings.install_id.old", "settings.install_id.old_hint", "settings.install_id.copied", "action.copy"] as const;
    const english = createTranslator("en");
    for (const locale of localeIds) {
      const t = createTranslator(locale);
      expect(t("settings.install_id.old_hint"), locale).toContain("{email}");
      if (locale !== "en") for (const key of keys) expect(t(key), `${locale}.${key}`).not.toBe(english(key));
    }
  });

  it("follows the brand's choice rule: saved, else system, else English", () => {
    expect(resolveLocale("de", ["ru-RU"])).toBe("de");
    expect(resolveLocale("system", ["ru-RU"])).toBe("ru");
    expect(resolveLocale("system", ["pt-PT"])).toBe("pt-BR");
    expect(resolveLocale("system", ["zh-TW"])).toBe("zh-Hans");
    expect(resolveLocale("system", ["sw-KE"])).toBe("en");
    expect(getDirection("ar")).toBe("rtl");
  });

  it("reads saved values of earlier versions", () => {
    expect(readLanguageSetting("zh-CN")).toBe("zh-Hans");
    expect(readLanguageSetting("system")).toBe("system");
    expect(readLanguageSetting(null)).toBe("system");
    expect(readLanguageSetting("klingon")).toBe("system");
  });
});
