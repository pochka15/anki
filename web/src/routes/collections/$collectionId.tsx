import { Button } from "@/components/ui/button";
import { Separator } from "@/components/ui/separator";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { CollectionModal } from "@/components/collection-modal";
import { CommandLine } from "@/components/command-line";
import { COMMAND_HELP, type ParsedCommand } from "@/lib/commands";
import { usePlanRepetition } from "@/lib/queries/repetitions";
import { toast } from "sonner";
import { InlineTextEditor } from "@/components/inline-text-editor";
import { useEditorShortcutsLock } from "@/lib/shortcuts/use-editor-shortcuts-lock";
import { StagedImportCard } from "@/components/staged-import-card";
import { PasteModal } from "@/components/paste-modal";
import { EditSessionBadge, TakeoverDialog } from "@/components/edit-session";
import { useEditSession } from "@/lib/hooks/use-edit-session";
import type { WsStatus } from "@/lib/hooks/use-sync-websocket";
import type { ApiCardItemData, ApiCreateCardRequest } from "@/lib/models/cards";
import {
  useAddCardAfter,
  useCardsByCollection,
  useDeleteCard,
  useReorderCards,
  useUpdateCard,
} from "@/lib/queries/cards";
import { useCollection, useDeleteCollection } from "@/lib/queries/collections";
import { copyPageLink, openLinkFromClipboard } from "@/lib/link-handoff";
import { useShortcuts } from "@/lib/shortcuts/use-shortcuts";
import {
  Fancy,
  moveWindow,
  moveWindowN,
  type UiWindow,
} from "@/lib/shortcuts/window";
import { cn } from "cn";
import { createFileRoute, Link, useNavigate } from "@tanstack/react-router";
import { GraduationCap, Pencil, Trash2 } from "lucide-react";
import type React from "react";
import { forwardRef, useEffect, useMemo, useRef, useState } from "react";
import classes from "./$collectionId.module.css";

export const Route = createFileRoute("/collections/$collectionId")({
  component: CollectionPage,
  validateSearch: (search: Record<string, unknown>): { card?: number } => ({
    card:
      typeof search.card === "number"
        ? Math.max(1, Math.floor(search.card))
        : undefined,
  }),
});

const getMaxSortOrder = (cards: ApiCardItemData[]) =>
  cards.length === 0 ? 0 : Math.max(...cards.map((c) => c.sortOrder));

function createNewCard(
  collectionId: string,
  cards: ApiCardItemData[],
  cursor: number
): ApiCreateCardRequest {
  const randomNum = Math.floor(Math.random() * 1000);
  const selectedCard = cards[cursor];
  const nextCard = cards[cursor + 1];
  const sortOrder = selectedCard
    ? (nextCard?.sortOrder ?? getMaxSortOrder(cards) + 1)
    : getMaxSortOrder(cards) + 1;
  return {
    collectionId,
    questionText: `Draft ${randomNum}`,
    answerText: `Answer ${randomNum}`,
    sortOrder,
  };
}

const KbdKey = ({ children }: { children: React.ReactNode }) => (
  <kbd className="rounded border bg-muted px-1.5 py-0.5 font-mono text-xs">
    {children}
  </kbd>
);

