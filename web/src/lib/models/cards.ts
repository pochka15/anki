import type { ApiResourceLink } from "./resources";

export interface ApiCardItemData {
  id: string;
  collectionId: string;
  questionText: string;
  answerText: string;
  resourceLinks: ApiResourceLink[];
  sortOrder: number;
  createdAt: string;
  updatedAt: string;
}

export interface ApiCardsResponse {
  items: ApiCardItemData[];
}

export interface ApiEmbedResourceItem {
  kind: "embed";
  id: string;
  title: string;
  language: string | null;
  code: string;
  description: string | null;
}

export interface ApiAssetResourceItem {
  kind: "image" | "code" | "file";
  id: string;
  url: string;
  filename: string;
  extension: string;
  alt: string | null;
  description: string | null;
}

export type ApiCardResourceItem = ApiEmbedResourceItem | ApiAssetResourceItem;

export interface ApiCardResourcesResponse {
  items: ApiCardResourceItem[];
}

export interface ApiCreateCardRequest {
  collectionId: string;
  questionText?: string;
  answerText?: string;
  resourceLinks?: ApiResourceLink[];
  sortOrder?: number;
}

export interface ApiUpdateCardRequest {
  questionText?: string;
  answerText?: string;
  resourceLinks?: ApiResourceLink[];
  sortOrder?: number;
}

export interface ApiReorderRequest {
  cardId1: string;
  cardId2: string;
}

export const toOptimisticCard = (
  req: ApiCreateCardRequest
): ApiCardItemData => ({
  id: crypto.randomUUID(),
  collectionId: req.collectionId,
  questionText: req.questionText ?? "",
  answerText: req.answerText ?? "",
  resourceLinks: req.resourceLinks ?? [],
  sortOrder: req.sortOrder ?? 0,
  createdAt: new Date().toISOString(),
  updatedAt: new Date().toISOString(),
});
