import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import {
  CodeBlock,
  CodeBlockActions,
  CodeBlockContent,
  CodeBlockCopyButton,
  CodeBlockLine,
} from "@/components/ui/code-block";
import { useHighlightedCode } from "@/hooks/use-highlighted-code";
import { InlineTextEditor } from "@/components/inline-text-editor";
import { useEditorShortcutsLock } from "@/lib/shortcuts/use-editor-shortcuts-lock";
import { EditSessionBadge, TakeoverDialog } from "@/components/edit-session";
import { useEditSession } from "@/lib/hooks/use-edit-session";
import type { WsStatus } from "@/lib/hooks/use-sync-websocket";
import type {
  ApiAssetResourceItem,
  ApiCardResourceItem,
  ApiEmbedResourceItem,
} from "@/lib/models/cards";
import {
  useCardResources,
  useCardsByCollection,
  useDeleteCard,
  useUpdateCard,
} from "@/lib/queries/cards";
import { copyPageLink, openLinkFromClipboard } from "@/lib/link-handoff";
import { useShortcuts } from "@/lib/shortcuts/use-shortcuts";
import { cn } from "cn";
import { createFileRoute, Link, useNavigate } from "@tanstack/react-router";
import type React from "react";
import { useEffect, useRef, useState } from "react";
import { ArrowDownIcon } from "lucide-react";
import { toast } from "sonner";
import classes from "./$collectionId_.study.module.css";

export const Route = createFileRoute("/collections/$collectionId_/study")({
  component: StudyPage,
  validateSearch: (search: Record<string, unknown>): { card?: number } => ({
    card:
      typeof search.card === "number"
        ? Math.max(1, Math.floor(search.card))
        : undefined,
  }),
});

const REFS_RE = /\[\[([^\]]+)]]/g;

function extractHumanIds(...texts: string[]): string[] {
  return texts.flatMap((t) => Array.from(t.matchAll(REFS_RE)).map((m) => m[1]));
}

function resourceHumanId(r: ApiCardResourceItem): string {
  if (r.kind === "embed") return r.title;
  return r.filename.replace(/\.[^.]+$/, "");
}

const KbdKey = ({ children }: { children: React.ReactNode }) => (
  <kbd className="rounded border bg-muted px-1.5 py-0.5 font-mono text-xs">
    {children}
  </kbd>
);

