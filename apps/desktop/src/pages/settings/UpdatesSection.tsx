import { useMutation } from "@tanstack/react-query";
import { RefreshCw } from "lucide-react";
import { Button } from "@/components/ui/Button";
import { useT } from "@/i18n";
import { checkForUpdate, installUpdate, type UpdateInfo } from "@/lib/ipc/commands";
import { errorMessage } from "@/lib/ipc/errors";

/** Settings › General: check for and install updates (T-117). */
export function UpdatesSection() {
  const t = useT();
  const check = useMutation<UpdateInfo | null>({ mutationFn: () => checkForUpdate() });
  const install = useMutation({ mutationFn: () => installUpdate() });
  const found = check.data;

  return (
    <section aria-labelledby="updates-title" className="mt-8 flex flex-col gap-3">
      <h2 id="updates-title" className="text-lg font-semibold text-text">
        {t("settings.updates.title")}
      </h2>
      <div className="flex flex-wrap items-center gap-3">
        <Button
          variant="secondary"
          icon={<RefreshCw className="h-4 w-4" />}
          loading={check.isPending}
          onClick={() => check.mutate()}
        >
          {t("settings.updates.check")}
        </Button>
        <p role="status" className="text-sm text-text-secondary">
          {check.isSuccess && !found && t("settings.updates.upToDate")}
          {found &&
            t("settings.updates.available", {
              version: found.version,
              current: found.currentVersion,
            })}
        </p>
      </div>
      {check.isError && (
        <p role="alert" className="text-sm text-danger">
          {errorMessage(check.error)}
        </p>
      )}
      {found && (
        <div className="flex flex-col gap-2 rounded-card border border-border p-4">
          {found.notes && (
            <p className="whitespace-pre-line text-sm text-text-secondary">{found.notes}</p>
          )}
          <div>
            <Button loading={install.isPending} onClick={() => install.mutate()}>
              {t("settings.updates.install")}
            </Button>
          </div>
          {install.isError && (
            <p role="alert" className="text-sm text-danger">
              {errorMessage(install.error)}
            </p>
          )}
        </div>
      )}
    </section>
  );
}
