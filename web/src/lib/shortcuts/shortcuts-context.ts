import { createContext } from "react";
import type { KeyHandler, KnownShortcutsListener } from "./shortcuts-glue";

export type ShortcutsContextValue = {
  register: (name: KnownShortcutsListener, handler: KeyHandler) => void;
  unregister: (name: KnownShortcutsListener) => void;
};

export const ShortcutsContext = createContext<ShortcutsContextValue | null>(
  null
);
