import { HISTORY_KEY, USAGE_STATS_KEY } from "@/app/queryKeys";
import { useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { toast } from "@/components/toast/toastStore";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { deleteAllHistory } from "@/lib/ipc/commands";
import { errorMessage } from "@/lib/ipc/errors";

/** Text the user must type to confirm deleting all history. */
export const DELETE_ALL_WORD = "DELETE";

/** "Delete all history…" button with the typed-confirmation dialog (D2). History and Privacy. */
export function DeleteAllHistory() {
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
      toast.success(n === 1 ? "Deleted 1 item." : `Deleted ${n} items.`);
    },
  });
  return (
    <>
      <Button variant="ghost" onClick={() => setOpen(true)}>
        Delete all history…
      </Button>
      <Dialog
        open={open}
        onOpenChange={(o) => (o ? setOpen(true) : close())}
        title="Delete all history?"
        description="Every dictation and note recording is removed from this computer. Your typed notes are kept. This can't be undone."
        footer={
          <>
            <Button variant="ghost" onClick={close}>
              Cancel
            </Button>
            <Button
              variant="danger"
              disabled={word !== DELETE_ALL_WORD}
              loading={removeAll.isPending}
              onClick={() => removeAll.mutate()}
            >
              Delete all
            </Button>
          </>
        }
      >
        <Input
          label={`Type ${DELETE_ALL_WORD} to confirm`}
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
