import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Backend, View } from "./bridge";

export const tauriBackend: Backend = {
  view: () => invoke("view"),
  subscribe(listener) {
    const stop = listen<View>("view", (e) => listener(e.payload));
    return () => void stop.then((f) => f());
  },
  act: (action) => void invoke("act", { action }),
  setAutostart: (on) => void invoke("set_autostart", { on }),
  captureHotkey: (on) => void invoke("capture_hotkey", { on }),
};

export const insideTauri = () => "__TAURI_INTERNALS__" in window;
