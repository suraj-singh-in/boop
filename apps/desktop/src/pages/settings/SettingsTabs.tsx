import { NavLink } from "react-router";
import { cx } from "@/components/ui/cx";

const TABS = [
  { to: "/settings/general", label: "General" },
  { to: "/settings/audio", label: "Audio" },
  { to: "/settings/speech", label: "Speech" },
  { to: "/settings/ai", label: "AI" },
  { to: "/settings/privacy", label: "Privacy" },
] as const;

/** Settings section tabs (underlined active tab, UI_SPEC §3). */
export function SettingsTabs() {
  return (
    <nav aria-label="Settings" className="mb-6 flex gap-4 border-b border-border">
      {TABS.map((t) => (
        <NavLink
          key={t.to}
          to={t.to}
          className={({ isActive }) =>
            cx(
              "-mb-px border-b-2 px-1 pb-2 text-sm focus-visible:outline-2 focus-visible:outline-primary",
              isActive
                ? "border-primary font-medium text-text"
                : "border-transparent text-text-secondary hover:text-text",
            )
          }
        >
          {t.label}
        </NavLink>
      ))}
    </nav>
  );
}
