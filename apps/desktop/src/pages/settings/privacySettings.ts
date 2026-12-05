import type { TFunction } from "@/i18n";
import { translate } from "@/i18n";
import type { HistoryRetention } from "@/lib/ipc/generated/HistoryRetention";

const RETENTION = [
  { value: "forever", key: "settings.options.retentionForever" },
  { value: "30d", key: "settings.options.retention30d" },
  { value: "7d", key: "settings.options.retention7d" },
  { value: "none", key: "settings.options.retentionNone" },
] as const satisfies ReadonlyArray<{ value: HistoryRetention; key: string }>;

/** History retention choices, labelled for the current language. */
export function retentionOptions(t: TFunction): Array<{ value: HistoryRetention; label: string }> {
  return RETENTION.map((o) => ({ value: o.value, label: t(o.key) }));
}

/** English labels (tests and non-React callers). */
export const RETENTION_OPTIONS = retentionOptions((key, vars) => translate("en", key, vars));
