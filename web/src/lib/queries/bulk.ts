import { useMutation, useQuery } from "@tanstack/react-query";
import {
  type ApiBulkImportRequest,
  bulkImportCards,
  getBulkImportBatch,
  getBulkResources,
} from "@/lib/api/endpoints";
import { invalidateAll } from "@/lib/query-client/query-client";

export const useBulkResources = ({ enabled }: { enabled?: boolean } = {}) =>
  useQuery({
    enabled,
    queryKey: ["bulk-resources"],
    queryFn: getBulkResources,
  });

export const useBulkImport = () =>
  useMutation({
    mutationFn: (req: ApiBulkImportRequest) => bulkImportCards(req),
    onSettled: invalidateAll,
  });

export const useBulkImportBatch = () =>
  useQuery({
    queryKey: ["bulk-import-batch"],
    queryFn: getBulkImportBatch,
    refetchInterval: 5000,
  });
