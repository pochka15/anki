import { getEditSession } from "@/lib/api/endpoints";
import { useSyncWebsocket } from "@/lib/hooks/use-sync-websocket";
import type { ApiEditSession } from "@/lib/models/edit-session";
import { invalidateAll } from "@/lib/query-client/query-client";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";

const WS_URL =
  (import.meta.env.VITE_WS_URL as string | undefined) ??
  `${location.protocol === "https:" ? "wss" : "ws"}://${location.host}/ws/sync`;

const SESSION_KEY = ["edit-session"] as const;
const SYNCED_FLASH_MS = 1200;

/** Mirrors the backend's edit session. WebSocket events only change what is shown, never save card content. */
export function useEditSession() {
  const queryClient = useQueryClient();
  const { data } = useQuery({
    queryKey: SESSION_KEY,
    queryFn: getEditSession,
    staleTime: Infinity,
  });
  const session = data?.session ?? null;

  const [syncedCardId, setSyncedCardId] = useState<string | null>(null);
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
      if (event.type === "session-ended") {
        setSession(null);
        return;
      }
      setSession({
        cardId: event.cardId,
        owner: event.owner,
        startedAt: new Date().toISOString(),
      });
    },
  });

  return {
    session,
    syncedCardId,
    wsStatus,
    isPongHealthy,
  };
}
