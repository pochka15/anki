import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Button } from "@/components/ui/button";
import { Trash2 } from "lucide-react";
import type { ImportedJson } from "@/lib/bulk-import";
import { BulkResourceStatus } from "./bulk-resource-status";

export interface BulkAddRow {
  id: string;
  fileName: string;
  content: string;
  parsed: ImportedJson | null;
  collectionName: string;
  parentName: string;
}

interface BulkAddFileListProps {
  rows: BulkAddRow[];
  parentOptions: string[];
  availableNames: string[];
  onCollectionNameChange: (id: string, value: string) => void;
  onParentNameChange: (id: string, value: string) => void;
  onRemove: (id: string) => void;
}

export function BulkAddFileList({
  rows,
  parentOptions,
  availableNames,
  onCollectionNameChange,
  onParentNameChange,
  onRemove,
}: BulkAddFileListProps) {
  return (
    <div className="space-y-3">
      {rows.map((row) => (
        <Card key={row.id}>
          <CardHeader className="pb-2">
            <div className="flex items-start justify-between gap-3">
              <div className="space-y-1">
                <CardTitle>{row.fileName}</CardTitle>
                <BulkResourceStatus
                  content={row.content}
                  parsed={row.parsed}
                  availableNames={availableNames}
                />
              </div>
              <Button
                variant="ghost"
                size="icon-sm"
                aria-label={`Remove ${row.fileName}`}
                onClick={() => onRemove(row.id)}
              >
                <Trash2 size={16} />
              </Button>
            </div>
          </CardHeader>
          <CardContent>
            <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
              <div className="space-y-2">
                <Label htmlFor={`collection-name-${row.id}`}>
                  Collection name
                </Label>
                <Input
                  id={`collection-name-${row.id}`}
                  placeholder="Collection name"
                  value={row.collectionName}
                  onChange={(event) =>
                    onCollectionNameChange(row.id, event.currentTarget.value)
                  }
                />
              </div>
              <div className="space-y-2">
                <Label htmlFor={`parent-name-${row.id}`}>
                  Parent collection
                </Label>
                <Input
                  id={`parent-name-${row.id}`}
                  list="bulk-parent-options"
                  placeholder="No parent (root)"
                  value={row.parentName}
                  onChange={(event) =>
                    onParentNameChange(row.id, event.currentTarget.value)
                  }
                />
              </div>
            </div>
            <datalist id="bulk-parent-options">
              {parentOptions.map((option) => (
                <option key={option} value={option} />
              ))}
            </datalist>
          </CardContent>
        </Card>
      ))}
    </div>
  );
}
