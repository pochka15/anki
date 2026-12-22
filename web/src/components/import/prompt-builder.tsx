import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Field, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { buildImportPrompt } from "@/lib/prompts/import-prompt";

export function PromptBuilder({
  scope,
  onDone,
  onStartBulkCreate,
}: {
  scope: "single" | "multi";
  onDone: () => void;
  onStartBulkCreate?: () => void;
}) {
  const [includeMermaid, setIncludeMermaid] = useState(false);
  const [minCards, setMinCards] = useState(5);
  const [copied, setCopied] = useState(false);

  const preview = buildImportPrompt({
    minCards,
    includeResourcesNote: true,
    includeMermaid,
    collectionNames: scope === "multi" ? [] : undefined,
  });

  const copy = async () => {
    await navigator.clipboard.writeText(preview);
    setCopied(true);
  };

  if (copied) {
    return (
      <div className="flex flex-col gap-3">
        <p className="text-sm">Copied the prompt to your clipboard.</p>
        <div className="flex gap-2">
          {scope === "multi" && onStartBulkCreate && (
            <Button onClick={onStartBulkCreate}>Start bulk-create now</Button>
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
      <Field orientation="horizontal">
        <Checkbox
          id="mermaid"
          checked={includeMermaid}
          onCheckedChange={(checked) => setIncludeMermaid(checked === true)}
        />
        <FieldLabel htmlFor="mermaid">
          I have mmdc (mermaid-cli) installed
        </FieldLabel>
      </Field>

      <Field>
        <FieldLabel htmlFor="min-cards">Minimum cards</FieldLabel>
        <Input
          id="min-cards"
          type="number"
          min={1}
          value={minCards}
          onChange={(event) =>
            setMinCards(Math.max(1, Number(event.currentTarget.value) || 1))
          }
        />
      </Field>

      <div className="space-y-2">
        <Label>Preview</Label>
        <pre className="max-h-96 min-h-64 overflow-auto rounded-lg border bg-muted/50 p-3 text-xs whitespace-pre-wrap">
          {preview}
        </pre>
      </div>

      <div className="flex justify-end gap-2">
        <Button variant="outline" onClick={onDone}>
          Back to menu
        </Button>
        <Button onClick={copy}>Copy prompt</Button>
      </div>
    </div>
  );
}
