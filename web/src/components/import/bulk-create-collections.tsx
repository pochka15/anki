import { useMemo, useState } from "react";
import { toast } from "sonner";
import { BulkAddDropzone } from "@/components/bulk-add-dropzone";
import {
  BulkAddFileList,
  type BulkAddRow,
} from "@/components/bulk-add-file-list";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { getSuggestedCollectionName, parseBulkJson } from "@/lib/bulk-import";
import { toCreateRequest } from "@/lib/form-schemas/collection";
import {
  useBulkImport,
  useBulkImportBatch,
  useBulkResources,
} from "@/lib/queries/bulk";
import { useAddCollection, useCollectionTree } from "@/lib/queries/collections";

interface RowOutcome {
  fileName: string;
  collectionName: string;
  ok: boolean;
  message: string;
}

function toRow(
  fileName: string,
  content: string,
  parentName: string
): BulkAddRow {
  return {
    id: crypto.randomUUID(),
    fileName,
    content,
    parsed: parseBulkJson(content),
    collectionName: getSuggestedCollectionName(fileName),
    parentName,
  };
}

function isToday(isoTimestamp: string): boolean {
  const d = new Date(isoTimestamp);
  const now = new Date();
  return (
    d.getFullYear() === now.getFullYear() &&
    d.getMonth() === now.getMonth() &&
    d.getDate() === now.getDate()
  );
}