function StudyPage() {
  const { collectionId } = Route.useParams();
  const { card: cardParam } = Route.useSearch();
  const navigate = useNavigate();
  const { data: cards = [] } = useCardsByCollection({ collectionId });
  const edit = useEditSession();
  const { mutate: deleteCard } = useDeleteCard();
  const { mutate: updateCard } = useUpdateCard();
  const [draft, setDraft] = useState<{ cardId: string; text: string } | null>(
    null
  );

  const [index, doSetIndex] = useState(cardParam != null ? cardParam - 1 : 0);
  const luaIndex = index + 1;
  const [showAnswer, doSetShowAnswer] = useState(false);
  const [selectedResourceIndex, setSelectedResourceIndex] = useState(0);
  const resourcePanelRef = useRef<HTMLDivElement>(null);

  const currentCard = cards[index];
  const { data: resources } = useCardResources({
    cardId: currentCard?.id ?? "",
    enabled: !!currentCard?.id,
  });

  const allResources: ApiCardResourceItem[] = resources?.items ?? [];

  const currentText = showAnswer
    ? currentCard?.answerText
    : currentCard?.questionText;
  const referencedIds = new Set(extractHumanIds(currentText ?? ""));
  const visibleResources = allResources.filter((r) =>
    referencedIds.has(resourceHumanId(r))
  );
  const selectedResource = visibleResources[selectedResourceIndex];
  const isCurrentLocal = edit.session?.cardId === currentCard?.id;
  const isCurrentSynced = edit.syncedCardId === currentCard?.id;

  const setShowAnswer = (value: boolean | "toggle") => {
    doSetShowAnswer((x) => (value === "toggle" ? !x : value));
    setSelectedResourceIndex(0);
  };

  const setIndex = (ind: number) => {
    doSetIndex(ind);
    setShowAnswer(false);
    setSelectedResourceIndex(0);
  };

  useEffect(() => {
    void navigate({
      to: "/collections/$collectionId/study",
      params: { collectionId },
      search: { card: luaIndex },
      replace: true,
      resetScroll: false,
    });
  }, [luaIndex, collectionId, navigate]);

  useEditorShortcutsLock(draft !== null);

  // eslint-disable-next-line react-hooks/set-state-in-effect
  useEffect(() => setDraft(null), [index, showAnswer]);

  const startInlineEdit = () => {
    if (!currentCard) return;
    setDraft({ cardId: currentCard.id, text: currentText ?? "" });
  };
  const saveInlineEdit = () => {
    if (!draft) return;
    updateCard(
      {
        id: draft.cardId,
        updates: showAnswer
          ? { answerText: draft.text }
          : { questionText: draft.text },
      },
      {
        onSuccess: () => setDraft(null),
        onError: (e) =>
          toast.error("Failed to save card", { description: e.message }),
      }
    );
  };

  const goTo = (i: number) =>
    setIndex(Math.max(0, Math.min(cards.length - 1, i)));

  const canDelete = cards.length > 1;

  const deleteCurrentCard = () => {
    if (!currentCard || !canDelete) return;
    if (!window.confirm("Delete this card?")) return;
    const wasLast = index === cards.length - 1;
    if (edit.session?.cardId === currentCard.id && edit.session.owner === "web")
      void edit.end();
    deleteCard(
      { cardId: currentCard.id, collectionId },
      {
        onError: (e) =>
          toast.error("Failed to delete card", { description: e.message }),
      }
    );
    if (wasLast) setIndex(index - 1);
    else setShowAnswer(false);
  };

  useShortcuts({
    name: "studyPage",
    enabled: true,
    keys: (key, event) => {
      if (key === "h") {
        goTo(index - 1);
        setShowAnswer(false);
        return true;
      }
      if (key === "l") {
        goTo(index + 1);
        setShowAnswer(false);
        return true;
      }
      if (key === " ") {
        event.preventDefault();
        setShowAnswer("toggle");
        return true;
      }
      if (key === "j") {
        setSelectedResourceIndex((i) =>
          Math.min(visibleResources.length - 1, i + 1)
        );
        return true;
      }
      if (key === "k") {
        setSelectedResourceIndex((i) => Math.max(0, i - 1));
        return true;
      }
      if (key === "e") {
        event.preventDefault();
        startInlineEdit();
        return true;
      }
      if (key === "shift+E") {
        if (currentCard) void edit.start(currentCard.id);
        return true;
      }
      if (key === "y") {
        void copyPageLink();
        return true;
      }
      if (key === "shift+P") {
        void openLinkFromClipboard();
        return true;
      }
      if (key === "shift+D") {
        deleteCurrentCard();
        return true;
      }
      if (key === "Escape") {
        if (edit.session?.owner === "web") {
          void edit.end();
          return true;
        }
        return false;
      }
      return false;
    },
  });

  if (cards.length === 0) {
    return (
      <div className="space-y-4 p-6">
        <Link
          className="text-primary underline-offset-4 hover:underline"
          to="/collections/$collectionId"
          params={{ collectionId }}
          search={{ card: luaIndex }}
        >
          ← Back
        </Link>
        <p className="text-muted-foreground">No cards</p>
      </div>
    );
  }

  return (
    <div className={cn(classes.root, "space-y-4 p-6")}>
      <div className="flex items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <Link
            className="text-primary underline-offset-4 hover:underline"
            to="/collections/$collectionId"
            params={{ collectionId }}
            search={{ card: luaIndex }}
          >
            ← Back
          </Link>
          <p className="text-muted-foreground">
            {index + 1} / {cards.length}
          </p>
        </div>
        <div className="flex items-center gap-2">
          {isCurrentLocal && (
            <p
              className={cn(
                "text-xs",
                isCurrentSynced ? "text-green-600" : "text-blue-600"
              )}
            >
              {isCurrentSynced ? "Synced" : "Editing..."}
            </p>
          )}
          <EditSessionBadge session={edit.session} />
          <WsSyncDot
            status={edit.wsStatus}
            isPongHealthy={edit.isPongHealthy}
          />
        </div>
      </div>

      <div className="flex flex-wrap gap-2">
        <Button
          size="xs"
          variant="outline"
          onClick={() => goTo(index - 1)}
          disabled={index === 0}
        >
          ← (h)
        </Button>
        <Button
          size="xs"
          variant="outline"
          onClick={() => goTo(index + 1)}
          disabled={index === cards.length - 1}
        >
          (l) →
        </Button>
        <Button
          size="xs"
          variant={showAnswer ? "default" : "outline"}
          onClick={() => setShowAnswer("toggle")}
        >
          {showAnswer ? "Answer" : "Question"} (space)
        </Button>
        <Button
          size="xs"
          variant={isCurrentLocal ? "default" : "outline"}
          onClick={() => {
            if (currentCard) void edit.start(currentCard.id);
          }}
        >
          Edit locally (will be removed)
        </Button>
        <Button
          size="xs"
          variant={draft ? "default" : "outline"}
          onClick={startInlineEdit}
        >
          Edit (e)
        </Button>
        <Button
          size="xs"
          variant="outline"
          onClick={deleteCurrentCard}
          disabled={!canDelete}
        >
          Delete (D)
        </Button>
      </div>

      <div className={classes.layout}>
        <div
          className={cn(
            classes.textPanel,
            "rounded-xl border bg-card p-4",
            isCurrentLocal && classes.currentEditing,
            isCurrentSynced && classes.currentSynced
          )}
        >
          <h3 className="mb-2 font-semibold">
            {showAnswer ? "Answer" : "Question"}
          </h3>
          {draft && draft.cardId === currentCard?.id ? (
            <InlineTextEditor
              label={showAnswer ? "Answer" : "Question"}
              autoFocus
              value={draft.text}
              onChange={(text) => setDraft({ ...draft, text })}
              onSave={saveInlineEdit}
              onCancel={() => setDraft(null)}
              className="md:text-base"
            />
          ) : (
            <p className="whitespace-pre-wrap">
              {currentText || (
                <span className="text-muted-foreground">(empty)</span>
              )}
            </p>
          )}
          {visibleResources.length > 0 && (
            <div className="mt-4 flex items-center gap-2 border-t pt-2 text-xs text-muted-foreground">
              <span>
                {selectedResourceIndex + 1} / {visibleResources.length}
              </span>
              <Button
                size="icon-xs"
                variant="ghost"
                aria-label="Scroll to resource"
                onClick={() =>
                  resourcePanelRef.current?.scrollIntoView({
                    behavior: "smooth",
                    block: "start",
                  })
                }
              >
                <ArrowDownIcon />
              </Button>
            </div>
          )}
        </div>

        {visibleResources.length > 0 ? (
          <div
            ref={resourcePanelRef}
            className={cn(
              classes.resourcePanel,
              "rounded-xl border bg-card p-4"
            )}
          >
            {selectedResource ? (
              <ResourcePreview resource={selectedResource} />
            ) : (
              <p className="mt-10 text-center text-muted-foreground">
                {visibleResources.length === 0
                  ? "No resources referenced"
                  : "Select a resource"}
              </p>
            )}
          </div>
        ) : null}
      </div>

      {visibleResources.length > 0 && (
        <div className="flex flex-wrap gap-2">
          {visibleResources.map((r, i) => (
            <Button
              key={r.id}
              size="xs"
              variant={i === selectedResourceIndex ? "default" : "outline"}
              onClick={() => setSelectedResourceIndex(i)}
            >
              {resourceHumanId(r)}
            </Button>
          ))}
        </div>
      )}

      <p className="text-xs text-muted-foreground">
        <KbdKey>h</KbdKey>/<KbdKey>l</KbdKey> prev/next · <KbdKey>space</KbdKey>{" "}
        flip · <KbdKey>j</KbdKey>/<KbdKey>k</KbdKey> resource ·{" "}
        <KbdKey>e</KbdKey> edit · <KbdKey>E</KbdKey> edit locally (will be
        removed) · <KbdKey>D</KbdKey> delete · <KbdKey>Esc</KbdKey> stop editing
        · <KbdKey>y</KbdKey> copy link · <KbdKey>P</KbdKey> open link
      </p>

      <TakeoverDialog
        pending={edit.pendingTakeover}
        onConfirm={edit.confirmTakeover}
        onCancel={edit.cancelTakeover}
      />
    </div>
  );
}

