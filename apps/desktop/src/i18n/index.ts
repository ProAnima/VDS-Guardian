// The set of languages, their names, direction and the choice rule come from ProAnima Brand
// (`brand/pa-lang.js`, standard rules l10n-languages, l10n-choice, l10n-codes); only the
// product's own strings live here.
import { LANGUAGES, NAMES, dir, matchLanguage, pickLanguage, type Language } from "../brand/pa-lang.js";
import { commonString, isCommonKey, type CommonKey } from "./common";
import { ar } from "./messages-ar";
import { de } from "./messages-de";
import { es } from "./messages-es";
import { fr } from "./messages-fr";
import { hi } from "./messages-hi";
import { ja } from "./messages-ja";
import { ko } from "./messages-ko";
import { en, ru, type MessageKey } from "./messages-primary";
import { ptBr } from "./messages-pt-br";
import { zhHans } from "./messages-zh-hans";

export type LocaleId = Language;
/** The brand's order; each language is named in itself. */
export const localeIds: readonly LocaleId[] = LANGUAGES;
export const localeNames: Readonly<Record<LocaleId, string>> = NAMES;

/** The `language` setting: `system` or a code of the set. */
export type LanguageSetting = "system" | LocaleId;

export const messages = {
  ru, en, de, fr, es, "pt-BR": ptBr, "zh-Hans": zhHans, ja, ko, hi, ar,
} satisfies Record<LocaleId, Record<MessageKey, string>>;

/** A saved value, including codes of earlier versions such as `zh-CN`; anything else is `system`. */
export function readLanguageSetting(value: string | null | undefined): LanguageSetting {
  return matchLanguage(value) ?? "system";
}

/** The language shown: the saved choice, else the system language, else English. */
export function resolveLocale(setting: LanguageSetting, system?: readonly string[]): LocaleId {
  return pickLanguage({ saved: setting === "system" ? null : setting, system });
}

export function getDirection(locale: LocaleId): "ltr" | "rtl" {
  return dir(locale);
}

export type { CommonKey, MessageKey };
/** Product strings by their camelCase keys, the brand's shared strings by their dotted keys. */
export type TranslationKey = MessageKey | CommonKey;
export type Translate = (key: TranslationKey) => string;

export function createTranslator(locale: LocaleId): Translate {
  return (key) => (isCommonKey(key) ? commonString(locale, key) : messages[locale][key]);
}
