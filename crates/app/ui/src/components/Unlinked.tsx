import type { Action, View } from "../bridge";
import type { Strings } from "../strings";
import { Button } from "./ui/button";

/** Every state without a Speaker Link: a drawing, what happened, and at most one button. */
export function Unlinked({ view, t, act }: { view: View; t: Strings; act: (a: Action) => void }) {
  const [title, body, button] = {
    searching: [t.search_title, t.search_body, ""],
    not_found: [t.not_found_title, t.not_found_body, t.retry],
    reconnecting: [`${t.reconnecting}…`, `${t.reconnect_body}\n\n${t.not_found_body}`, ""],
    released: [t.released, t.released_body, t.take_back],
    linked: ["", "", ""],
  }[view.link];
  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-4 px-3 text-center">
      <svg width="120" height="77" viewBox="0 0 150 96" fill="none" stroke="currentColor" strokeWidth="3" aria-hidden="true" className="text-muted">
        <rect x="14" y="8" width="52" height="80" rx="9" />
        <circle cx="40" cy="28" r="8" />
        <circle cx="40" cy="62" r="17" />
        <circle cx="40" cy="62" r="6" />
        <rect x="84" y="8" width="52" height="80" rx="9" />
        <circle cx="110" cy="28" r="8" />
        <circle cx="110" cy="62" r="17" />
        <circle cx="110" cy="62" r="6" />
      </svg>
      <h1 className="text-2xl font-extrabold">{title}</h1>
      <p className="leading-relaxed whitespace-pre-line text-muted">{body}</p>
      {button && (
        // Searching again and taking back are the same thing to the core.
        <Button variant="primary" onClick={() => act({ type: "take_back" })}>
          {button}
        </Button>
      )}
    </div>
  );
}
