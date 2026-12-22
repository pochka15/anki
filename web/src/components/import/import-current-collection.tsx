import { useQuery } from "@tanstack/react-query";
import { getEditFile } from "@/lib/api/endpoints";
import { getBulkImportResourceState, parseBulkJson } from "@/lib/bulk-import";
import { useBulkImport, useBulkResources } from "@/lib/queries/bulk";
import { Button } from "@/components/ui/button";
import { cn } from "cn";

export function ImportCurrentCollection({
  collectionId,
  collectionName,
  editFilePath,
  onDone,
}: {
  collectionId: string;
  collectionName?: string;
  editFilePath?: string;
  onDone: () => void;
}) {
  const name = collectionName ?? "this collection";
  const { data } = useQuery({
    queryKey: ["edit-file"],
    queryFn: getEditFile,
    refetchInterval: 2000,
  });
  const { data: bulkResources } = useBulkResources();
  const bulkImport = useBulkImport();

  const content = data?.content ?? "";
  const parsed = parseBulkJson(content);

  if (!parsed || parsed.cards.length === 0) {
    return (
      <div className="flex flex-col gap-2">
        <p className="text-sm whitespace-pre-wrap">
          {`Oops, no staged cards found for "${name}" yet. Could you paste some cards JSON into your edit file (${
            editFilePath
              ? `\`${editFilePath}\``
              : "wherever `LOCAL_FILE_PATH` points"
          }) and try again? Here's a minimal example:`}
        </p>
        <pre className="w-fit max-w-full overflow-auto rounded-lg border bg-muted/50 p-3 text-xs">
          {JSON.stringify(
            { cards: [{ questionText: "What is 2 + 2?", answerText: "4" }] },
            null,
            2
          )}
        </pre>
      </div>
    );
  }

  const { missingIds, resourceStatus } = getBulkImportResourceState(
    parsed,
    bulkResources?.names ?? []
  );
  const previews = parsed.cards
    .slice(0, 3)
    .map((c) =>
      c.questionText.length > 60
        ? `${c.questionText.slice(0, 60).trimEnd()}…`
        : c.questionText
    );

  if (bulkImport.isSuccess) {
    return (
      <p className="text-sm">
        Imported {bulkImport.data.items.length} card
        {bulkImport.data.items.length === 1 ? "" : "s"}.
      </p>
    );
  }

  return (
    <div className="flex flex-col gap-3">
      <p className="text-sm">
        Looks like {parsed.cards.length} card
        {parsed.cards.length === 1 ? "" : "s"} are ready to import into "{name}
        ":
      </p>
      <div className="w-fit max-w-full rounded-xl border border-border bg-background px-3 py-2 text-sm">
        <ul className="list-disc space-y-1 pl-4">
          {previews.map((preview, i) => (
            <li key={i}>{preview}</li>
          ))}
        </ul>
        <p
          className={cn(
            "mt-2",
            missingIds.length > 0 ? "text-destructive" : "text-muted-foreground"
          )}
        >
          {resourceStatus}
        </p>
      </div>
      {bulkImport.isError && (
        <p className="text-sm text-destructive">
          Import failed: {String(bulkImport.error)}
        </p>
      )}
      <div className="flex gap-2">
        <Button
          disabled={bulkImport.isPending}
          onClick={() => bulkImport.mutate({ collectionId, content })}
        >
          Import
        </Button>
        <Button variant="outline" onClick={onDone}>
          Back to menu
        </Button>
      </div>
    </div>
  );
}
