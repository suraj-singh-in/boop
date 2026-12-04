import { NavLink } from "react-router";
import type { LucideIcon } from "lucide-react";
import { Boxes, History, House, NotebookPen, Settings, ShieldCheck } from "lucide-react";
import { Logo } from "@/components/Logo";
import { useQuery } from "@tanstack/react-query";
import { SETTINGS_QUERY_KEY, SPEECH_PROVIDERS_KEY } from "@/app/queryKeys";
import { Badge } from "@/components/ui/Badge";
import { keyDisplayName } from "@/components/ui/hotkeyFormat";
import { getSettings, listSpeechProviders } from "@/lib/ipc/commands";

interface NavItem {
  to: string;
  label: string;
  icon: LucideIcon;
  /** Match child routes too (e.g. /history/:id highlights History). */
  end?: boolean;
}

const MAIN_NAV: NavItem[] = [
  { to: "/", label: "Home", icon: House, end: true },
  { to: "/history", label: "History", icon: History },
  { to: "/notes", label: "Notes", icon: NotebookPen },
  { to: "/models", label: "Models", icon: Boxes },
];

const linkClass = ({ isActive }: { isActive: boolean }) =>
  `flex h-9 items-center gap-2.5 rounded-nav px-3 text-sm transition-colors ${
    isActive
      ? "bg-selected font-medium text-text"
      : "text-text-secondary hover:bg-selected/60 hover:text-text"
  }`;

function Item({ item }: { item: NavItem }) {
  const Icon = item.icon;
  return (
    <li>
      <NavLink to={item.to} end={item.end} className={linkClass}>
        <Icon aria-hidden="true" className="h-4 w-4 text-icon" />
        {item.label}
      </NavLink>
    </li>
  );
}

/** Left navigation (S6 layout): logo, main pages, settings at the bottom. */
export function Sidebar() {
  const settings = useQuery({ queryKey: SETTINGS_QUERY_KEY, queryFn: getSettings });
  const providers = useQuery({ queryKey: SPEECH_PROVIDERS_KEY, queryFn: listSpeechProviders });
  const localOnly = settings.data?.localOnly ?? false;
  const active = providers.data?.find((p) => p.isActive);
  const hotkey = settings.data?.hotkeys.dictate.split("+").map(keyDisplayName).join(" + ");
  return (
    <nav aria-label="Main" className="flex h-full w-56 shrink-0 flex-col gap-6 bg-sidebar p-4">
      <div className="px-2 pt-1">
        <Logo />
      </div>
      <ul className="flex flex-col gap-1">
        {MAIN_NAV.map((item) => (
          <Item key={item.to} item={item} />
        ))}
      </ul>
      <div className="mt-auto flex flex-col gap-3">
        {active && (
          <div className="px-3" data-testid="provider-chip">
            {active.location === "cloud" ? (
              <Badge variant="cloud" provider={active.displayName} />
            ) : (
              <span className="flex items-center gap-1.5 text-xs text-text-secondary">
                <Badge variant="local" />
                Whisper
              </span>
            )}
          </div>
        )}
        {hotkey && (
          <p className="px-3 text-xs text-text-muted">
            {settings.data?.hotkeys.mode === "toggle" ? "Press" : "Hold"} {hotkey} to dictate
          </p>
        )}
        {localOnly && (
          <p className="flex items-center gap-2 px-3 text-xs text-text-muted">
            <ShieldCheck aria-hidden="true" className="h-4 w-4 text-success" />
            Local-only mode
          </p>
        )}
        <ul>
          <Item item={{ to: "/settings", label: "Settings", icon: Settings }} />
        </ul>
      </div>
    </nav>
  );
}
