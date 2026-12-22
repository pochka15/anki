import { useMutation, useQuery } from "@tanstack/react-query";
import { isEqual } from "lodash";
import {
  createCollection,
  deleteCollection,
  getAllCollections,
  getChildCollections,
  getCollection,
  getCollectionTree,
  updateCollection,
} from "@/lib/api/endpoints";
import type {
  ApiCreateCollectionRequest,
  ApiUpdateCollectionRequest,
} from "@/lib/models/collections";
import { invalidateAll, queryClient } from "@/lib/query-client/query-client";

const prefix = "collections";
const keys = {
  allCollections: () => [prefix, "all"] as const,
  tree: () => [prefix, "tree"] as const,
  single: (id: string) => [prefix, "by-id", id] as const,
  children: (parentId: string | null) =>
    [prefix, "children", parentId ?? "root"] as const,
};

export const useAllCollections = ({ enabled }: { enabled?: boolean } = {}) =>
  useQuery({
    enabled,
    queryKey: keys.allCollections(),
    queryFn: getAllCollections,
  });

export const useCollectionTree = ({ enabled }: { enabled?: boolean } = {}) =>
  useQuery({
    enabled,
    queryKey: keys.tree(),
    queryFn: getCollectionTree,
  });

export const useCollection = ({
  id,
  enabled,
}: {
  id: string;
  enabled?: boolean;
}) =>
  useQuery({
    enabled,
    queryKey: keys.single(id),
    queryFn: () => getCollection(id),
  });

export const useChildCollections = ({
  parentId,
  enabled,
}: {
  parentId: string | null;
  enabled?: boolean;
}) =>
  useQuery({
    enabled,
    queryKey: keys.children(parentId),
    queryFn: () => getChildCollections(parentId),
  });

export const useAddCollection = () =>
  useMutation({
    mutationFn: (req: ApiCreateCollectionRequest) => createCollection(req),
    onSuccess: invalidateAll,
  });

export const useUpdateCollection = () =>
  useMutation({
    mutationFn: ({
      id,
      updates,
    }: {
      id: string;
      updates: ApiUpdateCollectionRequest;
    }) => updateCollection(id, updates),
    onSuccess: invalidateAll,
  });

export const useDeleteCollection = () =>
  useMutation({
    mutationFn: (id: string) => deleteCollection(id),
    onSuccess: (_, id) => {
      queryClient.invalidateQueries({
        predicate: (query) => !isEqual(query.queryKey, keys.single(id)),
      });
    },
  });
