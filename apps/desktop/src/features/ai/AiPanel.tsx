import { useEffect, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  ChevronDown,
  ChevronRight,
  Copy,
  FilePlus2,
  Replace,
  Sparkles,
  Square,
  X,
} from "lucide-react";
import { Link } from "react-router";
import { AI_PROVIDERS_KEY } from "@/app/queryKeys";
import { toast } from "@/components/toast/toastStore";
import { Markdown } from "@/components/Markdown";
import { Badge } from "@/components/ui/Badge";
import { Button } from "@/components/ui/Button";
import { cx } from "@/components/ui/cx";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { Skeleton } from "@/components/ui/Skeleton";
import { copyFor, fixFor } from "@/lib/errors";
import { formatRelativeDate } from "@/lib/format/date";
import { listAiProviders, listAiResults } from "@/lib/ipc/commands";
import { errorMessage } from "@/lib/ipc/errors";
import type { SayAIError } from "@/lib/ipc/generated/SayAIError";
import { ACTIONS, actionLabel, type ActionChip } from "./aiRun";
import { useAiAction } from "./useAiAction";

export interface AiPanelProps {
  sourceType: "transcript" | "note";
  sourceId: string;
  /** The text the actions work on. */
  text: string;
  /** Notes: put the result into the typed notes. */
  onInsert?: (output: string) => void;
  /** Transcripts: replace the edited text (after a side-by-side preview). */
  onReplace?: (output: string) => void;
  className?: string;
}

function ErrorLine({ error }: { error: SayAIError }) {
  const fix = fixFor(error);
  return (
    <p role="alert" className="text-sm text-danger">
      {copyFor(error)}{" "}
      {fix && (
        <Link to={fix.to} className="underline">
          {fix.label}
        </Link>
      )}
    </p>
  );
}

