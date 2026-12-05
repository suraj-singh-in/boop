import { HISTORY_KEY, USAGE_STATS_KEY } from "@/app/queryKeys";
import { useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { toast } from "@/components/toast/toastStore";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { useT } from "@/i18n";
import { deleteAllHistory } from "@/lib/ipc/commands";
import { errorMessage } from "@/lib/ipc/errors";

/** Text the user must type to confirm deleting all history. */
export const DELETE_ALL_WORD = "DELETE";

/** "Delete all history…" button with the typed-confirmation dialog (D2). History and Privacy. */
export function DeleteAllHistory() {
  const t = useT();
  const queryClient = useQueryClient();
  const [open, setOpen] = useState(false);
  const [word, setWord] = useState("");
  const close = () => {
    setOpen(false);
    setWord("");
  };
  const removeAll = useMutation({
    mutationFn: () => deleteAllHistory(),
    onSuccess: (n) => {
      close();
      void queryClient.invalidateQueries({ queryKey: HISTORY_KEY });
      void queryClient.invalidateQueries({ queryKey: USAGE_STATS_KEY });
      toast.success(n === 1 ? t("deleteAll.deletedOne") : t("deleteAll.deletedMany", { n }));
    },
  });
  return (
    <>
      <Button variant="ghost" onClick={() => setOpen(true)}>
        {t("deleteAll.button")}
      </Button>
      <Dialog
        open={open}
        onOpenChange={(o) => (o ? setOpen(true) : close())}
        title={t("deleteAll.title")}
        description={t("deleteAll.description")}
        footer={
          <>
            <Button variant="ghost" onClick={close}>
              {t("common.cancel")}
            </Button>
            <Button
              variant="danger"
              disabled={word !== DELETE_ALL_WORD}
              loading={removeAll.isPending}
              onClick={() => removeAll.mutate()}
            >
              {t("deleteAll.confirm")}
            </Button>
          </>
        }
      >
        <Input
          label={t("deleteAll.typeToConfirm", { word: DELETE_ALL_WORD })}
          value={word}
          onChange={(e) => setWord(e.target.value)}
          autoComplete="off"
        />
        {removeAll.isError && (
          <p role="alert" className="mt-2 text-sm text-danger">
            {errorMessage(removeAll.error)}
          </p>
        )}
      </Dialog>
    </>
  );
}
