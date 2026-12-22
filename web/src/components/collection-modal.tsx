import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import type {
  ApiCollectionNodeResponse,
  ApiCollectionResponse,
} from "@/lib/models/collections";
import { CollectionForm } from "./collection-form";

interface CollectionModalProps {
  opened: boolean;
  onClose: () => void;
  editedCollection?: ApiCollectionNodeResponse | ApiCollectionResponse | null;
}

export function CollectionModal({
  opened,
  onClose,
  editedCollection,
}: CollectionModalProps) {
  return (
    <Dialog
      open={opened}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <DialogContent>
        <DialogHeader>
          <DialogTitle>
            {editedCollection ? "Edit collection" : "Add collection"}
          </DialogTitle>
        </DialogHeader>

        <div className="space-y-4">
          <CollectionForm
            key={editedCollection?.id ?? "new"}
            editedCollection={editedCollection}
            onSuccess={onClose}
          />
        </div>
      </DialogContent>
    </Dialog>
  );
}