/** UI_SPEC §8: action chips, provider choice, streamed output, actions, history. */
export function AiPanel({
  sourceType,
  sourceId,
  text,
  onInsert,
  onReplace,
  className,
}: AiPanelProps) {
  const queryClient = useQueryClient();
  const providers = useQuery({ queryKey: AI_PROVIDERS_KEY, queryFn: listAiProviders });
  const results = useQuery({
    queryKey: ["ai-results", sourceType, sourceId],
    queryFn: () => listAiResults(sourceType, sourceId),
  });
  const ai = useAiAction();

  const [picked, setPicked] = useState<string | null>(null);
  const [asking, setAsking] = useState<ActionChip | null>(null);
  const [instructions, setInstructions] = useState("");
  const [preview, setPreview] = useState(false);
  const [openResult, setOpenResult] = useState<string | null>(null);

  const providerId =
    picked ?? providers.data?.find((p) => p.isActive)?.id ?? providers.data?.[0]?.id ?? "";
  const provider = providers.data?.find((p) => p.id === providerId);
  const out = ai.current;
  const done = out?.done && !out.error;
  const empty = text.trim() === "";

  // A saved result appears in the list below.
  const savedId = out?.resultId;
  useEffect(() => {
    if (savedId)
      void queryClient.invalidateQueries({ queryKey: ["ai-results", sourceType, sourceId] });
  }, [savedId, queryClient, sourceType, sourceId]);

  const start = (chip: ActionChip, instr?: string) => {
    setAsking(null);
    ai.run({
      providerId,
      action: chip.action,
      text,
      ...(instr ? { instructions: instr } : {}),
      sourceType,
      sourceId,
    });
  };

  const copy = async (value: string) => {
    try {
      await navigator.clipboard.writeText(value);
      toast.success("Copied.");
    } catch (e) {
      toast.error(`Couldn't copy: ${errorMessage(e)}`);
    }
  };

  return (
    <section
      aria-label="AI"
      className={cx("flex flex-col gap-3 rounded-card border border-border p-4", className)}
    >
      <div className="flex items-end justify-between gap-3">
        <h2 className="flex items-center gap-2 font-medium text-text">
          <Sparkles aria-hidden="true" className="h-4 w-4 text-icon" />
          AI
        </h2>
        {providers.isPending ? (
          <Skeleton width={160} height={32} />
        ) : providers.data && providers.data.length > 0 ? (
          <div className="flex items-end gap-2">
            <Select
              label="AI provider"
              hideLabel
              value={providerId}
              onChange={(e) => setPicked(e.target.value)}
              options={providers.data.map((p) => ({ value: p.id, label: p.displayName }))}
            />
            {provider &&
              (provider.location === "cloud" ? (
                <Badge variant="cloud" provider={provider.displayName} />
              ) : (
                <Badge variant="local" />
              ))}
          </div>
        ) : (
          <Link to="/settings/ai" className="text-sm text-primary underline">
            Set up AI
          </Link>
        )}
      </div>

      <div role="group" aria-label="Actions" className="flex flex-wrap gap-2">
        {ACTIONS.map((c) => (
          <Button
            key={c.action}
            variant="secondary"
            size="sm"
            disabled={empty || ai.running || !providerId}
            onClick={() => {
              if (c.needsInstructions) {
                setInstructions("");
                setAsking(c);
              } else start(c);
            }}
          >
            {c.label}
          </Button>
        ))}
      </div>
      {empty && (
        <p className="text-sm text-text-muted">
          There is no text yet. Record or type something first.
        </p>
      )}

      {asking && (
        <form
          className="flex items-end gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            if (instructions.trim()) start(asking, instructions.trim());
          }}
        >
          <Input
            label={asking.action === "rewrite" ? "How should it be rewritten?" : "Your instruction"}
            placeholder={asking.placeholder}
            value={instructions}
            onChange={(e) => setInstructions(e.target.value)}
            wrapperClassName="flex-1"
            autoFocus
          />
          <Button type="submit" size="sm" disabled={!instructions.trim()}>
            Run
          </Button>
          <Button type="button" variant="ghost" size="sm" onClick={() => setAsking(null)}>
            Cancel
          </Button>
        </form>
      )}

      {ai.startError && <ErrorLine error={ai.startError} />}

      {out && (
        <div className="flex flex-col gap-2">
          <div
            aria-live="polite"
            aria-busy={ai.running || undefined}
            data-testid="ai-output"
            className="max-h-80 overflow-y-auto rounded-nav border border-border bg-surface-muted p-3"
          >
            {out.text ? (
              <Markdown text={out.text} />
            ) : (
              <p className="text-sm text-text-muted">Working…</p>
            )}
          </div>
          {out.error && <ErrorLine error={out.error} />}
          <div className="flex flex-wrap gap-2">
            {ai.running && (
              <Button
                variant="secondary"
                size="sm"
                icon={<Square className="h-4 w-4" />}
                onClick={ai.cancel}
              >
                Stop
              </Button>
            )}
            {done && (
              <>
                <Button
                  variant="secondary"
                  size="sm"
                  icon={<Copy className="h-4 w-4" />}
                  onClick={() => void copy(out.text)}
                >
                  Copy
                </Button>
                {onInsert && (
                  <Button
                    variant="secondary"
                    size="sm"
                    icon={<FilePlus2 className="h-4 w-4" />}
                    onClick={() => {
                      onInsert(out.text);
                      toast.success("Added to your notes.");
                    }}
                  >
                    Insert into note
                  </Button>
                )}
                {onReplace && (
                  <Button
                    variant="secondary"
                    size="sm"
                    icon={<Replace className="h-4 w-4" />}
                    onClick={() => setPreview(true)}
                  >
                    Replace edited text
                  </Button>
                )}
              </>
            )}
            {out.done && (
              <Button variant="ghost" size="sm" icon={<X className="h-4 w-4" />} onClick={ai.reset}>
                Discard
              </Button>
            )}
          </div>
        </div>
      )}

      {results.data && results.data.length > 0 && (
        <div>
          <h3 className="mb-1 text-xs font-medium uppercase tracking-wide text-text-muted">
            Earlier results
          </h3>
          <ul className="flex flex-col divide-y divide-border rounded-nav border border-border">
            {results.data.map((r) => {
              const open = openResult === r.id;
              return (
                <li key={r.id}>
                  <button
                    type="button"
                    aria-expanded={open}
                    onClick={() => setOpenResult(open ? null : r.id)}
                    className="flex w-full items-center gap-2 px-3 py-2 text-left text-sm hover:bg-surface-muted"
                  >
                    {open ? (
                      <ChevronDown aria-hidden="true" className="h-4 w-4" />
                    ) : (
                      <ChevronRight aria-hidden="true" className="h-4 w-4" />
                    )}
                    <span className="font-medium text-text">{actionLabel(r.action)}</span>
                    <span className="text-text-muted">
                      {r.modelId} · {formatRelativeDate(r.createdAt, new Date())}
                    </span>
                  </button>
                  {open && (
                    <div className="flex flex-col gap-2 px-3 pb-3">
                      <Markdown text={r.outputText} />
                      <div className="flex gap-2">
                        <Button variant="ghost" size="sm" onClick={() => void copy(r.outputText)}>
                          Copy
                        </Button>
                        {onInsert && (
                          <Button variant="ghost" size="sm" onClick={() => onInsert(r.outputText)}>
                            Insert into note
                          </Button>
                        )}
                      </div>
                    </div>
                  )}
                </li>
              );
            })}
          </ul>
        </div>
      )}

      {onReplace && out && done && (
        <Dialog
          open={preview}
          onOpenChange={setPreview}
          title="Replace the edited text?"
          description="Your current text is kept as the original version; you can restore it later."
          footer={
            <>
              <Button variant="ghost" onClick={() => setPreview(false)}>
                Cancel
              </Button>
              <Button
                onClick={() => {
                  onReplace(out.text);
                  setPreview(false);
                }}
              >
                Replace
              </Button>
            </>
          }
        >
          <div className="grid gap-3 sm:grid-cols-2">
            <div>
              <p className="mb-1 text-xs font-medium uppercase text-text-muted">Now</p>
              <p
                data-testid="diff-before"
                className="whitespace-pre-wrap rounded-nav bg-surface-muted p-2 text-sm"
              >
                {text}
              </p>
            </div>
            <div>
              <p className="mb-1 text-xs font-medium uppercase text-text-muted">After</p>
              <p
                data-testid="diff-after"
                className="whitespace-pre-wrap rounded-nav bg-selected p-2 text-sm"
              >
                {out.text}
              </p>
            </div>
          </div>
        </Dialog>
      )}
    </section>
  );
}
