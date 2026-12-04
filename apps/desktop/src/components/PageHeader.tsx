import type { ReactNode } from "react";

export interface PageHeaderProps {
  title: string;
  /** One line under the title. */
  description?: string;
  /** Right-aligned controls (buttons, stat chips). */
  actions?: ReactNode;
}

/** Page title row used by every main-window route. */
export function PageHeader({ title, description, actions }: PageHeaderProps) {
  return (
    <header className="mb-6 flex flex-wrap items-start justify-between gap-4">
      <div className="min-w-0">
        <h1 className="text-xl font-semibold text-text">{title}</h1>
        {description && <p className="mt-1 text-sm text-text-muted">{description}</p>}
      </div>
      {actions && <div className="flex items-center gap-2">{actions}</div>}
    </header>
  );
}
