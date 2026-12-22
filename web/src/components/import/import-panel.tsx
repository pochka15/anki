import { ArrowLeft } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { BulkCreateCollections } from "./bulk-create-collections";
import { ImportCurrentCollection } from "./import-current-collection";
import { MenuList } from "./menu-list";
import { PromptBuilder } from "./prompt-builder";

export interface ImportCtx {
  collectionId?: string;
  collectionName?: string;
  editFilePath?: string;
}

type ItemId =
  "import-current" | "bulk-create" | "prompt-single" | "prompt-multi";

export function ImportPanel({ ctx }: { ctx: ImportCtx }) {
  const [selected, setSelected] = useState<ItemId | null>(null);
  const back = () => setSelected(null);

  const items = [
    ctx.collectionId && {
      id: "import-current" as const,
      label: `Import cards into "${ctx.collectionName ?? "this collection"}"`,
      description: "Check the staged edit file for cards ready to import",
    },
    {
      id: "bulk-create" as const,
      label: "Bulk-create collections from JSON files",
      description: "Drop multiple JSON files to create one collection per file",
    },
    {
      id: "prompt-single" as const,
      label: "Ask AI to prepare cards for a single collection",
      description: "Copyable prompt to ask an AI to generate cards",
    },
    {
      id: "prompt-multi" as const,
      label: "Ask AI to prepare cards for new collections",
      description:
        "Copyable prompt covering several topics/collections at once",
    },
  ].filter(
    (item): item is Exclude<typeof item, false | undefined | ""> => !!item
  );

  if (!selected) {
    return <MenuList items={items} onSelect={setSelected} />;
  }

  return (
    <div className="flex flex-col gap-4">
      <Button variant="ghost" size="sm" onClick={back} className="mb-2 w-fit">
        <ArrowLeft data-icon="inline-start" /> Back
      </Button>

      {selected === "import-current" && ctx.collectionId && (
        <ImportCurrentCollection
          collectionId={ctx.collectionId}
          collectionName={ctx.collectionName}
          editFilePath={ctx.editFilePath}
          onDone={back}
        />
      )}
      {selected === "bulk-create" && <BulkCreateCollections onDone={back} />}
      {selected === "prompt-single" && (
        <PromptBuilder scope="single" onDone={back} />
      )}
      {selected === "prompt-multi" && (
        <PromptBuilder
          scope="multi"
          onDone={back}
          onStartBulkCreate={() => setSelected("bulk-create")}
        />
      )}
    </div>
  );
}
