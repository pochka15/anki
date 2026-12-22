import { createFileRoute } from "@tanstack/react-router";
import { ImportPanel } from "@/components/import/import-panel";
import { useEditFilePath } from "@/lib/queries/cards";
import { useCollection } from "@/lib/queries/collections";

export const Route = createFileRoute("/chat/")({
  component: ImportRoute,
  validateSearch: (
    search: Record<string, unknown>
  ): { collectionId?: string } => ({
    collectionId:
      typeof search.collectionId === "string" ? search.collectionId : undefined,
  }),
});

function ImportRoute() {
  const { collectionId } = Route.useSearch();
  const { data: collection } = useCollection({
    id: collectionId ?? "",
    enabled: !!collectionId,
  });
  const { data: editFilePath } = useEditFilePath();

  return (
    <div className="mx-auto flex h-screen w-full max-w-6xl flex-col gap-4 p-6">
      <h2 className="text-2xl font-semibold">
        {collection?.name ? `Import — ${collection.name}` : "Import"}
      </h2>
      <div className="min-h-0 flex-1 overflow-y-auto">
        <ImportPanel
          ctx={{
            collectionId,
            collectionName: collection?.name,
            editFilePath: editFilePath?.path,
          }}
        />
      </div>
    </div>
  );
}
