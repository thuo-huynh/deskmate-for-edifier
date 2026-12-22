import type { Setting } from "../bridge";
import { Button } from "./ui/button";

/** One-of-many as pills; the value the Speaker has (or was asked for) is filled. */
export function Pills({
  label,
  options,
  selected,
  onPick,
}: {
  label: string;
  options: { id: number | string; label: string }[];
  selected: number | string | null;
  onPick: (id: number) => void;
}) {
  return (
    <div role="group" aria-label={label} className="flex flex-wrap justify-center gap-1">
      {options.map((o) => (
        <Button key={o.id} variant="pill" aria-pressed={o.id === selected} onClick={() => onPick(o.id as number)}>
          {o.label}
        </Button>
      ))}
    </div>
  );
}

export const pending = (...settings: (Setting<unknown> | null | { pending: boolean })[]) =>
  settings.some((s) => s?.pending);
