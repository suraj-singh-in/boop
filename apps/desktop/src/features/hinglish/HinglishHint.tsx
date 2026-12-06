import { useAppStore } from "@/app/store";
import { useT } from "@/i18n";
import { useHinglishState } from "./hinglish";

/** Small note under the language row: Hinglish is chosen but its model is not installed. */
export function HinglishHint() {
  const t = useT();
  const { missing } = useHinglishState();
  const open = useAppStore((s) => s.setHinglishOfferOpen);
  if (!missing) return null;
  return (
    <p className="pb-2 text-sm text-text-muted">
      {t("hinglish.hint")}{" "}
      <button
        type="button"
        className="font-medium text-accent underline underline-offset-2"
        onClick={() => open(true)}
      >
        {t("hinglish.hintAction")}
      </button>
    </p>
  );
}
