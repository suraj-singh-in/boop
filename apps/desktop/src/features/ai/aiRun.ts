import type { DottedKey, TFunction } from "@/i18n";
import type { AiCompleted } from "@/lib/ipc/generated/AiCompleted";
import type { AiDelta } from "@/lib/ipc/generated/AiDelta";
import type { AiFailed } from "@/lib/ipc/generated/AiFailed";
import type { SayAIError } from "@/lib/ipc/generated/SayAIError";
import type { TextAction } from "@/lib/ipc/generated/TextAction";

/** Output of one request as events arrive (deltas may come before the id is known). */
export interface RunState {
  text: string;
  done: boolean;
  resultId?: string;
  error?: SayAIError;
}

export type RunEvent =
  | { type: "delta"; ev: AiDelta }
  | { type: "completed"; ev: AiCompleted }
  | { type: "failed"; ev: AiFailed };

export type RunMap = Record<string, RunState>;

const EMPTY: RunState = { text: "", done: false };

/** Pure: folds one backend event into the per-request map. */
export function applyRunEvent(map: RunMap, e: RunEvent): RunMap {
  const id = e.ev.requestId;
  const cur = map[id] ?? EMPTY;
  if (cur.done) return map; // nothing after the final event
  switch (e.type) {
    case "delta":
      return { ...map, [id]: { ...cur, text: cur.text + e.ev.text } };
    case "completed":
      return {
        ...map,
        [id]: { text: e.ev.text || cur.text, done: true, resultId: e.ev.resultId },
      };
    case "failed":
      return { ...map, [id]: { ...cur, done: true, error: e.ev.error } };
  }
}

export interface ActionChip {
  action: TextAction;
  labelKey: DottedKey;
  /** Rewrite and Custom ask for an instruction first. */
  needsInstructions: boolean;
  placeholderKey?: DottedKey;
}

/** UI_SPEC §8 action chips, in order. */
export const ACTIONS: ActionChip[] = [
  { action: "cleanup", labelKey: "ai.cleanup", needsInstructions: false },
  { action: "summarize", labelKey: "ai.summarize", needsInstructions: false },
  { action: "extract_actions", labelKey: "ai.actionItems", needsInstructions: false },
  {
    action: "rewrite",
    labelKey: "ai.rewrite",
    needsInstructions: true,
    placeholderKey: "ai.rewritePlaceholder",
  },
  { action: "outline", labelKey: "ai.outline", needsInstructions: false },
  {
    action: "custom",
    labelKey: "ai.custom",
    needsInstructions: true,
    placeholderKey: "ai.customPlaceholder",
  },
];

export function actionLabel(a: TextAction, t: TFunction): string {
  const chip = ACTIONS.find((c) => c.action === a);
  if (a === "command") return t("ai.command");
  return (chip ? t(chip.labelKey) : a).replace("…", "");
}
