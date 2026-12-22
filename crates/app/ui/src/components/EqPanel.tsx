import { motion, useReducedMotion } from "motion/react";
import { useEffect, useState } from "react";
import type { Action, Band, View } from "../bridge";
import type { Strings } from "../strings";
import { Button } from "./ui/button";

const HEIGHT = 150;
const THUMB = 14;
const format = (db: number) => (db > 0 ? "+" : "") + db.toFixed(1);
const hertz = (f: number) => (f >= 1000 ? `${f / 1000}k` : String(f));

/** Distance from the top of a fader to the centre of its thumb. */
const centre = (gain: number, max: number) => THUMB / 2 + ((max - gain) / (2 * max)) * (HEIGHT - THUMB);

function curve(gains: number[], max: number) {
  const step = 600 / gains.length;
  const points = gains.map((g, i) => [step * (i + 0.5), centre(g, max)]);
  const middle = points.slice(1).map((p, i) => {
    const [x, y] = points[i];
    return `C${x + step / 2} ${y} ${p[0] - step / 2} ${p[1]} ${p[0]} ${p[1]}`;
  });
  return `M0 ${points[0][1]} L${points[0].join(" ")} ${middle.join(" ")} L600 ${points[points.length - 1][1]}`;
}

function Fader({
  band,
  view,
  dragging,
  onDrag,
}: {
  band: Band;
  view: View;
  dragging: boolean;
  onDrag: (gain: number) => void;
}) {
  const still = useReducedMotion();
  const label = `${band.frequency} Hz`;
  return (
    <div className="flex flex-col items-center gap-1">
      <span className="h-5 text-[11px] font-bold text-muted tabular-nums">{format(band.gain_db)}</span>
      <div className="fader relative h-[150px] w-8 rounded-2xl">
        <motion.span
          className="absolute left-[9px] size-3.5 rounded-full bg-knob"
          initial={false}
          animate={{ top: centre(band.gain_db, view.max_gain_db) - THUMB / 2 }}
          transition={{ duration: still || dragging ? 0 : 0.22 }}
        />
        <input
          type="range"
          className="absolute inset-0 m-0 h-full w-8"
          min={-view.max_gain_db}
          max={view.max_gain_db}
          step={view.gain_step_db}
          value={band.gain_db}
          aria-label={label}
          aria-valuetext={`${format(band.gain_db)} dB`}
          aria-orientation="vertical"
          onChange={(e) => onDrag(Number(e.target.value))}
        />
      </div>
      <span className="text-[11px] text-muted">{hertz(band.frequency)}</span>
    </div>
  );
}

function SavedCurves({ view, t, act }: { view: View; t: Strings; act: (a: Action) => void }) {
  const [selected, setSelected] = useState<string | null>(null);
  /** The name being typed: for a new curve, or for the selected one. */
  const [naming, setNaming] = useState<"new" | "rename" | null>(null);
  const [draft, setDraft] = useState("");
  const chosen = selected && view.saved_curves.includes(selected) ? selected : null;

  const start = (kind: "new" | "rename") => {
    setNaming(kind);
    setDraft(kind === "rename" ? (chosen ?? "") : "");
  };

  return (
    <>
      <div className="flex flex-wrap items-center gap-1.5">
        {view.saved_curves.map((name) => (
          <Button
            key={name}
            variant="chip"
            aria-pressed={name === chosen}
            onClick={() => {
              setSelected(name);
              act({ type: "apply_curve", name });
            }}
          >
            {name}
          </Button>
        ))}
        <Button variant="quiet" onClick={() => start("new")}>
          + {t.save}
        </Button>
        <span className="flex-1" />
        <Button
          variant="quiet"
          onClick={() => {
            setSelected(null);
            act({ type: "reset_eq" });
          }}
        >
          {t.reset}
        </Button>
      </div>
      {naming && (
        <form
          className="flex gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            const name = draft.trim();
            if (!name) return;
            if (naming === "rename" && chosen) {
              act({ type: "rename_curve", name: chosen, new_name: name });
              // A taken name is refused: keep the selection, so Delete cannot hit the other curve.
              if (!view.saved_curves.includes(name)) setSelected(name);
            } else act({ type: "save_curve", name });
            setNaming(null);
          }}
        >
          <input
            autoFocus
            aria-label={t.curve_name}
            placeholder={t.curve_name}
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
            onKeyDown={(e) => e.key === "Escape" && setNaming(null)}
            className="min-h-9 min-w-0 flex-1 rounded-lg bg-card-2 px-3"
          />
          <Button type="submit" className="min-h-9">
            {t.save}
          </Button>
        </form>
      )}
      {chosen && !naming && (
        <div className="flex gap-4">
          <Button variant="quiet" onClick={() => start("rename")}>
            {t.rename}
          </Button>
          <Button variant="quiet" onClick={() => act({ type: "delete_curve", name: chosen })}>
            {t.delete}
          </Button>
        </div>
      )}
    </>
  );
}

export function EqPanel({ view, t, act }: { view: View; t: Strings; act: (a: Action) => void }) {
  // A dragged fader follows the pointer at once, not the Speaker's answer.
  const [dragged, setDragged] = useState<Record<number, number>>({});
  useEffect(() => setDragged({}), [view.bands]);
  const bands = view.bands.map((b, i) => ({ ...b, gain_db: dragged[i] ?? b.gain_db }));
  if (!bands.length) return null;
  return (
    <section aria-label={t.eq} className="flex shrink-0 flex-col gap-1.5">
      <div className="relative h-52">
        <svg
          viewBox={`0 0 600 ${HEIGHT}`}
          preserveAspectRatio="none"
          aria-hidden="true"
          className="absolute top-6 left-0 h-[150px] w-full"
        >
          <path
            d={curve(
              bands.map((b) => b.gain_db),
              view.max_gain_db,
            )}
            fill="none"
            strokeWidth="2"
            vectorEffect="non-scaling-stroke"
            className="stroke-accent"
          />
        </svg>
        <div className="relative grid h-full" style={{ gridTemplateColumns: `repeat(${bands.length}, minmax(0, 1fr))` }}>
          {bands.map((band, i) => (
            <Fader
              key={band.frequency}
              band={band}
              view={view}
              dragging={i in dragged}
              onDrag={(gain_db) => {
                setDragged((d) => ({ ...d, [i]: gain_db }));
                act({ type: "set_band_gain", index: i, gain_db });
              }}
            />
          ))}
        </div>
      </div>
      <SavedCurves view={view} t={t} act={act} />
    </section>
  );
}
