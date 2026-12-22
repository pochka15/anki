import { QueryClient } from "@tanstack/react-query";
import { identity } from "lodash";

export const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      refetchOnWindowFocus: false,
      retry: false,
      staleTime: 60 * 1000,
      placeholderData: identity,
    },
  },
});

export const invalidateAll = () => queryClient.invalidateQueries();
