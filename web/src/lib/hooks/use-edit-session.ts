import { ApiError } from "@/lib/api/client";
import {
  endEditSession,
  getEditSession,
  startCardEdit,
} from "@/lib/api/endpoints";
import { useSyncWebsocket } from "@/lib/hooks/use-sync-websocket";
import type {
  ApiEditConflictResponse,
  ApiEditSession,
} from "@/lib/models/edit-session";
import { invalidateAll } from "@/lib/query-client/query-client";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";

const WS_URL =
  (import.meta.env.VITE_WS_URL as string | undefined) ??
  `${location.protocol === "https:" ? "wss" : "ws"}://${location.host}/ws/sync`;

const SESSION_KEY = ["edit-session"] as const;
const SYNCED_FLASH_MS = 1200;

export interface PendingTakeover {
  cardId: string;
  holder: ApiEditSession;
}

/** Mirrors the backend's edit session. WebSocket events only change what is shown, never save card content. */
export function useEditSession() {
  const queryClient = useQueryClient();
  const { data } = useQuery({
    queryKey: SESSION_KEY,
    queryFn: getEditSession,
    staleTime: Infinity,
  });
  const session = data?.session ?? null;
  const sessionRef = useRef(session);
  useEffect(() => {
    sessionRef.current = session;
  }, [session]);

  const [syncedCardId, setSyncedCardId] = useState<string | null>(null);
  const [pendingTakeover, setPendingTakeover] =
    useState<PendingTakeover | null>(null);
  const syncTimeoutRef = useRef<number | null>(null);

  useEffect(
    () => () => {
      if (syncTimeoutRef.current) window.clearTimeout(syncTimeoutRef.current);
    },
    []
  );

  const setSession = (next: ApiEditSession | null) =>
    queryClient.setQueryData(SESSION_KEY, { session: next });

  const { status: wsStatus, isPongHealthy } = useSyncWebsocket({
    url: WS_URL,
    onSync: (cardId) => {
      // The backend already saved the file to the card: just refetch and flash.
      void invalidateAll();
      if (!cardId) return;
      setSyncedCardId(cardId);
      if (syncTimeoutRef.current) window.clearTimeout(syncTimeoutRef.current);
      syncTimeoutRef.current = window.setTimeout(() => {
        setSyncedCardId((prev) => (prev === cardId ? null : prev));
        syncTimeoutRef.current = null;
      }, SYNCED_FLASH_MS);
    },
    onSession: (event) => {
      const previous = sessionRef.current;
      if (event.type === "session-ended") {
        setSession(null);
        return;
      }
      if (previous?.owner === "web" && event.owner !== "web") {
        toast.info(`Editing was taken over by ${event.owner}`);
      }
      setSession({
        cardId: event.cardId,
        owner: event.owner,
        startedAt: new Date().toISOString(),
      });
    },
  });

  const start = async (cardId: string, takeover = false) => {
    try {
      await startCardEdit(cardId, { owner: "web", takeover });
      setSession({
        cardId,
        owner: "web",
        startedAt: new Date().toISOString(),
      });
    } catch (e) {
      if (e instanceof ApiError && e.status === 409) {
        const conflict = JSON.parse(e.body) as ApiEditConflictResponse;
        setPendingTakeover({ cardId, holder: conflict.session });
        return;
      }
      toast.error("Could not start editing", {
        description: e instanceof Error ? e.message : undefined,
      });
    }
  };

  const end = async () => {
    try {
      await endEditSession();
      setSession(null);
    } catch (e) {
      toast.error("Could not stop editing", {
        description: e instanceof Error ? e.message : undefined,
      });
    }
  };

  const confirmTakeover = () => {
    const pending = pendingTakeover;
    setPendingTakeover(null);
    if (pending) void start(pending.cardId, true);
  };

  return {
    session,
    syncedCardId,
    pendingTakeover,
    confirmTakeover,
    cancelTakeover: () => setPendingTakeover(null),
    start,
    end,
    wsStatus,
    isPongHealthy,
  };
}
