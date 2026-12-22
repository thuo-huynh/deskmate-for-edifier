import { useEffect, useState, type KeyboardEvent } from "react";
import type { Action, View } from "../bridge";
import type { Strings } from "../strings";
import { Pills } from "./Pills";
import { Button } from "./ui/button";

/** "Ctrl+Alt+P" from a key press; null until a modifier and another key are down. */
export function combination(e: Pick<KeyboardEvent, "ctrlKey" | "altKey" | "shiftKey" | "metaKey" | "code">) {
  const key = /^(?:Key([A-Z])|Digit([0-9])|(F\d{1,2}))$/.exec(e.code);
  const modifiers = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super"].filter(Boolean);
  // Shift alone would take a capital letter away from every other app.
  if (!key || !(e.ctrlKey || e.altKey || e.metaKey)) return null;
  return [...modifiers, key[1] ?? key[2] ?? key[3]].join("+");
}

function Hotkey({
  label,
  keys,
  t,
  onChange,
  onCapture,
}: {
  label: string;
  keys: string;
  t: Strings;
  onChange: (k: string) => void;
  onCapture: (on: boolean) => void;
}) {
  const [listening, setListening] = useState(false);
  useEffect(() => {
    if (!listening) return;
    onCapture(true);
    return () => onCapture(false);
  }, [listening]);
  return (
    <div className="flex items-center gap-2.5">
      <span className="flex-1">{label}</span>
      <button
        type="button"
        aria-label={`${label}: ${keys}`}
        className="min-h-8 rounded-md bg-card-2 px-2.5 font-mono text-xs"
        onClick={() => setListening(true)}
        onBlur={() => setListening(false)}
        onKeyDown={(e) => {
          if (!listening || e.key === "Tab") return;
          e.preventDefault();
          if (e.key === "Escape") return setListening(false);
          const next = combination(e);
          if (!next) return;
          setListening(false);
          onChange(next);
        }}
      >
        {listening ? t.press_keys : keys}
      </button>
    </div>
  );
}

export function Settings({
  view,
  t,
  act,
  setAutostart,
  captureHotkey,
}: {
  view: View;
  t: Strings;
  act: (a: Action) => void;
  setAutostart: (on: boolean) => void;
  captureHotkey: (on: boolean) => void;
}) {
  const light = view.link === "linked" ? view.smart_light?.value : undefined;
  const { preset, input } = view.hotkeys;
  return (
    <div className="flex shrink-0 flex-col gap-3">
      {light && (
        <>
          <strong>
            {t.light} · {t.stays}
          </strong>
          <Pills
            label={t.stays}
            options={["5 s", "10 s", "20 s", t.always].map((label, id) => ({ id, label }))}
            selected={light.timer}
            onPick={(timer) => act({ type: "set_smart_light", timer, sensitivity: light.sensitivity })}
          />
          <strong>{t.sensitivity}</strong>
          <Pills
            label={t.sensitivity}
            options={[t.high, t.normal, t.low].map((label, id) => ({ id, label }))}
            selected={light.sensitivity}
            onPick={(sensitivity) => act({ type: "set_smart_light", timer: light.timer, sensitivity })}
          />
        </>
      )}
      <strong>{t.language}</strong>
      <Pills
        label={t.language}
        options={[
          { id: "en" as const, label: "English" },
          { id: "vi" as const, label: "Tiếng Việt" },
        ]}
        selected={view.shown_language}
        onPick={(language) => act({ type: "set_language", language })}
      />
      <strong>{t.theme}</strong>
      <Pills
        label={t.theme}
        options={[
          { id: "system" as const, label: t.system },
          { id: "light" as const, label: t.light_theme },
          { id: "dark" as const, label: t.dark_theme },
        ]}
        selected={view.theme}
        onPick={(theme) => act({ type: "set_theme", theme })}
      />
      <label className="flex min-h-9 items-center gap-3">
        <strong className="flex-1">{t.startup}</strong>
        <input
          type="checkbox"
          role="switch"
          checked={view.autostart}
          onChange={(e) => setAutostart(e.target.checked)}
          className="relative h-[26px] w-11 appearance-none rounded-full bg-line-2 checked:bg-accent after:absolute after:top-[3px] after:left-[3px] after:size-5 after:rounded-full after:bg-white checked:after:left-[21px]"
        />
      </label>
      <Hotkey onCapture={captureHotkey} label={t.hk_preset} keys={preset} t={t} onChange={(k) => act({ type: "set_hotkeys", preset: k, input })} />
      <Hotkey onCapture={captureHotkey} label={t.hk_input} keys={input} t={t} onChange={(k) => act({ type: "set_hotkeys", preset, input: k })} />
      {view.link === "linked" && <Button onClick={() => act({ type: "release" })}>{t.release}</Button>}
      <span className="text-center text-[11px] text-muted">
        {view.speaker?.firmware && `${t.firmware} ${view.speaker.firmware} · `}
        Deskmate {view.version} · GPL-3.0 · {t.not_affiliated}
      </span>
    </div>
  );
}
