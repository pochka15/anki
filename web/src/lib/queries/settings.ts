import { useMutation, useQuery } from "@tanstack/react-query";
import { getSettings, updateSettings } from "@/lib/api/endpoints";
import type { ApiSettings } from "@/lib/models/settings";
import { invalidateAll } from "@/lib/query-client/query-client";

export const useSettings = () =>
  useQuery({ queryKey: ["settings"], queryFn: getSettings });

export const useUpdateSettings = () =>
  useMutation({
    mutationFn: (updates: Partial<ApiSettings>) => updateSettings(updates),
    onSuccess: invalidateAll,
  });
