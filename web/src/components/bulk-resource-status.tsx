import {
  getBulkImportFileStatus,
  getBulkImportResourceState,
  type ImportedJson,
} from "@/lib/bulk-import";

interface BulkResourceStatusProps {
  content: string;
  parsed: ImportedJson | null;
  availableNames?: string[];
}

export function BulkResourceStatus({
  content,
  parsed,
  availableNames = [],
}: BulkResourceStatusProps) {
  const { missingIds, resourceStatus } = getBulkImportResourceState(
    parsed,
    availableNames
  );

  return (
    <>
      <p className="text-sm">{getBulkImportFileStatus(content, parsed)}</p>
      <p
        className={
          missingIds.length > 0
            ? "text-sm text-destructive"
            : "text-sm text-muted-foreground"
        }
      >
        {resourceStatus}
      </p>
    </>
  );
}
