// Minimum-viable i18n. V0: static single-locale lookup; the public
// shape (`t(key, params)`) stays stable when a real runtime — Tauri
// plugin, locale switch, etc. — lands later.

import enMessages from "./locales/en.json";

const messages: Record<string, string> = enMessages;

/**
 * Resolves an i18n key to its localised string.
 * Interpolates `{name}` placeholders from `params`.
 * Falls back to the key itself if not registered (loud + harmless).
 */
export function t(key: string, params?: Record<string, string | number>): string {
  let value = messages[key];
  if (value === undefined) {
    return key;
  }
  if (params) {
    for (const [name, replacement] of Object.entries(params)) {
      value = value.replaceAll(`{${name}}`, String(replacement));
    }
  }
  return value;
}
