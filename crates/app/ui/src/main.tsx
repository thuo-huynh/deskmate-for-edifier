import "@fontsource-variable/plus-jakarta-sans";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { fakeBackend, linkedView } from "./fake-backend";
import "./index.css";
import { insideTauri, tauriBackend } from "./tauri-backend";

// In the app window the real backend answers; in a plain browser a pretend one does.
// Preview another state with ?link=released, ?lang=en or ?theme=light.
function preview() {
  const q = new URLSearchParams(window.location.search);
  const view = linkedView();
  view.link = (q.get("link") as typeof view.link) ?? view.link;
  view.shown_language = (q.get("lang") as typeof view.shown_language) ?? view.shown_language;
  view.theme = (q.get("theme") as typeof view.theme) ?? view.theme;
  return fakeBackend(view);
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App backend={insideTauri() ? tauriBackend : preview()} />
  </StrictMode>,
);