function relativeTime(isoTimestamp: string): string {
  const minutes = Math.max(
    0,
    Math.round((Date.now() - new Date(isoTimestamp).getTime()) / 60000)
  );
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${minutes} minute${minutes === 1 ? "" : "s"} ago`;
  const hours = Math.round(minutes / 60);
  return `${hours} hour${hours === 1 ? "" : "s"} ago`;
}

export function BulkCreateCollections({ onDone }: { onDone: () => void }) {
  const { data: tree = [] } = useCollectionTree();
  const { data: bulkResources } = useBulkResources();
  const { data: batchData } = useBulkImportBatch();
  const addCollection = useAddCollection();
  const bulkImport = useBulkImport();

  const [rows, setRows] = useState<BulkAddRow[]>([]);
  const [parentName, setParentName] = useState("");
  const [isReading, setIsReading] = useState(false);
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [outcomes, setOutcomes] = useState<RowOutcome[] | null>(null);

  const parentOptions = tree.map((node) => node.name);
  const availableNames = bulkResources?.names ?? [];

  const batch = batchData?.batch;

  const { newBatchFiles, newBatchCardCount } = useMemo(() => {
    const loadedFileNames = new Set(rows.map((row) => row.fileName));
    const newBatchFiles =
      batch?.files.filter((f) => !loadedFileNames.has(f.fileName)) ?? [];
    const newBatchCardCount = newBatchFiles.reduce(
      (sum, f) => sum + (parseBulkJson(f.content)?.cards.length ?? 0),
      0
    );

    return { newBatchFiles, newBatchCardCount };
  }, [batch, rows]);

  const addFiles = async (files: File[]) => {
    const jsonFiles = files.filter((file) => file.name.endsWith(".json"));
    if (jsonFiles.length !== files.length) {
      toast.warning("Some files were skipped", {
        description: "Only .json files can be added here.",
      });
    }

    setIsReading(true);
    const nextRows = await Promise.all(
      jsonFiles.map(async (file) =>
        toRow(file.name, await file.text(), parentName)
      )
    );
    setIsReading(false);
    setRows((prev) => [...prev, ...nextRows]);
  };

  const loadBatch = () => {
    const nextRows = newBatchFiles.map((f) =>
      toRow(f.fileName, f.content, parentName)
    );
    setRows((prev) => [...prev, ...nextRows]);
  };

  const canSubmit =
    rows.length > 0 &&
    rows.every((row) => row.parsed && row.collectionName.trim().length > 0);

  const submit = async (rowsToSubmit: BulkAddRow[]) => {
    setIsSubmitting(true);
    setOutcomes(null);
    const results: RowOutcome[] = [];
    for (const row of rowsToSubmit) {
      try {
        const collection = await addCollection.mutateAsync(
          toCreateRequest(
            { name: row.collectionName, parentName: row.parentName },
            tree
          )
        );
        const imported = await bulkImport.mutateAsync({
          collectionId: collection.id,
          content: row.content,
        });
        results.push({
          fileName: row.fileName,
          collectionName: row.collectionName,
          ok: true,
          message: `${imported.items.length} card${imported.items.length === 1 ? "" : "s"} imported`,
        });
      } catch (err) {
        results.push({
          fileName: row.fileName,
          collectionName: row.collectionName,
          ok: false,
          message: String(err),
        });
      }
    }
    setIsSubmitting(false);
    setOutcomes(results);
  };

  const failedRows = outcomes
    ? rows.filter((r) =>
        outcomes.some((o) => !o.ok && o.fileName === r.fileName)
      )
    : [];

  if (outcomes) {
    return (
      <div className="flex flex-col gap-3">
        <div className="w-fit max-w-full rounded-xl border border-border bg-background px-3 py-2 text-sm">
          <p className="font-medium">
            {failedRows.length === 0
              ? "Collections created"
              : "Some collections failed"}
          </p>
          <ul className="space-y-0.5">
            {outcomes.map((o, i) => (
              <li
                key={i}
                className={o.ok ? "text-muted-foreground" : "text-destructive"}
              >
                {o.ok ? "✓" : "✗"} {o.collectionName}: {o.message}
              </li>
            ))}
          </ul>
        </div>
        <div className="flex gap-2">
          {failedRows.length > 0 && (
            <Button disabled={isSubmitting} onClick={() => submit(failedRows)}>
              Retry failed rows
            </Button>
          )}
          <Button variant="outline" onClick={onDone}>
            Back to menu
          </Button>
        </div>
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-4">
      <p className="text-sm">
        Drop your JSON files below, or use the file picker. Each file becomes
        one new collection.
      </p>

      {batch && newBatchFiles.length > 0 && (
        <div className="flex flex-col gap-2 rounded-xl border border-border bg-background px-3 py-2 text-sm">
          <p>
            AI staged {newBatchFiles.length} file
            {newBatchFiles.length === 1 ? "" : "s"} / {newBatchCardCount} card
            {newBatchCardCount === 1 ? "" : "s"} in{" "}
            <code className="text-xs">{batch.dir}</code>
            {isToday(batch.timestamp)
              ? ` ${relativeTime(batch.timestamp)}.`
              : "."}
          </p>
          <Button size="sm" className="w-fit" onClick={loadBatch}>
            Load all
          </Button>
        </div>
      )}

      <BulkAddDropzone disabled={isReading} onFilesSelected={addFiles} />

      <div className="space-y-2">
        <Label htmlFor="bulk-parent">Apply parent collection to all rows</Label>
        <Input
          id="bulk-parent"
          list="bulk-parent-options"
          placeholder="No parent (root)"
          value={parentName}
          onChange={(event) => {
            const value = event.currentTarget.value;
            setParentName(value);
            setRows((prev) =>
              prev.map((row) => ({ ...row, parentName: value }))
            );
          }}
        />
        <datalist id="bulk-parent-options">
          {parentOptions.map((option) => (
            <option key={option} value={option} />
          ))}
        </datalist>
      </div>

      {rows.length > 0 && (
        <BulkAddFileList
          rows={rows}
          parentOptions={parentOptions}
          availableNames={availableNames}
          onCollectionNameChange={(id, value) =>
            setRows((prev) =>
              prev.map((row) =>
                row.id === id ? { ...row, collectionName: value } : row
              )
            )
          }
          onParentNameChange={(id, value) =>
            setRows((prev) =>
              prev.map((row) =>
                row.id === id ? { ...row, parentName: value } : row
              )
            )
          }
          onRemove={(id) =>
            setRows((prev) => prev.filter((row) => row.id !== id))
          }
        />
      )}

      <div className="flex justify-end gap-2">
        <Button variant="outline" onClick={onDone}>
          Back to menu
        </Button>
        <Button
          disabled={!canSubmit || isSubmitting}
          onClick={() => submit(rows)}
        >
          Create collections
        </Button>
      </div>
    </div>
  );
}
