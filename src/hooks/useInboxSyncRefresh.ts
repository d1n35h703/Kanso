import { useEffect, useRef } from "react";

/**
 * Re-runs `onSynced` whenever background or manual Telegram sync completes
 * (`hub:inbox-synced`), keeping media, bookmark, and project pages live.
 */
export function useInboxSyncRefresh(onSynced: () => void) {
  const callbackRef = useRef(onSynced);
  callbackRef.current = onSynced;

  useEffect(() => {
    const handler = () => {
      callbackRef.current();
    };
    window.addEventListener("hub:inbox-synced", handler);
    window.addEventListener("hub:library-updated", handler);
    return () => {
      window.removeEventListener("hub:inbox-synced", handler);
      window.removeEventListener("hub:library-updated", handler);
    };
  }, []);
}
