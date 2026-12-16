import type { en } from "./en";

/** A plain string, or plural forms keyed by Intl.PluralRules category (`other` is required). */
export type Msg = string | ({ other: string } & Partial<Record<Intl.LDMLPluralRule, string>>);

export type MessageKey = keyof typeof en;
/** Every locale must define exactly the English keys (checked by tsc and by i18n.test.ts). */
export type Catalog = Record<MessageKey, Msg>;

export type Locale =
  | "en"
  | "es"
  | "de"
  | "fr"
  | "pt-BR"
  | "it"
  | "nl"
  | "sv"
  | "pl"
  | "uk"
  | "ru"
  | "tr"
  | "ar"
  | "hi"
  | "id"
  | "vi"
  | "th"
  | "zh-CN"
  | "zh-TW"
  | "ja"
  | "ko";

/** Non-English catalogs load on demand (one chunk each); English lives in en.ts and is eager. */
export const loaders: Record<Exclude<Locale, "en">, () => Promise<Catalog>> = {
  es: () => import("./es").then((m) => m.es),
  de: () => import("./de").then((m) => m.de),
  fr: () => import("./fr").then((m) => m.fr),
  "pt-BR": () => import("./pt-BR").then((m) => m.ptBR),
  it: () => import("./it").then((m) => m.it),
  nl: () => import("./nl").then((m) => m.nl),
  sv: () => import("./sv").then((m) => m.sv),
  pl: () => import("./pl").then((m) => m.pl),
  uk: () => import("./uk").then((m) => m.uk),
  ru: () => import("./ru").then((m) => m.ru),
  tr: () => import("./tr").then((m) => m.tr),
  ar: () => import("./ar").then((m) => m.ar),
  hi: () => import("./hi").then((m) => m.hi),
  id: () => import("./id").then((m) => m.id),
  vi: () => import("./vi").then((m) => m.vi),
  th: () => import("./th").then((m) => m.th),
  "zh-CN": () => import("./zh-CN").then((m) => m.zhCN),
  "zh-TW": () => import("./zh-TW").then((m) => m.zhTW),
  ja: () => import("./ja").then((m) => m.ja),
  ko: () => import("./ko").then((m) => m.ko),
};
