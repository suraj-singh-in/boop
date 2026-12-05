import { NavLink } from "react-router";
import { cx } from "@/components/ui/cx";
import { useT } from "@/i18n";

const TABS = [
  { to: "/settings/general", label: "settings.tabs.general" },
  { to: "/settings/audio", label: "settings.tabs.audio" },
  { to: "/settings/speech", label: "settings.tabs.speech" },
  { to: "/settings/ai", label: "settings.tabs.ai" },
  { to: "/settings/privacy", label: "settings.tabs.privacy" },
] as const;

/** Settings section tabs (underlined active tab, UI_SPEC §3). */
export function SettingsTabs() {
  const t = useT();
  return (
    <nav aria-label={t("nav.settings")} className="mb-6 flex gap-4 border-b border-border">
      {TABS.map((tab) => (
        <NavLink
          key={tab.to}
          to={tab.to}
          className={({ isActive }) =>
            cx(
              "-mb-px border-b-2 px-1 pb-2 text-sm focus-visible:outline-2 focus-visible:outline-primary",
              isActive
                ? "border-primary font-medium text-text"
                : "border-transparent text-text-secondary hover:text-text",
            )
          }
        >
          {t(tab.label)}
        </NavLink>
      ))}
    </nav>
  );
}