function CollectionPage() {
  const { collectionId } = Route.useParams();
  const { card: cardParam } = Route.useSearch();
  const navigate = useNavigate();
  const { data: collection } = useCollection({ id: collectionId });
  const { data: cards = [], isLoading } = useCardsByCollection({
    collectionId,
  });
  const { mutate: addCardAfter } = useAddCardAfter();
  const { mutate: deleteCard } = useDeleteCard();
  const { mutate: deleteCollection } = useDeleteCollection();
  const { mutate: planRepetition } = usePlanRepetition();
  const edit = useEditSession();
  const { mutate: updateCard } = useUpdateCard();
  const { mutate: reorderCards, isPending: isReordering } = useReorderCards();

  const [windowData, setWindowData] = useState<UiWindow>({
    cursor: cardParam != null ? cardParam - 1 : 0,
    size: 1,
  });
  const [cardSides, setCardSides] = useState<
    Map<string, "question" | "answer">
  >(new Map());
  const [draft, setDraft] = useState<{
    cardId: string;
    question: string;
    answer: string;
  } | null>(null);
  const [isEditing, setIsEditing] = useState(false);
  const [isDeleting, setIsDeleting] = useState(false);
  const [editCollectionOpened, setEditCollectionOpened] = useState(false);
  const [commandOpened, setCommandOpened] = useState(false);
  const [pasteOpened, setPasteOpened] = useState(false);

  const cardRefs = useRef<(HTMLDivElement | null)[]>([]);

  const effectiveWindowData = useMemo(
    () => Fancy(windowData).shrink(cards.length),
    [windowData, cards.length]
  );
  const fancy = useMemo(
    () => Fancy(effectiveWindowData),
    [effectiveWindowData]
  );

  useEffect(() => {
    if (cardParam === fancy.luaCursor) return;
    void navigate({
      to: "/collections/$collectionId",
      params: { collectionId },
      search: { card: fancy.luaCursor },
      replace: true,
      resetScroll: false,
    });
  }, [cardParam, fancy.luaCursor, collectionId, navigate]);

  const getCardSide = (cardId: string) => cardSides.get(cardId) ?? "question";
  const toggleCardSide = (cardId: string) => {
    setCardSides((prev) => {
      const next = new Map(prev);
      next.set(
        cardId,
        getCardSide(cardId) === "question" ? "answer" : "question"
      );
      return next;
    });
  };

  const toggleEditing = () => {
    setIsEditing((v) => !v);
    setIsDeleting(false);
  };
  const toggleDeleting = () => {
    setIsDeleting((v) => !v);
    setIsEditing(false);
  };

  useEditorShortcutsLock(draft !== null);

  const startInlineEdit = () => {
    const card = cards[fancy.cursor];
    if (!card) return;
    setDraft({
      cardId: card.id,
      question: card.questionText,
      answer: card.answerText,
    });
  };
  const cancelInlineEdit = () => setDraft(null);
  const saveInlineEdit = () => {
    if (!draft) return;
    const { cardId, question, answer } = draft;
    updateCard(
      { id: cardId, updates: { questionText: question, answerText: answer } },
      {
        onSuccess: () => setDraft(null),
        onError: (e) =>
          toast.error("Failed to save card", { description: e.message }),
      }
    );
  };

  const handleCardClick = (card: ApiCardItemData, i: number) => {
    setWindowData((w) => ({ ...w, cursor: i }));
    if (isEditing) void edit.start(card.id);
    else if (isDeleting) deleteCard({ cardId: card.id, collectionId });
  };

  const handleDeleteCollection = () => {
    deleteCollection(collectionId, { onSuccess: () => navigate({ to: "/" }) });
  };

  const handleCommand = (command: ParsedCommand) => {
    if (command.type === "delete") {
      handleDeleteCollection();
      return;
    }
    planRepetition(
      { collectionId, req: command.req },
      {
        onSuccess: (r) =>
          toast.success(`Round ${r.round} planned for ${r.nextRepeatOn}`),
        onError: (e) =>
          toast.error("Failed to plan repetition", { description: e.message }),
      }
    );
  };

  useShortcuts({
    name: "collectionPage",
    enabled: true,
    keys: (key, event) => {
      const n = cards.length;
      if (key === "j" || key === "ArrowDown") {
        event.preventDefault();
        setWindowData((w) => moveWindow(w, false, n));
        return true;
      }
      if (key === "k" || key === "ArrowUp") {
        event.preventDefault();
        setWindowData((w) => moveWindow(w, true, n));
        return true;
      }
      if (key === "ctrl+d") {
        event.preventDefault();
        setWindowData((w) => moveWindowN(w, false, 4, n));
        return true;
      }
      if (key === "ctrl+u") {
        event.preventDefault();
        setWindowData((w) => moveWindowN(w, true, 4, n));
        return true;
      }
      if (key === "g") {
        setWindowData((w) => ({ ...w, cursor: 0 }));
        return true;
      }
      if (key === "shift+G") {
        setWindowData((w) => ({ ...w, cursor: Math.max(0, n - 1) }));
        return true;
      }
      if (key === "z") {
        cardRefs.current[fancy.cursor]?.scrollIntoView({
          block: "center",
        });
        return true;
      }
      if (key === "l") {
        const card = cards[fancy.cursor];
        if (card) toggleCardSide(card.id);
        return true;
      }
      if (key === "shift+J") {
        const card = cards[fancy.cursor];
        const next = cards[fancy.cursor + 1];
        if (card && next && !isReordering) {
          reorderCards({ cardId1: card.id, cardId2: next.id, collectionId });
          setWindowData((w) => moveWindow(w, false, n));
        }
        return true;
      }
      if (key === "shift+K") {
        const card = cards[fancy.cursor];
        const prev = cards[fancy.cursor - 1];
        if (card && prev && !isReordering) {
          reorderCards({ cardId1: card.id, cardId2: prev.id, collectionId });
          setWindowData((w) => moveWindow(w, true, n));
        }
        return true;
      }
      if (key === "e") {
        event.preventDefault();
        startInlineEdit();
        return true;
      }
      if (key === "shift+E") {
        const card = cards[fancy.cursor];
        if (card) void edit.start(card.id);
        return true;
      }
      if (key === "Escape") {
        if (edit.session?.owner === "web") {
          void edit.end();
          return true;
        }
        return false;
      }
      if (key === "a") {
        const card = createNewCard(collectionId, cards, fancy.cursor);
        addCardAfter(card, {
          onSuccess: () =>
            setWindowData((w) => ({ ...w, cursor: w.cursor + 1 })),
        });
        return true;
      }
      if (key === "s") {
        void navigate({
          to: "/collections/$collectionId/study",
          params: { collectionId },
          search: { card: fancy.luaCursor },
        });
        return true;
      }
      if (key === "p") {
        if (edit.session) {
          setPasteOpened(true);
          return true;
        }
        return false;
      }
      if (key === "y") {
        void copyPageLink();
        return true;
      }
      if (key === "shift+P") {
        void openLinkFromClipboard();
        return true;
      }
      if (key === "r") {
        event.preventDefault();
        setEditCollectionOpened(true);
        return true;
      }
      if (key === "c") {
        void navigate({ to: "/chat", search: { collectionId } });
        return true;
      }
      if (key === ":") {
        event.preventDefault();
        setCommandOpened(true);
        return true;
      }
      return false;
    },
  });

  return (
    <>
      <div className="space-y-4 p-6">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <h2 className="text-2xl font-semibold">
            {collection?.name ?? "..."}
          </h2>
          <div className="flex items-center gap-2">
            <Button
              size="sm"
              variant="outline"
              render={
                <Link
                  to="/collections/$collectionId/study"
                  params={{ collectionId }}
                  search={{ card: fancy.luaCursor }}
                />
              }
            >
              <GraduationCap size={12} /> Study (s)
            </Button>
            <Button
              size="sm"
              variant={isEditing ? "default" : "outline"}
              onClick={toggleEditing}
            >
              <Pencil size={12} /> Edit (will be removed)
            </Button>
            <Button
              size="sm"
              variant={draft ? "default" : "outline"}
              onClick={startInlineEdit}
            >
              <Pencil size={12} /> Edit (e)
            </Button>
            <Button
              size="sm"
              variant={isDeleting ? "destructive" : "outline"}
              onClick={toggleDeleting}
            >
              <Trash2 size={12} /> Delete
            </Button>
            <Button
              size="sm"
              variant="outline"
              render={<Link to="/chat" search={{ collectionId }} />}
            >
              Import
            </Button>
            <EditSessionBadge
              session={edit.session}
              position={
                edit.session
                  ? cards.findIndex((c) => c.id === edit.session?.cardId) + 1
                  : undefined
              }
            />
            <WsSyncDot
              status={edit.wsStatus}
              isPongHealthy={edit.isPongHealthy}
            />
          </div>
        </div>

        {isLoading ? (
          <div className="size-6 animate-spin rounded-full border-2 border-muted border-t-foreground" />
        ) : cards.length === 0 ? (
          <div className="space-y-2">
            <StagedImportCard collectionId={collectionId} />
            <p className="text-muted-foreground">
              No cards yet. Press <KbdKey>a</KbdKey> to add one.
            </p>
          </div>
        ) : (
          <div className="space-y-2">
            <StagedImportCard collectionId={collectionId} />
            {cards.map((card, i) => (
              <CardItem
                key={card.id}
                ref={(el) => {
                  cardRefs.current[i] = el;
                }}
                index={i}
                card={card}
                side={getCardSide(card.id)}
                selected={fancy.inBounds(i)}
                isLocal={edit.session?.cardId === card.id}
                isSynced={edit.syncedCardId === card.id}
                onClick={() => handleCardClick(card, i)}
                draft={draft?.cardId === card.id ? draft : null}
                onDraftChange={(patch) =>
                  setDraft((d) => (d ? { ...d, ...patch } : d))
                }
                onSave={saveInlineEdit}
                onCancel={cancelInlineEdit}
              />
            ))}
          </div>
        )}

        {commandOpened ? (
          <p className="text-xs text-muted-foreground">
            {COMMAND_HELP.map((c, i) => (
              <span key={c.usage}>
                {i > 0 && " · "}
                <KbdKey>{c.usage}</KbdKey> {c.description}
              </span>
            ))}
          </p>
        ) : (
          <p className="text-xs text-muted-foreground">
            <KbdKey>j</KbdKey>/<KbdKey>k</KbdKey> navigate · <KbdKey>J</KbdKey>/
            <KbdKey>K</KbdKey> reorder · <KbdKey>ctrl+d</KbdKey>/
            <KbdKey>ctrl+u</KbdKey> jump · <KbdKey>g</KbdKey>/<KbdKey>G</KbdKey>{" "}
            first/last · <KbdKey>l</KbdKey> flip · <KbdKey>z</KbdKey> center ·{" "}
            <KbdKey>e</KbdKey> edit · <KbdKey>E</KbdKey> edit locally (will be
            removed) · <KbdKey>a</KbdKey> add · <KbdKey>s</KbdKey> study ·{" "}
            <KbdKey>Esc</KbdKey> stop editing · <KbdKey>r</KbdKey> rename ·{" "}
            <KbdKey>c</KbdKey> import · <KbdKey>:</KbdKey> command ·{" "}
            <KbdKey>p</KbdKey> paste (while editing) · <KbdKey>y</KbdKey> copy
            link · <KbdKey>P</KbdKey> open link
          </p>
        )}
      </div>

      <CollectionModal
        opened={editCollectionOpened}
        onClose={() => setEditCollectionOpened(false)}
        editedCollection={collection}
      />

      <CommandLine
        opened={commandOpened}
        onClose={() => setCommandOpened(false)}
        onCommand={handleCommand}
      />

      <PasteModal show={pasteOpened} onClose={() => setPasteOpened(false)} />

      <TakeoverDialog
        pending={edit.pendingTakeover}
        onConfirm={edit.confirmTakeover}
        onCancel={edit.cancelTakeover}
      />
    </>
  );
}

