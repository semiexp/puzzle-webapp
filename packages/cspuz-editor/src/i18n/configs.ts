import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import en from "./en.json";
import ja from "./ja.json";

declare module "i18next" {
  interface CustomTypeOptions {
    resources: { translation: typeof ja };
  }
}

i18n.use(initReactI18next).init({
  resources: {
    en: { translation: en satisfies typeof ja },
    ja: { translation: ja },
  },
  lng: "ja",
  fallbackLng: "en",
  interpolation: { escapeValue: false },
});
