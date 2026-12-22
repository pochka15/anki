import { Button } from "@/components/ui/button";
import { cn } from "cn";
import { useRef, useState } from "react";

interface BulkAddDropzoneProps {
  disabled?: boolean;
  onFilesSelected: (files: File[]) => void;
}

export function BulkAddDropzone({
  disabled,
  onFilesSelected,
}: BulkAddDropzoneProps) {
  const inputRef = useRef<HTMLInputElement | null>(null);
  const [isDragging, setIsDragging] = useState(false);

  const handleFiles = (files: FileList | null) => {
    if (!files || files.length === 0) return;
    onFilesSelected([...files]);
  };

  return (
    <div
      className={cn(
        "rounded-xl border border-dashed p-8 transition-colors",
        isDragging && "bg-muted/50"
      )}
      onDragOver={(event) => {
        event.preventDefault();
        if (!disabled) setIsDragging(true);
      }}
      onDragLeave={(event) => {
        event.preventDefault();
        setIsDragging(false);
      }}
      onDrop={(event) => {
        event.preventDefault();
        setIsDragging(false);
        if (disabled) return;
        handleFiles(event.dataTransfer.files);
      }}
    >
      <input
        ref={inputRef}
        hidden
        type="file"
        multiple
        accept=".json,application/json"
        onChange={(event) => {
          handleFiles(event.currentTarget.files);
          event.currentTarget.value = "";
        }}
      />

      <div className="flex flex-col items-center gap-2 text-center">
        <p className="font-medium">Drop JSON files here</p>
        <p className="max-w-xl text-sm text-muted-foreground">
          Each file should contain one collection payload with a top-level cards
          array. You can drag multiple files at once.
        </p>
        <div>
          <Button
            variant="secondary"
            disabled={disabled}
            onClick={() => inputRef.current?.click()}
          >
            Browse files
          </Button>
        </div>
      </div>
    </div>
  );
}
