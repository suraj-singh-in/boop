import type { HistoryRetention } from "@/lib/ipc/generated/HistoryRetention";

export const RETENTION_OPTIONS: Array<{ value: HistoryRetention; label: string }> = [
  { value: "forever", label: "Keep until I delete it" },
  { value: "30d", label: "30 days" },
  { value: "7d", label: "7 days" },
  { value: "none", label: "Don't keep dictations" },
];
