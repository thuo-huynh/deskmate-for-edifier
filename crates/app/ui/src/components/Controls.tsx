import { useEffect, useState } from "react";
import type { Action, View } from "../bridge";
import { presetName, type Strings } from "../strings";
import { EqPanel } from "./EqPanel";
import { Pills } from "./Pills";

function Volume({ view, t, act }: { view: View; t: Strings; act: (a: Action) => void }) {
  const [dragged, setDragged] = useState<number | null>(null);
  useEffect(() => setDragged(null), [view.volume]);
  if (!view.volume) return null;
  const value = dragged ?? view.volume.value;
  return (
    <div className="flex items-center gap-3 text-muted">
      <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" aria-hidden="true">
        <path d="M4 9v6h4l5 4V5L8 9H4zM16 9a4 4 0 010 6M18.5 7a7 7 0 010 10" />
      </svg>
      <input
        type="range"
        className="volume flex-1"
        style={{ "--fill": `${(100 * value) / view.volume_max}%` } as React.CSSProperties}
        aria-label={t.volume}
        min={0}
        max={view.volume_max}
        value={value}
        onChange={(e) => {
          setDragged(Number(e.target.value));
          act({ type: "set_volume", volume: Number(e.target.value) });
        }}
      />
      <span className="w-5 text-right text-xs tabular-nums">{value}</span>
    </div>
  );
}

export function Controls({ view, t, act }: { view: View; t: Strings; act: (a: Action) => void }) {
  return (
    <>
      <Pills
        label={t.preset}
        options={view.presets.map((p) => ({ id: p.id, label: presetName(t, p.name) }))}
        selected={view.preset?.value ?? null}
        onPick={(preset) => act({ type: "set_preset", preset })}
      />
      <EqPanel view={view} t={t} act={act} />
      <div className="mt-auto flex shrink-0 flex-col gap-4">
        <Volume view={view} t={t} act={act} />
        <Pills
          label={t.input}
          options={view.inputs.map((i) => ({ id: i.id, label: i.name }))}
          selected={view.input?.value ?? null}
          onPick={(source) => act({ type: "set_input", source })}
        />
      </div>
    </>
  );
}
