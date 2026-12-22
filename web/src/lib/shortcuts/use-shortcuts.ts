import { useContext, useEffect, useEffectEvent } from "react";
import { ShortcutsContext } from "./shortcuts-context";
import type { KeyHandler, KnownShortcutsListener } from "./shortcuts-glue";

interface UseShortcutsOptions {
  name: KnownShortcutsListener;
  enabled: boolean;
  keys: KeyHandler;
}

/**
 * Registers a keyboard shortcut handler with the priority system.
 *
 * `keys` can be defined inline — the hook internally uses `useEffectEvent`
 * so the registered handler always sees fresh closure values without
 * re-registering on every render.
 */
export const useShortcuts = ({ name, enabled, keys }: UseShortcutsOptions) => {
  const ctx = useContext(ShortcutsContext);
  if (!ctx)
    throw new Error("useShortcuts must be used within ShortcutsProvider");
  const { register, unregister } = ctx;
  const onKey = useEffectEvent((key: string, event: KeyboardEvent) =>
    keys(key, event)
  );

  useEffect(() => {
    if (!enabled) {
      unregister(name);
      return;
    }
    register(name, (key, event) => onKey(key, event));
    return () => unregister(name);
  }, [name, enabled, register, unregister]);
};
