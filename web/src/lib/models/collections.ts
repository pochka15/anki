export interface ApiCollectionResponse {
  id: string;
  parentId: string | null;
  name: string;
  sortOrder: number;
  createdAt: string;
  updatedAt: string;
}

export interface ApiCollectionNodeResponse {
  id: string;
  parentId: string | null;
  name: string;
  sortOrder: number;
  createdAt: string;
  updatedAt: string;
  children: ApiCollectionNodeResponse[];
}

export interface ApiCollectionsResponse {
  items: ApiCollectionResponse[];
}

export interface ApiCollectionTreeResponse {
  items: ApiCollectionNodeResponse[];
}

export interface ApiCreateCollectionRequest {
  parentId?: string | null;
  name: string;
  sortOrder?: number;
}

export interface ApiUpdateCollectionRequest {
  parentId?: string | null;
  name?: string;
  sortOrder?: number;
}
