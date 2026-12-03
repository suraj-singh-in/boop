import { describe, expect, it } from "vitest";
import { SayAIErrorException, toSayAIError } from "@/lib/ipc/errors";
import type { SayAIError } from "@/lib/ipc/generated/SayAIError";

const sample: SayAIError = {
  code: "CAPTURE_TOO_SHORT",
  message: "too short",
  retryable: true,
  details: {},
};

describe("SayAIErrorException", () => {
  it("exposes error, code, retryable and message", () => {
    const ex = new SayAIErrorException(sample);
    expect(ex).toBeInstanceOf(Error);
    expect(ex.name).toBe("SayAIErrorException");
    expect(ex.message).toBe("too short");
    expect(ex.code).toBe("CAPTURE_TOO_SHORT");
    expect(ex.retryable).toBe(true);
    expect(ex.error).toBe(sample);
  });
});

describe("toSayAIError", () => {
  it("returns SayAIError-like values unchanged", () => {
    expect(toSayAIError(sample)).toBe(sample);
  });

  it("wraps strings as INTERNAL", () => {
    expect(toSayAIError("boom")).toEqual({
      code: "INTERNAL",
      message: "boom",
      retryable: false,
      details: {},
    });
  });

  it("uses the message of Error instances", () => {
    const e = toSayAIError(new Error("bad"));
    expect(e.code).toBe("INTERNAL");
    expect(e.message).toBe("bad");
  });

  it("handles null and undefined", () => {
    expect(toSayAIError(null).message).toBe("Unexpected error");
    expect(toSayAIError(undefined).code).toBe("INTERNAL");
  });

  it("rejects partial objects", () => {
    expect(toSayAIError({ code: "DB_ERROR" }).code).toBe("INTERNAL");
    expect(toSayAIError({ code: 1, message: "x" }).code).toBe("INTERNAL");
  });
});
