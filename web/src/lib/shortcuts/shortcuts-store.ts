import { create } from "zustand";
import { immer } from "zustand/middleware/immer";
import type { KnownShortcutsListener } from "./shortcuts-glue";

interface ShortcutsState {
  activeListeners: KnownShortcutsListener[];
  setActiveListeners: (listeners: KnownShortcutsListener[]) => void;
}

export const useShortcutsStore = create<ShortcutsState>()(
  immer((set) => ({
    activeListeners: [],
    setActiveListeners: (listeners) =>
      set((state) => {
        state.activeListeners = listeners;
      }),
  }))
);
