import { useShortcuts } from "./use-shortcuts";

export function useEditorShortcutsLock(active: boolean) {
  useShortcuts({ name: "textEditor", enabled: active, keys: () => true });
}
