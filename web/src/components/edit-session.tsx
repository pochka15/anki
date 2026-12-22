import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import type { PendingTakeover } from "@/lib/hooks/use-edit-session";
import type { ApiEditSession } from "@/lib/models/edit-session";

export function EditSessionBadge({
  session,
  position,
}: {
  session: ApiEditSession | null;
  position?: number;
}) {
  if (!session) return null;
  return (
    <span className="rounded-md border bg-muted px-2 py-0.5 text-xs text-muted-foreground">
      editing in {session.owner}
      {position ? ` · #${position}` : ""}
    </span>
  );
}

export function TakeoverDialog({
  pending,
  onConfirm,
  onCancel,
}: {
  pending: PendingTakeover | null;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  return (
    <Dialog
      open={pending !== null}
      onOpenChange={(open) => {
        if (!open) onCancel();
      }}
    >
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>Take over editing?</DialogTitle>
          <DialogDescription>
            A card is already being edited in the {pending?.holder.owner}.
            Taking over replaces the edit file with this card; unsaved changes
            in your editor will be lost.
          </DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button variant="outline" onClick={onCancel}>
            Cancel
          </Button>
          <Button autoFocus onClick={onConfirm}>
            Take over
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
