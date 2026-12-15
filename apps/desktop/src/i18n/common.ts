// The studio's shared strings (standard rule l10n-common): taken from ProAnima Brand
// (`brand/l10n/<code>.json`, copied by scripts/brand-assets.mjs) and never rewritten here.
import type { LocaleId } from ".";
import ar from "../brand/l10n/ar.json";
import de from "../brand/l10n/de.json";
import en from "../brand/l10n/en.json";
import es from "../brand/l10n/es.json";
import fr from "../brand/l10n/fr.json";
import hi from "../brand/l10n/hi.json";
import ja from "../brand/l10n/ja.json";
import ko from "../brand/l10n/ko.json";
import ptBr from "../brand/l10n/pt-BR.json";
import ru from "../brand/l10n/ru.json";
import zhHans from "../brand/l10n/zh-Hans.json";

export type CommonKey = keyof typeof en;

const common: Record<LocaleId, Partial<Record<CommonKey, string>>> = {
  ru, en, de, fr, es, "pt-BR": ptBr, "zh-Hans": zhHans, ja, ko, hi, ar,
};

/** A shared string; a missing translation falls back to English (rule l10n-fallback). */
export function commonString(locale: LocaleId, key: CommonKey): string {
  return common[locale][key] ?? en[key];
}

export function isCommonKey(key: string): key is CommonKey {
  return Object.hasOwn(en, key);
}
