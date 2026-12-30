import { Button } from "@/components/ui/button";
import { useStagedImport } from "@/lib/hooks/use-staged-import";
import { useBulkImport } from "@/lib/queries/bulk";
import { TriangleAlert, X } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";

/** Quick shortcut shown when the bridge file stages cards: import them into this collection or dismiss. */
export function StagedImportCard({ collectionId }: { collectionId: string }) {
  const staged = useStagedImport();
  const bulkImport = useBulkImport();
  const [dismissed, setDismissed] = useState<string | null>(null);

  if (!staged || staged.fingerprint === dismissed) return null;

  const { cardCount, missingResources, fingerprint } = staged;
  const missing = missingResources.length;

  const handleImport = () =>
    bulkImport.mutate(
      { collectionId },
      {
        onSuccess: (r) => {
          setDismissed(fingerprint);
          toast.success(
            `Imported ${r.items.length} card${r.items.length === 1 ? "" : "s"}`
          );
        },
        onError: (e) =>
          toast.error("Import failed", { description: e.message }),
      }
    );

  return (
    <div className="flex items-start gap-3 rounded-xl border border-dashed bg-muted/40 p-3">
      <div className="flex-1 space-y-1">
        <p className="text-sm">
          Want to import {cardCount} card{cardCount === 1 ? "" : "s"} from the
          bridge file?
        </p>
        {missing > 0 && (
          <p className="flex items-center gap-1.5 text-xs text-destructive">
            <TriangleAlert size={12} />
            {missing} resource{missing === 1 ? "" : "s"} not found:{" "}
            {missingResources.slice(0, 3).join(", ")}
            {missing > 3 ? ` +${missing - 3} more` : ""}
          </p>
        )}
      </div>
      <Button size="sm" disabled={bulkImport.isPending} onClick={handleImport}>
        {missing > 0 ? "Import anyway" : "Import"}
      </Button>
      <Button
        size="icon-sm"
        variant="ghost"
        aria-label="Dismiss"
        onClick={() => setDismissed(fingerprint)}
      >
        <X />
      </Button>
    </div>
  );
}