function ImagePreview({ a }: { a: ApiAssetResourceItem }) {
  const [fullscreen, setFullscreen] = useState(false);
  return (
    <div className="space-y-2">
      <p className="font-medium">{a.alt || resourceHumanId(a)}</p>
      {a.description && (
        <p className="text-xs text-muted-foreground">{a.description}</p>
      )}
      <button
        className="w-full cursor-zoom-in"
        onClick={() => setFullscreen(true)}
        type="button"
      >
        <img
          src={a.url}
          alt={a.alt ?? ""}
          className="max-h-100 w-full object-contain"
        />
      </button>
      <Dialog open={fullscreen} onOpenChange={setFullscreen}>
        <DialogContent
          className={cn("p-0", fullscreen ? "min-w-11/12" : "max-w-[90vw]")}
        >
          <img
            src={a.url}
            alt={a.alt ?? ""}
            className="max-h-[90vh] w-full object-contain"
          />
        </DialogContent>
      </Dialog>
    </div>
  );
}

function diffLineVariant(line: string) {
  if (line.startsWith("+") && !line.startsWith("+++")) return "added";
  if (line.startsWith("-") && !line.startsWith("---")) return "removed";
  return "default";
}

function EmbedCode({
  code,
  language,
}: {
  code: string;
  language?: string | null;
}) {
  const lang = language?.trim() || "text";
  const isDiff =
    lang.toLowerCase() === "diff" || lang.toLowerCase() === "patch";
  const lines = useHighlightedCode(code, isDiff ? "diff" : lang);
  const rawLines = (code.endsWith("\n") ? code.slice(0, -1) : code).split("\n");

  return (
    <CodeBlock className="max-h-95">
      <CodeBlockActions>
        <CodeBlockCopyButton value={code} />
      </CodeBlockActions>
      <CodeBlockContent lineNumbers={!isDiff}>
        {lines.map((line, i) => (
          <CodeBlockLine
            key={i}
            variant={isDiff ? diffLineVariant(rawLines[i] ?? "") : "default"}
          >
            {line}
          </CodeBlockLine>
        ))}
      </CodeBlockContent>
    </CodeBlock>
  );
}

function ResourcePreview({ resource }: { resource: ApiCardResourceItem }) {
  if (resource.kind === "embed") {
    const e = resource as ApiEmbedResourceItem;
    return (
      <div className="flex h-full flex-col gap-2">
        <p className="font-medium">
          {e.title}
          {e.language ? ` (${e.language})` : ""}
        </p>
        {e.description && (
          <p className="text-xs text-muted-foreground">{e.description}</p>
        )}
        <EmbedCode code={e.code} language={e.language} />
      </div>
    );
  }

  const a = resource as ApiAssetResourceItem;
  if (a.kind === "image") {
    return <ImagePreview a={a} />;
  }

  return (
    <div className="space-y-2">
      <p className="font-medium">{resourceHumanId(a)}</p>
      {a.description && (
        <p className="text-muted-foreground">{a.description}</p>
      )}
      <p>
        <a
          href={a.url}
          target="_blank"
          rel="noreferrer"
          className="text-primary underline-offset-4 hover:underline"
        >
          Open {a.filename}
        </a>
      </p>
    </div>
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
