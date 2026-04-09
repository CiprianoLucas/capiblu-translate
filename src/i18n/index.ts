import ar from "./locales/ar.json";
import bn from "./locales/bn.json";
import de from "./locales/de.json";
import en from "./locales/en.json";
import es from "./locales/es.json";
import fr from "./locales/fr.json";
import hi from "./locales/hi.json";
import id from "./locales/id.json";
import ja from "./locales/ja.json";
import ko from "./locales/ko.json";
import pt from "./locales/pt.json";
import ru from "./locales/ru.json";
import ur from "./locales/ur.json";
import zhCn from "./locales/zh-CN.json";

export const SUPPORTED_LANGUAGES = [
  "pt",
  "en",
  "es",
  "fr",
  "zh-CN",
  "ja",
  "ko",
  "hi",
  "ar",
  "bn",
  "ru",
  "id",
  "ur",
  "de",
] as const;

export type UiLanguage = (typeof SUPPORTED_LANGUAGES)[number];

type Dictionary = Record<string, string>;

const dictionaries: Record<UiLanguage, Dictionary> = {
  pt: pt as Dictionary,
  en: en as Dictionary,
  es: es as Dictionary,
  fr: fr as Dictionary,
  "zh-CN": zhCn as Dictionary,
  ja: ja as Dictionary,
  ko: ko as Dictionary,
  hi: hi as Dictionary,
  ar: ar as Dictionary,
  bn: bn as Dictionary,
  ru: ru as Dictionary,
  id: id as Dictionary,
  ur: ur as Dictionary,
  de: de as Dictionary,
};

export const DEFAULT_UI_LANGUAGE: UiLanguage = "pt";
const FALLBACK_LANGUAGE: UiLanguage = "en";
const STORAGE_KEY = "control_panel_ui_language";

const NATIVE_LANGUAGE_LABELS: Record<UiLanguage, string> = {
  pt: "Português",
  en: "English",
  es: "Español",
  fr: "Français",
  "zh-CN": "中文 (简体)",
  ja: "日本語",
  ko: "한국어",
  hi: "हिन्दी",
  ar: "العربية",
  bn: "বাংলা",
  ru: "Русский",
  id: "Bahasa Indonesia",
  ur: "اردو",
  de: "Deutsch",
};

export function t(language: UiLanguage, key: string): string {
  return (
    dictionaries[language]?.[key] ??
    dictionaries[FALLBACK_LANGUAGE]?.[key] ??
    key
  );
}

export function getLanguageLabel(
  _languageToRender: UiLanguage,
  languageLabelKey: UiLanguage,
): string {
  return NATIVE_LANGUAGE_LABELS[languageLabelKey];
}

export function isSupportedLanguage(value: string): value is UiLanguage {
  return SUPPORTED_LANGUAGES.includes(value as UiLanguage);
}

export function getStoredUiLanguage(): UiLanguage {
  try {
    const value = localStorage.getItem(STORAGE_KEY);
    if (value && isSupportedLanguage(value)) {
      return value;
    }
  } catch {
    // ignore storage errors
  }
  return DEFAULT_UI_LANGUAGE;
}

export function storeUiLanguage(language: UiLanguage): void {
  try {
    localStorage.setItem(STORAGE_KEY, language);
  } catch {
    // ignore storage errors
  }
}
