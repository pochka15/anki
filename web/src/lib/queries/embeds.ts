import { useMutation } from "@tanstack/react-query";
import { createEmbed, updateEmbedCode } from "@/lib/api/endpoints";
import type { ApiCreateEmbedRequest } from "@/lib/models/embeds";
import { invalidateCardsResources } from "./cards";

export const useCreateEmbed = () =>
  useMutation({
    mutationFn: (req: ApiCreateEmbedRequest) => createEmbed(req),
  });

export const useUpdateEmbedCode = () =>
  useMutation({
    mutationFn: ({ id, code }: { id: string; code: string }) =>
      updateEmbedCode(id, code),
    onSuccess: invalidateCardsResources,
  });
