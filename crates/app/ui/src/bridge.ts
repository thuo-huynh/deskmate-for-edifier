/** What the window sees (a View) and may ask for (an Action). Mirrors `core/src/bridge.rs`. */

export type LinkState = "searching" | "linked" | "reconnecting" | "released" | "not_found";
export type Language = "en" | "vi";
export type Theme = "system" | "light" | "dark";
export type Message =
  | "preset_failed"
  | "band_failed"
  | "volume_failed"
  | "input_failed"
  | "smart_light_failed"
  | "curve_name_empty"
  | "curve_name_taken"
  | "hotkey_clash"
  | "save_failed";

export interface Setting<T> {
  value: T;
  pending: boolean;
}
export interface Choice {
  id: number;
  name: string;
}
export interface Band {
  frequency: number;
  gain_db: number;
  pending: boolean;
}

export interface View {
  link: LinkState;
  speaker: { model: string | null; name: string | null; firmware: string | null; verified: boolean } | null;
  presets: Choice[];
  preset: Setting<number> | null;
  bands: Band[];
  max_gain_db: number;
  gain_step_db: number;
  volume: Setting<number> | null;
  volume_max: number;
  inputs: Choice[];
  input: Setting<number> | null;
  smart_light: Setting<{ timer: number; sensitivity: number }> | null;
  saved_curves: string[];
  hotkeys: { preset: string; input: string };
  message: Message | null;
  report: string | null;
  language: Language | null;
  theme: Theme;
  shown_language: Language;
  autostart: boolean;
  hotkey_unavailable: boolean;
  demo: boolean;
  version: string;
}

export type Action =
  | { type: "set_preset"; preset: number }
  | { type: "set_band_gain"; index: number; gain_db: number }
  | { type: "reset_eq" }
  | { type: "set_volume"; volume: number }
  | { type: "set_input"; source: number }
  | { type: "set_smart_light"; timer: number; sensitivity: number }
  | { type: "save_curve"; name: string }
  | { type: "apply_curve"; name: string }
  | { type: "rename_curve"; name: string; new_name: string }
  | { type: "delete_curve"; name: string }
  | { type: "release" }
  | { type: "take_back" }
  | { type: "set_hotkeys"; preset: string; input: string }
  | { type: "dismiss_message" }
  | { type: "set_language"; language: Language }
  | { type: "set_theme"; theme: Theme };

export interface Backend {
  view(): Promise<View>;
  subscribe(listener: (view: View) => void): () => void;
  act(action: Action): void;
  setAutostart(on: boolean): void;
  /** True while a new Hotkey is being recorded. */
  captureHotkey(on: boolean): void;
}
