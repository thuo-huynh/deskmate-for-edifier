import { useEffect, useState } from "react";
import type { Action, Backend, Message, View } from "./bridge";
import { Controls } from "./components/Controls";
import { pending } from "./components/Pills";
import { Settings } from "./components/Settings";
import { cn, Button } from "./components/ui/button";
import { Unknown } from "./components/Unknown";
import { Unlinked } from "./components/Unlinked";
import { strings, type Strings } from "./strings";

const MESSAGES: Record<Message, keyof Strings> = {
  preset_failed: "preset_failed",
  band_failed: "band_failed",
  volume_failed: "volume_failed",
  input_failed: "input_failed",
  smart_light_failed: "light_failed",
  curve_name_empty: "name_empty",
  curve_name_taken: "name_taken",
  hotkey_clash: "hotkey_clash",
  save_failed: "save_failed",
};

const LINK: Record<View["link"], keyof Strings> = {
  linked: "linked",
  searching: "searching",
  reconnecting: "reconnecting",
  released: "released",
  not_found: "not_found",
};

/** Sets the theme the colour tokens read. */
function useTheme(theme: View["theme"] | undefined) {
  useEffect(() => {
    const light = window.matchMedia?.("(prefers-color-scheme: light)");
    const apply = () => {
      const shown = theme === "light" || theme === "dark" ? theme : light?.matches ? "light" : "dark";
      document.documentElement.dataset.theme = shown;
    };
    apply();
    light?.addEventListener("change", apply);
    return () => light?.removeEventListener("change", apply);
  }, [theme]);
}

function Banner({ tone, text, action }: { tone: "soft" | "warn" | "bad"; text: string; action?: [string, () => void] }) {
  return (
    <div
      role={tone === "bad" ? "alert" : "status"}
      className={cn(
        "flex shrink-0 items-center gap-2.5 rounded-lg px-3 py-2.5 text-[13px] font-semibold",
        { soft: "bg-soft text-accent", warn: "bg-warn-soft text-warn", bad: "bg-bad-soft text-bad" }[tone],
      )}
    >
      <span className="flex-1">{text}</span>
      {action && (
        <button type="button" className="min-h-8 font-extrabold" onClick={action[1]}>
          {action[0]}
        </button>
      )}
    </div>
  );
}

export function App({ backend }: { backend: Backend }) {
  const [view, setView] = useState<View>();
  const [settings, setSettings] = useState(false);
  useEffect(() => {
    let told = false;
    const stop = backend.subscribe((v) => {
      told = true;
      setView(v);
    });
    // An update that arrives first is newer than this answer.
    void backend.view().then((v) => !told && setView(v));
    return stop;
  }, [backend]);
  useTheme(view?.theme);
  useEffect(() => {
    if (view) document.documentElement.lang = view.shown_language;
  }, [view?.shown_language]);
  if (!view) return null;

  const t = strings(view.shown_language);
  const act = (a: Action) => backend.act(a);
  const linked = view.link === "linked";
  const model = linked ? view.speaker?.model : null;
  const unknown = linked && !model;
  const name = settings ? t.settings : unknown ? t.unknown : model ? `Edifier ${model}` : "Edifier";
  const firmware = linked ? view.speaker?.firmware : null;
  // The Speaker's own name, when it says more than the model in the title.
  const own = linked ? view.speaker?.name : null;
  const otherName = own && !(model && own.toUpperCase().endsWith(model)) ? own : null;
  const waiting = pending(view.preset, view.volume, view.input, view.smart_light, ...view.bands);

  return (
    <main className="flex h-dvh flex-col gap-4 overflow-auto px-6 py-5">
      <header className="flex shrink-0 items-center gap-2.5">
        <span className={cn("size-2 rounded-full", linked ? "bg-accent" : "bg-warn")} />
        <div className="flex flex-1 flex-col">
          <strong className="text-base">{name}</strong>
          <span role="status" className="text-xs text-muted">
            {waiting
              ? t.pending
              : [view.demo && t.demo, t[LINK[view.link]], otherName, firmware && `${t.firmware} ${firmware}`]
                  .filter(Boolean)
                  .join(" · ")}
          </span>
        </div>
        {linked && view.speaker && !view.speaker.verified && (
          <span className="text-[11px] font-bold text-warn">{t.unverified}</span>
        )}
        <Button variant="icon" aria-label={settings ? t.back : t.settings} onClick={() => setSettings(!settings)}>
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" aria-hidden="true">
            <path d={settings ? "M15 5l-7 7 7 7" : "M4 7h10M18 7h2M4 17h2M10 17h10M16 5v4M8 15v4"} />
          </svg>
        </Button>
      </header>

      {view.message ? (
        <Banner tone="bad" text={t[MESSAGES[view.message]]} action={[t.dismiss, () => act({ type: "dismiss_message" })]} />
      ) : view.hotkey_unavailable ? (
        <Banner tone="warn" text={t.hotkey_unavailable} />
      ) : (
        view.demo && <Banner tone="soft" text={t.demo_body} />
      )}

      {settings ? (
        <Settings
          view={view}
          t={t}
          act={act}
          setAutostart={(on) => backend.setAutostart(on)}
          captureHotkey={(on) => backend.captureHotkey(on)}
        />
      ) : !linked ? (
        <Unlinked view={view} t={t} act={act} />
      ) : unknown ? (
        <Unknown view={view} t={t} />
      ) : (
        <Controls view={view} t={t} act={act} />
      )}
    </main>
  );
}
