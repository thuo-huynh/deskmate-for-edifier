/** Generated table: see `src/i18n.rs`. */
import table from "./strings.json";

export type Strings = typeof table.en;
export const strings = (language: "en" | "vi"): Strings => table[language];

const PRESETS: Record<string, keyof Strings> = {
  Music: "music",
  Monitor: "monitor",
  Game: "game",
  Movie: "movie",
  Customized: "custom",
  Classic: "classic",
  Dynamic: "dynamic",
  Custom: "custom_m90",
};
export const presetName = (t: Strings, name: string) => (PRESETS[name] ? t[PRESETS[name]] : name);
