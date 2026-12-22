import type {
  ApiCollectionNodeResponse,
  ApiCollectionResponse,
  ApiCreateCollectionRequest,
  ApiUpdateCollectionRequest,
} from "@/lib/models/collections";

export interface CollectionFormValues {
  name: string;
  parentName: string; // display name; '' means root (no parent)
}

export function getDefaultValues(): CollectionFormValues {
  return { name: "", parentName: "" };
}

export function toFormValues(
  collection: ApiCollectionNodeResponse | ApiCollectionResponse,
  tree: ApiCollectionNodeResponse[]
): CollectionFormValues {
  const parentName = collection.parentId
    ? (findNameById(tree, collection.parentId) ?? "")
    : "";
  return { name: collection.name, parentName };
}

export function getAllCollectionNames(
  tree: ApiCollectionNodeResponse[]
): string[] {
  const names: string[] = [];
  const walk = (nodes: ApiCollectionNodeResponse[]) => {
    for (const n of nodes) {
      names.push(n.name);
      walk(n.children);
    }
  };
  walk(tree);
  return names;
}

export function getRootCollectionNames(
  tree: ApiCollectionNodeResponse[]
): string[] {
  return tree.map((node) => node.name);
}

export function findIdByName(
  tree: ApiCollectionNodeResponse[],
  name: string
): string | null {
  for (const n of tree) {
    if (n.name === name) return n.id;
    const found = findIdByName(n.children, name);
    if (found) return found;
  }
  return null;
}

function findNameById(
  tree: ApiCollectionNodeResponse[],
  id: string
): string | null {
  for (const n of tree) {
    if (n.id === id) return n.name;
    const found = findNameById(n.children, id);
    if (found) return found;
  }
  return null;
}

export function toCreateRequest(
  values: CollectionFormValues,
  tree: ApiCollectionNodeResponse[]
): ApiCreateCollectionRequest {
  const parentId = values.parentName
    ? findIdByName(tree, values.parentName)
    : null;
  return { name: values.name.trim(), parentId };
}

export function toUpdateRequest(
  values: CollectionFormValues,
  original: ApiCollectionNodeResponse | ApiCollectionResponse,
  tree: ApiCollectionNodeResponse[]
): ApiUpdateCollectionRequest {
  const parentId = values.parentName
    ? findIdByName(tree, values.parentName)
    : null;
  const req: ApiUpdateCollectionRequest = {};
  if (values.name.trim() !== original.name) req.name = values.name.trim();
  if (parentId !== original.parentId) req.parentId = parentId;
  return req;
}
