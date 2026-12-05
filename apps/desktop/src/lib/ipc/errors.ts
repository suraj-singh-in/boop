import { useAppStore } from "@/app/store";
import { translate } from "@/i18n";
import { copyFor } from "@/lib/errors";
import type { SayAIError } from "@/lib/ipc/generated/SayAIError";

/** Throwable wrapper around the backend `SayAIError`. */
export class SayAIErrorException extends Error {
  readonly error: SayAIError;

  constructor(error: SayAIError) {
    super(error.message);
    this.name = "SayAIErrorException";
    this.error = error;
  }

  get code(): SayAIError["code"] {
    return this.error.code;
  }

  get retryable(): boolean {
    return this.error.retryable;
  }
}

function looksLikeSayAIError(e: unknown): e is SayAIError {
  if (typeof e !== "object" || e === null) return false;
  const o = e as Record<string, unknown>;
  return typeof o.code === "string" && typeof o.message === "string";
}

/** Normalise anything thrown/rejected into a `SayAIError`. */
export function toSayAIError(e: unknown): SayAIError {
  if (looksLikeSayAIError(e)) return e;
  let message = "Unexpected error";
  if (typeof e === "string" && e.length > 0) message = e;
  else if (e instanceof Error && e.message.length > 0) message = e.message;
  return { code: "INTERNAL", message, retryable: false, details: {} };
}

/** Text to show for anything thrown by a command: the error table's copy for a SayAIError
 * (lib/errors.ts), else the error's own message. */
export function errorMessage(e: unknown): string {
  if (e instanceof SayAIErrorException) return copyFor(e.error);
  return e instanceof Error && e.message.length > 0
    ? e.message
    : translate(useAppStore.getState().language, "errors.generic");
}
