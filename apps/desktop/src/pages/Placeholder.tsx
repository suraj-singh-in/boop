import { PageHeader } from "@/components/PageHeader";

/** Stand-in for screens built in later tasks (T-065…T-077). */
export function Placeholder({ title, description }: { title: string; description: string }) {
  return (
    <>
      <PageHeader title={title} description={description} />
      <div className="rounded-card border border-dashed border-border p-6 text-sm text-text-muted">
        This screen is coming soon.
      </div>
    </>
  );
}
