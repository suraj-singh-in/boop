import type { ReactNode } from "react";
import { Cloud, CircleAlert, CircleCheck, HardDrive, Info, TriangleAlert } from "lucide-react";
import { useT } from "@/i18n";
import { cx } from "./cx";

export type BadgeProps =
  | { variant: "local"; className?: string }
  | { variant: "cloud"; provider: string; className?: string }
  | {
      variant: "success" | "warning" | "danger" | "neutral";
      children: ReactNode;
      className?: string;
    };

const BASE =
  "inline-flex items-center gap-1 rounded-pill border px-2 py-0.5 text-xs font-medium whitespace-nowrap";

const STATUS = {
  success: { Icon: CircleCheck, tone: "border-success text-success" },
  warning: { Icon: TriangleAlert, tone: "border-warning text-warning" },
  danger: { Icon: CircleAlert, tone: "border-danger text-danger" },
  neutral: { Icon: Info, tone: "border-border text-text-secondary" },
} as const;

/** Provider/status pill. Always carries an icon and text, never colour alone (UI_SPEC §6). */
export function Badge(props: BadgeProps) {
  const t = useT();
  if (props.variant === "local") {
    return (
      <span
        data-variant="local"
        className={cx(BASE, "border-border bg-surface-muted text-text-secondary", props.className)}
      >
        <HardDrive aria-hidden="true" className="h-3 w-3" />
        {t("badge.local")}
      </span>
    );
  }
  if (props.variant === "cloud") {
    return (
      <span data-variant="cloud" className={cx(BASE, "border-cloud text-cloud", props.className)}>
        <Cloud aria-hidden="true" className="h-3 w-3" />
        {t("badge.cloud", { provider: props.provider })}
      </span>
    );
  }
  const { Icon, tone } = STATUS[props.variant];
  return (
    <span data-variant={props.variant} className={cx(BASE, tone, props.className)}>
      <Icon aria-hidden="true" className="h-3 w-3" />
      {props.children}
    </span>
  );
}
