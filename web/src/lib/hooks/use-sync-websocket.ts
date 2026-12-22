import type { ApiEditOwner } from "@/lib/models/edit-session";
import { useEffect, useEffectEvent, useRef, useState } from "react";

export type WsStatus = "connecting" | "open" | "closed" | "error";

export type SyncWsMessage =
  | { type: "pong" }
  | { type: "sync"; cardId: string | undefined }
  | { type: "session-started"; owner: ApiEditOwner; cardId: string }
  | { type: "session-ended" };

type UseSyncWebsocketOptions = {
  url: string;
  onSync?: (cardId: string | undefined) => void;
  onSession?: (
    event: Extract<SyncWsMessage, { type: "session-started" | "session-ended" }>
  ) => void;
  pingIntervalMs?: number;
  pongTimeoutMs?: number;
};

/** Wire format: `pong`, `sync <cardId>`, `session:started <owner> <cardId>`, `session:ended`. */
export const parseWsMessage = (raw: string): SyncWsMessage | undefined => {
  const [head, ...rest] = raw.trim().split(/\s+/);
  switch (head) {
    case "pong":
      return { type: "pong" };
    case "sync":
      return { type: "sync", cardId: rest[0] };
    case "session:started": {
      const [owner, cardId] = rest;
      if ((owner !== "cli" && owner !== "web") || !cardId) return undefined;
      return { type: "session-started", owner, cardId };
    }
    case "session:ended":
      return { type: "session-ended" };
    default:
      return undefined;
  }
};

export const useSyncWebsocket = ({
  url,
  onSync,
  onSession,
  pingIntervalMs = 5000,
  pongTimeoutMs = 15000,
}: UseSyncWebsocketOptions) => {
  const [status, setStatus] = useState<WsStatus>("connecting");
  const [isPongHealthy, setIsPongHealthy] = useState(false);
  const lastPongAtRef = useRef<number | null>(null);
  const handleSync = useEffectEvent((cardId: string | undefined) =>
    onSync?.(cardId)
  );
  const handleSession = useEffectEvent(
    (
      event: Extract<
        SyncWsMessage,
        { type: "session-started" | "session-ended" }
      >
    ) => onSession?.(event)
  );

  useEffect(() => {
    let pingTimer: number | null = null;
    const ws = new WebSocket(url);
    // eslint-disable-next-line react-hooks/set-state-in-effect
    setStatus("connecting");
    setIsPongHealthy(false);

    ws.onopen = () => {
      setStatus("open");
      pingTimer = window.setInterval(() => {
        if (ws.readyState !== WebSocket.OPEN) return;
        ws.send("ping");

        const lastPong = lastPongAtRef.current;
        setIsPongHealthy(
          lastPong !== null && Date.now() - lastPong <= pongTimeoutMs
        );
      }, pingIntervalMs);
    };

    ws.onmessage = (event) => {
      const message = parseWsMessage(String(event.data ?? ""));
      if (!message) return;

      if (message.type === "sync") {
        handleSync(message.cardId);
      } else if (message.type === "pong") {
        lastPongAtRef.current = Date.now();
        setIsPongHealthy(true);
      } else {
        handleSession(message);
      }
    };

    ws.onerror = () => {
      setStatus("error");
      setIsPongHealthy(false);
    };

    ws.onclose = () => {
      setStatus("closed");
      setIsPongHealthy(false);
    };

    return () => {
      if (pingTimer) window.clearInterval(pingTimer);
      ws.close();
    };
  }, [url, pingIntervalMs, pongTimeoutMs]);

  return { status, isPongHealthy };
};
