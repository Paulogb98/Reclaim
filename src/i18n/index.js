import pt from './pt.js';
import en from './en.js';

export const STRINGS = { pt, en };

export function getStrings(lang) {
  return STRINGS[lang] ?? STRINGS.en;
}
