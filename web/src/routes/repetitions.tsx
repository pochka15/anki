import { createFileRoute, Link } from "@tanstack/react-router";
import { Pencil, Trash2 } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import type { ApiRepetitionItemData } from "@/lib/models/repetitions";
import {
  useDeleteRepetition,
  useRepetitions,
  useUpdateRepetition,
} from "@/lib/queries/repetitions";

export const Route = createFileRoute("/repetitions")({
  component: RepetitionsPage,
});

const DAY_MS = 24 * 60 * 60 * 1000;

function daysUntil(date: string) {
  const [y, m, d] = date.split("-").map(Number);
  const today = new Date();
  const todayUtc = Date.UTC(
    today.getFullYear(),
    today.getMonth(),
    today.getDate()
  );
  return Math.round((Date.UTC(y, m - 1, d) - todayUtc) / DAY_MS);
}

function relativeLabel(days: number) {
  if (days === 0) return "today";
  if (days === 1) return "tomorrow";
  if (days > 1) return `in ${days} days`;
  return `${-days} ${days === -1 ? "day" : "days"} overdue`;
}

function RepetitionsPage() {
  const { data: items = [], isLoading } = useRepetitions();
  const { mutate: deleteRepetition } = useDeleteRepetition();
  const [edited, setEdited] = useState<ApiRepetitionItemData | null>(null);

  const handleDelete = (item: ApiRepetitionItemData) => {
    if (!window.confirm(`Remove the repetition of "${item.collectionName}"?`))
      return;
    deleteRepetition(item.collectionId, {
      onError: (e) =>
        toast.error("Failed to remove repetition", { description: e.message }),
    });
  };

  return (
    <div className="space-y-4 p-6">
      <h2 className="text-2xl font-semibold">Repetitions</h2>
      {isLoading ? (
        <div className="size-6 animate-spin rounded-full border-2 border-muted border-t-foreground" />
      ) : items.length === 0 ? (
        <p className="text-muted-foreground">
          Nothing planned. Open a collection and run{" "}
          <kbd className="rounded border bg-muted px-1.5 py-0.5 font-mono text-xs">
            :repeat auto
          </kbd>
          .
        </p>
      ) : (
        <ul className="flex flex-col gap-2">
          {items.map((item) => {
            const days = daysUntil(item.nextRepeatOn);
            return (
              <li key={item.collectionId} className="flex items-center">
                <Link
                  to="/collections/$collectionId"
                  params={{ collectionId: item.collectionId }}
                  className="flex min-w-0 flex-1 items-center justify-between gap-3 py-2 pr-3 text-sm hover:bg-muted"
                >
                  <span className="truncate">{item.collectionName}</span>
                  <span className="flex shrink-0 items-center gap-4 text-xs text-muted-foreground">
                    <span>round {item.round}</span>
                    <span className={days <= 0 ? "text-foreground" : undefined}>
                      {relativeLabel(days)}
                    </span>
                  </span>
                </Link>
                <div className="flex shrink-0 gap-1 pr-2">
                  <Button
                    size="icon-sm"
                    variant="ghost"
                    aria-label="Edit repetition"
                    onClick={() => setEdited(item)}
                  >
                    <Pencil size={12} />
                  </Button>
                  <Button
                    size="icon-sm"
                    variant="ghost"
                    aria-label="Remove repetition"
                    onClick={() => handleDelete(item)}
                  >
                    <Trash2 size={12} />
                  </Button>
                </div>
              </li>
            );
          })}
        </ul>
      )}
      <EditRepetitionDialog item={edited} onClose={() => setEdited(null)} />
    </div>
  );
}

function EditRepetitionDialog({
  item,
  onClose,
}: {
  item: ApiRepetitionItemData | null;
  onClose: () => void;
}) {
  return (
    <Dialog
      open={item !== null}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <DialogContent>
        {item && (
          <EditRepetitionForm
            key={item.collectionId}
            item={item}
            onDone={onClose}
          />
        )}
      </DialogContent>
    </Dialog>
  );
}

function EditRepetitionForm({
  item,
  onDone,
}: {
  item: ApiRepetitionItemData;
  onDone: () => void;
}) {
  const { mutate: updateRepetition, isPending } = useUpdateRepetition();
  const [round, setRound] = useState(String(item.round));
  const [date, setDate] = useState(item.nextRepeatOn);

  const roundValue = Number(round);
  const valid = Number.isInteger(roundValue) && roundValue >= 1 && date !== "";

  const submit = () => {
    if (!valid) return;
    updateRepetition(
      {
        collectionId: item.collectionId,
        updates: { round: roundValue, nextRepeatOn: date },
      },
      {
        onSuccess: onDone,
        onError: (e) =>
          toast.error("Failed to update repetition", {
            description: e.message,
          }),
      }
    );
  };

  return (
    <form
      className="space-y-4"
      onSubmit={(e) => {
        e.preventDefault();
        submit();
      }}
    >
      <DialogHeader>
        <DialogTitle>{item.collectionName}</DialogTitle>
      </DialogHeader>
      <div className="space-y-2">
        <Label htmlFor="repetition-round">Round</Label>
        <Input
          id="repetition-round"
          type="number"
          min={1}
          value={round}
          onChange={(e) => setRound(e.target.value)}
        />
      </div>
      <div className="space-y-2">
        <Label htmlFor="repetition-date">Next repetition</Label>
        <Input
          id="repetition-date"
          type="date"
          value={date}
          onChange={(e) => setDate(e.target.value)}
        />
      </div>
      <DialogFooter>
        <Button type="submit" disabled={!valid || isPending}>
          Save
        </Button>
      </DialogFooter>
    </form>
  );
}
