import { QueryClient } from "@tanstack/react-query";

/**
 * One client for the app. Data comes from the local Rust backend, so there is no
 * network flakiness to retry through; errors surface immediately as SayAIErrors.
 */
export function createQueryClient(): QueryClient {
  return new QueryClient({
    defaultOptions: {
      queries: { retry: false, refetchOnWindowFocus: false, staleTime: 30_000 },
      mutations: { retry: false },
    },
  });
}
