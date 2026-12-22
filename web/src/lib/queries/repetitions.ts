import { useMutation, useQuery } from "@tanstack/react-query";
import {
  deleteRepetition,
  getRepetitions,
  planRepetition,
  updateRepetition,
} from "@/lib/api/endpoints";
import type {
  ApiPlanRepetitionRequest,
  ApiUpdateRepetitionRequest,
} from "@/lib/models/repetitions";
import { invalidateAll } from "@/lib/query-client/query-client";

const prefix = "repetitions";
const keys = {
  all: () => [prefix, "all"] as const,
};

export const useRepetitions = () =>
  useQuery({
    queryKey: keys.all(),
    queryFn: getRepetitions,
  });

export const usePlanRepetition = () =>
  useMutation({
    mutationFn: ({
      collectionId,
      req,
    }: {
      collectionId: string;
      req: ApiPlanRepetitionRequest;
    }) => planRepetition(collectionId, req),
    onSuccess: invalidateAll,
  });

export const useUpdateRepetition = () =>
  useMutation({
    mutationFn: ({
      collectionId,
      updates,
    }: {
      collectionId: string;
      updates: ApiUpdateRepetitionRequest;
    }) => updateRepetition(collectionId, updates),
    onSuccess: invalidateAll,
  });

export const useDeleteRepetition = () =>
  useMutation({
    mutationFn: (collectionId: string) => deleteRepetition(collectionId),
    onSuccess: invalidateAll,
  });
