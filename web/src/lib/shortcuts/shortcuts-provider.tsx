import { type ReactNode, useCallback, useEffect, useMemo, useRef } from "react";
import type { KeyHandler, KnownShortcutsListener } from "./shortcuts-glue";
import { ShortcutsContext } from "./shortcuts-context";
import { shortcutsPriorities } from "./shortcuts-priorities";
import { useShortcutsStore } from "./shortcuts-store";
import { getKeysCombo } from "./shortcuts-utils";

export function ShortcutsProvider({ children }: { children: ReactNode }) {
  const handlersRef = useRef<Map<KnownShortcutsListener, KeyHandler>>(
    new Map()
  );
  const listenersRef = useRef<Set<KnownShortcutsListener>>(new Set());
  const sortedRef = useRef<KnownShortcutsListener[]>([]);
  const setActiveListeners = useShortcutsStore((s) => s.setActiveListeners);

  const register = useCallback(
    (name: KnownShortcutsListener, handler: KeyHandler) => {
      handlersRef.current.set(name, handler);
      if (!listenersRef.current.has(name)) {
        listenersRef.current.add(name);
        sortedRef.current = [...listenersRef.current].sort(
          (a, b) => shortcutsPriorities[a] - shortcutsPriorities[b]
        );
        setActiveListeners(sortedRef.current);
      }
    },
    [setActiveListeners]
  );

  const unregister = useCallback(
    (name: KnownShortcutsListener) => {
      handlersRef.current.delete(name);
      if (listenersRef.current.has(name)) {
        listenersRef.current.delete(name);
        sortedRef.current = [...listenersRef.current].sort(
          (a, b) => shortcutsPriorities[a] - shortcutsPriorities[b]
        );
        setActiveListeners(sortedRef.current);
      }
    },
    [setActiveListeners]
  );

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement;
      if (
        target.tagName === "INPUT" ||
        target.tagName === "TEXTAREA" ||
        target.isContentEditable
      )
        return;

      const combo = getKeysCombo(event);
      sortedRef.current.find((name) => {
        const handler = handlersRef.current.get(name);
        return handler?.(combo, event);
      });
    };

    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  }, []);

  const value = useMemo(
    () => ({ register, unregister }),
    [register, unregister]
  );

  return (
    <ShortcutsContext.Provider value={value}>
      {children}
    </ShortcutsContext.Provider>
  );
}
