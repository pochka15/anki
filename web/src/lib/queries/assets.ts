import { useMutation, useQuery } from "@tanstack/react-query";
import { getAssetUrl, uploadAsset } from "@/lib/api/endpoints";

const prefix = "assets";
const keys = {
  url: (assetId: string) => [prefix, "url", assetId] as const,
};

export const useUploadAsset = () =>
  useMutation({
    mutationFn: (file: File) => uploadAsset(file),
  });

export const useAssetUrl = ({
  assetId,
  enabled,
}: {
  assetId: string;
  enabled?: boolean;
}) =>
  useQuery({
    enabled,
    queryKey: keys.url(assetId),
    queryFn: () => getAssetUrl(assetId),
    staleTime: 1000 * 60 * 50, // presigned URLs expire in 1h; refresh at 50min
  });
