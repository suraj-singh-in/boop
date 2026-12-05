import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { SayAIErrorException, errorMessage } from "@/lib/ipc/errors";
import type { ErrorCode } from "@/lib/ipc/generated/ErrorCode";
import { copyFor, ERROR_COPY, fixFor, shortFor } from "./errors";

/** Codes as generated from the Rust enum, read from the binding file itself. */
function generatedCodes(): string[] {
  const src = readFileSync(resolve(__dirname, "ipc/generated/ErrorCode.ts"), "utf8");
  return [...src.matchAll(/"([A-Z_]+)"/g)].map((m) => m[1] as string);
}

const err = (code: ErrorCode, message = "backend text") => ({
  code,
  message,
  retryable: false,
  details: {},
});

describe("ERROR_COPY", () => {
  it("has an entry for every generated ErrorCode and nothing else", () => {
    const codes = generatedCodes();
    expect(codes.length).toBeGreaterThan(30);
    expect(Object.keys(ERROR_COPY).sort()).toEqual([...codes].sort());
  });

  it("every entry has short pill text and a full sentence", () => {
    for (const [code, c] of Object.entries(ERROR_COPY)) {
      expect(c.short.length, code).toBeGreaterThan(0);
      expect(c.short.length, `${code} short text fits the pill`).toBeLessThanOrEqual(30);
      expect(c.text, code).toMatch(/[.!]$/);
    }
  });

  it("fix links point at real screens", () => {
    const routes = [
      "/models",
      "/settings/audio",
      "/settings/speech",
      "/settings/privacy",
      "/settings/ai",
    ];
    for (const c of Object.values(ERROR_COPY)) {
      if (c.fix) expect(routes).toContain(c.fix.to);
    }
  });
});

describe("copyFor / shortFor / fixFor", () => {
  it("technical messages are replaced by the table text", () => {
    expect(copyFor(err("DB_ERROR", "could not commit note: SQLITE_BUSY"))).toBe(
      ERROR_COPY.DB_ERROR.text,
    );
  });

  it("messages written for people are kept", () => {
    expect(copyFor(err("INSUFFICIENT_DISK_SPACE", "Needs 2 GB, D: has 1 GB free."))).toBe(
      "Needs 2 GB, D: has 1 GB free.",
    );
    expect(copyFor(err("INSUFFICIENT_DISK_SPACE", "  "))).toBe(
      ERROR_COPY.INSUFFICIENT_DISK_SPACE.text,
    );
  });

  it("short text and fix", () => {
    expect(shortFor(err("INPUT_DEVICE_UNAVAILABLE"))).toBe("Microphone disconnected");
    expect(fixFor(err("MODEL_NOT_INSTALLED"))).toEqual({ label: "Open Models", to: "/models" });
    expect(fixFor(err("INTERNAL"))).toBeUndefined();
  });

  it("errorMessage uses the table for command errors, the message otherwise", () => {
    expect(errorMessage(new SayAIErrorException(err("CLOUD_PROVIDER_AUTH_FAILED", "401")))).toBe(
      ERROR_COPY.CLOUD_PROVIDER_AUTH_FAILED.text,
    );
    expect(errorMessage(new Error("plain"))).toBe("plain");
    expect(errorMessage("weird")).toBe("Something went wrong.");
  });
});

describe("voice-control errors on the capture pill", () => {
  it("shows the reason (which app wasn't found) instead of a generic title", async () => {
    const { shortFor } = await import("./errors");
    const err = {
      code: "VOICE_COMMAND_FAILED" as ErrorCode,
      message: 'No app called "Claude" was found.',
      retryable: false,
      details: {},
    };
    expect(shortFor(err)).toBe('No app called "Claude" was found.');
    // Other codes keep their short title.
    expect(shortFor({ ...err, code: "SETTINGS_INVALID" as ErrorCode })).toBe("Setting not saved");
  });
});
