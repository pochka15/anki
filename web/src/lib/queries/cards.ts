import { useMutation, useQuery } from "@tanstack/react-query";
import {
  createCard,
  createCardAfter,
  deleteCard,
  getAllCards,
  getCard,
  getCardResources,
  getCardsByCollection,
  getEditFilePath,
  reorderCards,
  updateCard,
} from "@/lib/api/endpoints";
import {
  type ApiCardItemData,
  type ApiCreateCardRequest,
  type ApiReorderRequest,
  type ApiUpdateCardRequest,
  toOptimisticCard,
} from "@/lib/models/cards";
import { invalidateAll, queryClient } from "@/lib/query-client/query-client";

const prefix = "cards";
const keys = {
  allCards: () => [prefix, "all"] as const,
  single: (id: string) => [prefix, "by-id", id] as const,
  byCollection: (collectionId: string) =>
    [prefix, "by-collection", collectionId] as const,
  allResources: () => [prefix, "resources"] as const,
  cardResources: (cardId: string) => [prefix, "resources", cardId] as const,
  editFilePath: () => [prefix, "edit-file-path"] as const,
};

export const useEditFilePath = () =>
  useQuery({
    queryKey: keys.editFilePath(),
    queryFn: getEditFilePath,
    staleTime: Infinity,
  });

export const useAllCards = ({ enabled }: { enabled?: boolean } = {}) =>
  useQuery({
    enabled,
    queryKey: keys.allCards(),
    queryFn: getAllCards,
  });

export const useCard = ({ id }: { id: string }) =>
  useQuery({
    queryKey: keys.single(id),
    queryFn: () => getCard(id),
  });

export const useCardsByCollection = ({
  collectionId,
  enabled,
}: {
  collectionId: string;
  enabled?: boolean;
}) =>
  useQuery({
    enabled,
    queryKey: keys.byCollection(collectionId),
    queryFn: () => getCardsByCollection(collectionId),
  });

export const useCardResources = ({
  cardId,
  enabled,
}: {
  cardId: string;
  enabled?: boolean;
}) =>
  useQuery({
    enabled,
    queryKey: keys.cardResources(cardId),
    queryFn: () => getCardResources(cardId),
  });

export const invalidateCardsResources = () =>
  queryClient.invalidateQueries({
    queryKey: keys.allResources(),
    exact: false,
  });

const setCollectionCardsData = (
  collectionId: string,
  updater:
    | ApiCardItemData[]
    | undefined
    | ((old: ApiCardItemData[] | undefined) => ApiCardItemData[] | undefined)
) =>
  queryClient.setQueryData<ApiCardItemData[]>(
    keys.byCollection(collectionId),
    updater
  );

const startOptimisticMutation = async (collectionId: string) => {
  await queryClient.cancelQueries({
    queryKey: keys.byCollection(collectionId),
    exact: true,
  });
  return queryClient.getQueryData<ApiCardItemData[]>(
    keys.byCollection(collectionId)
  );
};

const insertCardByOrder = (
  cards: ApiCardItemData[],
  newCard: ApiCardItemData
): ApiCardItemData[] => {
  const index = cards.findIndex((c) => c.sortOrder >= newCard.sortOrder);
  return index === -1
    ? [...cards, newCard]
    : [...cards.slice(0, index), newCard, ...cards.slice(index)];
};

export const useAddCard = () =>
  useMutation({
    mutationFn: (req: ApiCreateCardRequest) => createCard(req),
    onMutate: async (newCard) => {
      const previous = await startOptimisticMutation(newCard.collectionId);
      const optimistic = toOptimisticCard(newCard);
      setCollectionCardsData(newCard.collectionId, (old = []) =>
        insertCardByOrder(old, optimistic)
      );
      return {
        previous,
        collectionId: newCard.collectionId,
        optimisticId: optimistic.id,
      };
    },
    onError: (_err, _vars, context) => {
      if (!context) return;
      setCollectionCardsData(context.collectionId, context.previous);
    },
    onSuccess: (created, _vars, context) => {
      if (!context) return;
      setCollectionCardsData(context.collectionId, (old = []) =>
        old.map((c) => (c.id === context.optimisticId ? created : c))
      );
    },
    onSettled: invalidateAll,
  });

export const useAddCardAfter = () =>
  useMutation({
    mutationFn: (req: ApiCreateCardRequest) => createCardAfter(req),
    onMutate: async (newCard) => {
      const previous = await startOptimisticMutation(newCard.collectionId);
      const optimistic = toOptimisticCard(newCard);
      setCollectionCardsData(newCard.collectionId, (old = []) =>
        insertCardByOrder(old, optimistic)
      );
      return {
        previous,
        collectionId: newCard.collectionId,
        optimisticId: optimistic.id,
      };
    },
    onError: (_err, _vars, context) => {
      if (!context) return;
      setCollectionCardsData(context.collectionId, context.previous);
    },
    onSuccess: (created, _vars, context) => {
      if (!context) return;
      setCollectionCardsData(context.collectionId, (old = []) =>
        old.map((c) => (c.id === context.optimisticId ? created : c))
      );
    },
    onSettled: invalidateAll,
  });

export const useUpdateCard = () =>
  useMutation({
    mutationFn: ({
      id,
      updates,
    }: {
      id: string;
      updates: ApiUpdateCardRequest;
    }) => updateCard(id, updates),
    onSuccess: invalidateAll,
  });

export const useDeleteCard = () =>
  useMutation({
    mutationFn: ({ cardId }: { cardId: string; collectionId: string }) =>
      deleteCard(cardId),
    onMutate: async ({ cardId, collectionId }) => {
      const previous = await startOptimisticMutation(collectionId);
      setCollectionCardsData(collectionId, (old = []) =>
        old.filter((c) => c.id !== cardId)
      );
      return { previous, collectionId };
    },
    onError: (_err, _vars, context) => {
      if (!context) return;
      setCollectionCardsData(context.collectionId, context.previous);
    },
    onSettled: invalidateAll,
  });

export const useReorderCards = () =>
  useMutation({
    mutationFn: ({
      cardId1,
      cardId2,
    }: ApiReorderRequest & { collectionId: string }) =>
      reorderCards({ cardId1, cardId2 }),
    onMutate: async ({ cardId1, cardId2, collectionId }) => {
      const previous = await startOptimisticMutation(collectionId);
      setCollectionCardsData(collectionId, (old = []) => {
        const c1 = old.find((c) => c.id === cardId1);
        const c2 = old.find((c) => c.id === cardId2);
        if (!c1 || !c2) return old;
        return old
          .map((c) => {
            if (c.id === cardId1) return { ...c, sortOrder: c2.sortOrder };
            if (c.id === cardId2) return { ...c, sortOrder: c1.sortOrder };
            return c;
          })
          .sort((a, b) => a.sortOrder - b.sortOrder);
      });
      return { previous, collectionId };
    },
    onError: (_err, _vars, context) => {
      if (!context) return;
      setCollectionCardsData(context.collectionId, context.previous);
    },
    onSettled: invalidateAll,
  });
