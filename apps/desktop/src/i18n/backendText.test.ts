import { describe, expect, it } from "vitest";
import { backendText } from "./backendText";

// One example of every English sentence the Rust side builds (recommend.rs, ollama.rs).
const SAMPLES = [
  "Supports English and 98 other languages",
  "Optimised for English",
  "Fits comfortably in your 16 GB of RAM",
  "Your NVIDIA GeForce RTX 3050 Laptop GPU (4 GB) can run it with Vulkan",
  "Measured about 0.08x real time on this computer",
  "Runs on your processor, faster and more accurate than Whisper base or small",
  "Needs about 1.6 GB of free disk space; only 900 MB is free.",
  "Free disk space could not be detected.",
  "Needs about 3 GB of working memory; this computer has 4 GB of RAM.",
  "Needs about 3 GB of memory, more than the roughly 2.4 GB that can be used comfortably.",
  "RAM could not be detected — memory fit is not verified.",
  "Total memory (RAM) could not be detected — memory fit is not verified.",
  "Available memory could not be detected — estimate uses total RAM only.",
  "Needs about 6 GB of GPU memory but Intel UHD Graphics has 2 GB — it will run on CPU.",
  "GPU memory could not be detected — estimate assumes CPU.",
  "GPU memory for AMD Radeon Graphics could not be detected — estimate assumes CPU.",
  "Will run on CPU and may be slow.",
  "Not available for windows-aarch64.",
  "Does not support English.",
  "It does not support 'hi'.",
  "English-only model; it cannot transcribe 'hi'.",
  "Your computer may be slow with local models. You can use an online provider instead.",
  "Your PC has plenty of memory and a strong graphics card, so a larger model will run quickly.",
  "Good quality for summaries and clean-up, and your graphics card can run it.",
  "A compact model that runs well on the processor alone.",
  "A very small model that fits comfortably in this PC's memory.",
];

describe("backend sentences in Hindi", () => {
  it.each(SAMPLES)("translates: %s", (en) => {
    const hi = backendText(en, "hi");
    expect(hi).not.toBe(en);
    expect(hi).toMatch(/[ऀ-ॿ]/); // Devanagari
  });

  it("keeps the values from the English sentence", () => {
    expect(backendText("Fits comfortably in your 16 GB of RAM", "hi")).toContain("16 GB");
    expect(
      backendText("Your NVIDIA GeForce RTX 3050 Laptop GPU (4 GB) can run it with Vulkan", "hi"),
    ).toBe("आपका NVIDIA GeForce RTX 3050 Laptop GPU (4 GB) इसे Vulkan से चला सकता है");
  });

  it("leaves English alone, and unknown sentences unchanged", () => {
    const en = "Fits comfortably in your 16 GB of RAM";
    expect(backendText(en, "en")).toBe(en);
    expect(backendText("Something new from Rust.", "hi")).toBe("Something new from Rust.");
  });
});
