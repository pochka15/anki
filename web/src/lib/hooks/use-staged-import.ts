import { BASE_URL } from "@/lib/api/client";
import type { ApiStagedImportState } from "@/lib/api/endpoints";
import { useEffect, useState } from "react";

/** Live view of what the bridge file stages for import, or null when nothing importable is staged. */
export const useStagedImport = () => {
  const [staged, setStaged] = useState<ApiStagedImportState | null>(null);

  useEffect(() => {
    const source = new EventSource(
      `${BASE_URL}/api/cards/staged-import/stream`
    );
    source.addEventListener("staged", (e) => {
      try {
        const state = JSON.parse(e.data) as ApiStagedImportState;
        setStaged(state.cardCount > 0 ? state : null);
      } catch {
        setStaged(null);
      }
    });
    return () => source.close();
  }, []);

  return staged;
};
