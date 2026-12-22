import { useEffect, useState } from "react";
import type { View } from "../bridge";
import type { Strings } from "../strings";
import { Button } from "./ui/button";

/** An Unknown Speaker: what was read, and no controls (ADR 0005). */
export function Unknown({ view, t }: { view: View; t: Strings }) {
  const [copied, setCopied] = useState(false);
  useEffect(() => setCopied(false), [view.report]);
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4">
      <p className="leading-normal text-muted">{t.unknown_body}</p>
      <pre className="min-h-0 flex-1 overflow-auto rounded-lg bg-card-2 p-3 text-xs break-all whitespace-pre-wrap select-text">
        {view.report}
      </pre>
      <Button
        variant="primary"
        onClick={() => void navigator.clipboard.writeText(view.report ?? "").then(() => setCopied(true))}
      >
        {copied ? t.copied : t.copy}
      </Button>
    </div>
  );
}