function WsSyncDot({
  status,
  isPongHealthy,
}: {
  status: WsStatus;
  isPongHealthy: boolean;
}) {
  const dotColor =
    status === "open" && isPongHealthy
      ? "#16a34a"
      : status === "open"
        ? "#ca8a04"
        : status === "connecting"
          ? "#94a3b8"
          : "#dc2626";

  const label =
    status === "open"
      ? isPongHealthy
        ? "Connected"
        : "Connected (no pong yet)"
      : status;

  return (
    <Tooltip>
      <TooltipTrigger>
        <div
          className={classes.syncDot}
          style={{ "--dot-color": dotColor } as React.CSSProperties}
        />
      </TooltipTrigger>
      <TooltipContent>{label}</TooltipContent>
    </Tooltip>
  );
}

const CardItem = forwardRef<
  HTMLDivElement,
  {
    index: number;
    card: ApiCardItemData;
    side: "question" | "answer";
    selected: boolean;
    isLocal: boolean;
    isSynced: boolean;
    onClick: () => void;
    draft: { question: string; answer: string } | null;
    onDraftChange: (patch: { question?: string; answer?: string }) => void;
    onSave: () => void;
    onCancel: () => void;
  }
>(
  (
    {
      index,
      card,
      side,
      selected,
      isLocal,
      isSynced,
      onClick,
      draft,
      onDraftChange,
      onSave,
      onCancel,
    },
    ref
  ) => {
    return (
      <div className={classes.cardFrame} ref={ref}>
        {isLocal && <span className={classes.editGutter}>E</span>}
        <div
          className={cn(classes.card, "rounded-xl border bg-card p-3")}
          data-selected={selected || undefined}
          data-synced={isSynced || undefined}
          onClick={onClick}
        >
          <div
            className={cn(
              classes.cardHeader,
              "flex items-start justify-between gap-2"
            )}
          >
            {draft ? (
              <div className="flex-1 space-y-2">
                <div className="grid grid-cols-2 gap-3">
                  <InlineTextEditor
                    label="Question"
                    autoFocus
                    className="min-h-40"
                    value={draft.question}
                    onChange={(question) => onDraftChange({ question })}
                    onSave={onSave}
                    onCancel={onCancel}
                  />
                  <InlineTextEditor
                    label="Answer"
                    className="min-h-40"
                    value={draft.answer}
                    onChange={(answer) => onDraftChange({ answer })}
                    onSave={onSave}
                    onCancel={onCancel}
                  />
                </div>
                <p className="text-xs text-muted-foreground">
                  ctrl+enter save · esc cancel
                </p>
              </div>
            ) : (
              <p
                className={cn(
                  classes.cardQuestion,
                  "flex-1 text-sm whitespace-pre-wrap",
                  side === "answer" && "text-muted-foreground"
                )}
              >
                {card.questionText || (
                  <span className="text-muted-foreground">(no question)</span>
                )}
              </p>
            )}
            <p
              className={cn(classes.cardIndex, "text-xs text-muted-foreground")}
            >
              {index + 1}
            </p>
          </div>
          {!draft && side === "answer" && (
            <>
              <Separator />
              <div className={classes.cardAnswerBox}>
                <p
                  className={cn(
                    classes.cardAnswer,
                    "line-clamp-3 text-sm whitespace-pre-wrap"
                  )}
                >
                  {card.answerText || "(no answer)"}
                </p>
              </div>
            </>
          )}
        </div>
      </div>
    );
  }
);
CardItem.displayName = "CardItem";
