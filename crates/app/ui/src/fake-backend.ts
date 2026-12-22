/** A pretend backend for the browser preview (`npm run dev`) and the component tests. */
import type { Action, Backend, View } from "./bridge";

export function linkedView(): View {
  return {
    link: "linked",
    speaker: { model: "M60", name: "EDIFIER M60", firmware: "2.4.1", verified: true },
    presets: ["Music", "Monitor", "Game", "Movie", "Customized"].map((name, id) => ({ id, name })),
    preset: { value: 4, pending: false },
    bands: [62, 250, 1000, 4000, 8000, 16000].map((frequency, i) => ({
      frequency,
      gain_db: [2, 1, -0.5, 0, 1, 1.5][i],
      pending: false,
    })),
    max_gain_db: 3,
    gain_step_db: 0.5,
    volume: { value: 8, pending: false },
    volume_max: 16,
    inputs: ["Bluetooth", "USB", "AUX"].map((name, i) => ({ id: i + 1, name })),
    input: { value: 1, pending: false },
    smart_light: { value: { timer: 1, sensitivity: 1 }, pending: false },
    saved_curves: ["Night", "Films"],
    hotkeys: { preset: "Ctrl+Alt+P", input: "Ctrl+Alt+I" },
    message: null,
    report: null,
    language: null,
    theme: "system",
    shown_language: "vi",
    autostart: false,
    hotkey_unavailable: false,
    demo: false,
    version: "0.1.0",
  };
}

export function fakeBackend(initial: View = linkedView()) {
  let view = initial;
  const sent: Action[] = [];
  const listeners = new Set<(v: View) => void>();
  const show = (patch: Partial<View>) => {
    view = { ...view, ...patch };
    listeners.forEach((l) => l(view));
  };
  const backend: Backend = {
    view: async () => view,
    subscribe(listener) {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
    act(action) {
      sent.push(action);
      if (action.type === "set_preset") show({ preset: { value: action.preset, pending: false } });
      if (action.type === "set_input") show({ input: { value: action.source, pending: false } });
      if (action.type === "set_volume") show({ volume: { value: action.volume, pending: false } });
      if (action.type === "set_language") show({ language: action.language, shown_language: action.language });
      if (action.type === "set_theme") show({ theme: action.theme });
      if (action.type === "release") show({ link: "released" });
      if (action.type === "take_back") show({ link: "linked" });
      if (action.type === "set_band_gain")
        show({ bands: view.bands.map((b, i) => (i === action.index ? { ...b, gain_db: action.gain_db } : b)) });
    },
    setAutostart: (autostart) => show({ autostart }),
    captureHotkey: () => {},
  };
  return { ...backend, sent, show };
}
