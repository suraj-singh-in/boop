import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { SETTINGS_QUERY_KEY } from "@/app/queryKeys";
import { getSettings, updateSettings } from "@/lib/ipc/commands";
import type { AppSettings } from "@/lib/ipc/generated/AppSettings";

/** Saved settings plus a `save` that writes the whole object and refreshes the cache. */
export function useSettings() {
  const queryClient = useQueryClient();
  const query = useQuery({ queryKey: SETTINGS_QUERY_KEY, queryFn: getSettings });
  const mutation = useMutation({
    mutationFn: (next: AppSettings) => updateSettings(next),
    onSuccess: (saved) => queryClient.setQueryData(SETTINGS_QUERY_KEY, saved),
  });
  return { query, save: mutation };
}
