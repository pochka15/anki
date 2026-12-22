import { delete_, get, patch, post, postForm } from "@/lib/api/client";
import type {
  ApiAssetItemData,
  ApiPresignedUrlResponse,
} from "@/lib/models/assets";
import type {
  ApiCardItemData,
  ApiCardResourcesResponse,
  ApiCardsResponse,
  ApiCreateCardRequest,
  ApiReorderRequest,
  ApiUpdateCardRequest,
} from "@/lib/models/cards";
import type {
  ApiEditOwner,
  ApiEditSessionResponse,
} from "@/lib/models/edit-session";
import type {
  ApiCollectionResponse,
  ApiCollectionsResponse,
  ApiCollectionTreeResponse,
  ApiCreateCollectionRequest,
  ApiUpdateCollectionRequest,
} from "@/lib/models/collections";
import type {
  ApiCreateEmbedRequest,
  ApiEmbedResponse,
} from "@/lib/models/embeds";
import type {
  ApiPlanRepetitionRequest,
  ApiRepetitionItemData,
  ApiRepetitionsResponse,
  ApiUpdateRepetitionRequest,
} from "@/lib/models/repetitions";

// Cards

export const getAllCards = () =>
  get<ApiCardsResponse>("/api/cards").then((r) => r.items);

export const getCard = (id: string) => get<ApiCardItemData>(`/api/cards/${id}`);

export const getCardsByCollection = (collectionId: string) =>
  get<ApiCardsResponse>(
    `/api/cards?collectionId=${encodeURIComponent(collectionId)}`
  ).then((r) => r.items);

export const getCardResources = (cardId: string) =>
  get<ApiCardResourcesResponse>(`/api/cards/${cardId}/resources`);

export const createCard = (req: ApiCreateCardRequest) =>
  post<ApiCardItemData>("/api/cards", req);

export const createCardAfter = (req: ApiCreateCardRequest) =>
  post<ApiCardItemData>("/api/cards?insertAfter=true", req);

export const updateCard = (id: string, updates: ApiUpdateCardRequest) =>
  patch<ApiCardItemData>(`/api/cards/${id}`, updates);

export const deleteCard = (cardId: string) => delete_(`/api/cards/${cardId}`);

export const reorderCards = (req: ApiReorderRequest) =>
  post<void>("/api/cards/reorder", req);

export const startCardEdit = (
  cardId: string,
  { owner, takeover = false }: { owner: ApiEditOwner; takeover?: boolean }
) =>
  post<void>(`/api/cards/${cardId}/edit?owner=${owner}&takeover=${takeover}`);

export const getEditSession = () =>
  get<ApiEditSessionResponse>("/api/cards/edit-session");

export const endEditSession = () => delete_("/api/cards/edit-session");

export const getEditFile = () =>
  get<{ content: string }>("/api/cards/edit-file");

export const getEditFilePath = () =>
  get<{ path: string }>("/api/cards/edit-file-path");

// Collections

export const getAllCollections = () =>
  get<ApiCollectionsResponse>("/api/collections").then((r) => r.items);

export const getCollectionTree = () =>
  get<ApiCollectionTreeResponse>("/api/collections/tree").then((r) => r.items);

export const getCollection = (id: string) =>
  get<ApiCollectionResponse>(`/api/collections/${id}`);

export const getChildCollections = (parentId: string | null) => {
  const url =
    parentId === null
      ? "/api/collections/roots"
      : `/api/collections/${parentId}/children`;
  return get<ApiCollectionsResponse>(url).then((r) => r.items);
};

export const createCollection = (req: ApiCreateCollectionRequest) =>
  post<ApiCollectionResponse>("/api/collections", req);

export const updateCollection = (
  id: string,
  updates: ApiUpdateCollectionRequest
) => patch<ApiCollectionResponse>(`/api/collections/${id}`, updates);

export const deleteCollection = (id: string) =>
  delete_(`/api/collections/${id}`);

// Repetitions

export const getRepetitions = () =>
  get<ApiRepetitionsResponse>("/api/repetitions").then((r) => r.items);

export const planRepetition = (
  collectionId: string,
  req: ApiPlanRepetitionRequest
) =>
  post<ApiRepetitionItemData>(
    `/api/collections/${collectionId}/repetition`,
    req
  );

export const updateRepetition = (
  collectionId: string,
  updates: ApiUpdateRepetitionRequest
) =>
  patch<ApiRepetitionItemData>(
    `/api/collections/${collectionId}/repetition`,
    updates
  );

export const deleteRepetition = (collectionId: string) =>
  delete_(`/api/collections/${collectionId}/repetition`);

// Assets

export const uploadAsset = (file: File) => {
  const formData = new FormData();
  formData.append("file", file);
  return postForm<ApiAssetItemData>("/api/assets", formData);
};

export const getAssetUrl = (assetId: string) =>
  get<ApiPresignedUrlResponse>(`/api/assets/${assetId}/url`).then((r) => r.url);

// Embeds

export const createEmbed = (req: ApiCreateEmbedRequest) =>
  post<ApiEmbedResponse>("/api/embeds", req);

export const updateEmbedCode = (id: string, code: string) =>
  patch<ApiEmbedResponse>(`/api/embeds/${id}/code`, { code });

// Bulk

export interface ApiBulkResourcesResponse {
  names: string[];
}

export interface ApiBulkImportRequest {
  collectionId: string;
  content?: string;
}

export const getBulkResources = () =>
  get<ApiBulkResourcesResponse>("/api/resources/bulk");

export const bulkImportCards = (req: ApiBulkImportRequest) =>
  post<ApiCardsResponse>("/api/cards/bulk", req);

export interface ApiBulkImportBatch {
  timestamp: string;
  dir: string;
  files: { fileName: string; content: string }[];
}

export const getBulkImportBatch = () =>
  get<{ batch: ApiBulkImportBatch | null }>("/api/cards/bulk-import-batch");

export interface ApiStagedImportState {
  cardCount: number;
  missingResources: string[];
  fingerprint: string;
}
