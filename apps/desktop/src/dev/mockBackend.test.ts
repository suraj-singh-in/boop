import { invoke } from "@tauri-apps/api/core";
import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { installMockBackend } from "./mockBackend";

interface Note {
  id: string;
  title: string;
  bodyMarkdown: string;
}

describe("dev mock backend", () => {
  beforeEach(() => installMockBackend());
  afterEach(() => clearMocks());

  it("new notes are empty and each note opens its own content", async () => {
    const created = await invoke<Note>("create_note");
    expect(created.title).toBe("Untitled note");
    const opened = await invoke<Note>("get_note", { id: created.id });
    expect(opened.id).toBe(created.id);
    expect(opened.bodyMarkdown).toBe("");
    expect((await invoke<Note>("get_note", { id: "n2" })).title).toBe("Book ideas");
    expect((await invoke<Note>("get_note", { id: "n1" })).title).toBe("Standup 4 Dec");
  });

  it("saving and selecting an AI provider changes what the list returns", async () => {
    await invoke("save_ai_provider", {
      input: { id: "ollama", cleanupModel: "gemma3:4b", generalModel: "gemma3:4b" },
    });
    await invoke("select_ai_provider", { id: "ollama" });
    const list =
      await invoke<{ id: string; cleanupModel: string; generalModel: string; isActive: boolean }[]>(
        "list_ai_providers",
      );
    expect(list.find((p) => p.id === "ollama")).toMatchObject({
      cleanupModel: "gemma3:4b",
      generalModel: "gemma3:4b",
      isActive: true,
    });
  });
});
