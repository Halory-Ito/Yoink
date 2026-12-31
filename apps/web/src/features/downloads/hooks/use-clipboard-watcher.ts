import { useEffect, useRef, useState } from "react";
import { extractClipboardUrl } from "../utils/clipboard";

export function useClipboardWatcher(enabled: boolean) {
  const [detectedUrl, setDetectedUrl] = useState<string | null>(null);
  const lastSeenRef = useRef<string>("");

  useEffect(() => {
    if (!enabled || !navigator.clipboard?.readText) return;
    async function inspectClipboard() {
      try {
        const candidate = extractClipboardUrl(await navigator.clipboard.readText());
        if (!candidate || candidate === lastSeenRef.current) return;
        lastSeenRef.current = candidate;
        setDetectedUrl(candidate);
      } catch {
        // Ignore clipboard permission denials cleanly.
      }
    }
    window.addEventListener("focus", inspectClipboard);
    return () => window.removeEventListener("focus", inspectClipboard);
  }, [enabled]);

  return {
    clipboardUrl: enabled ? detectedUrl : null,
    dismissClipboard: () => setDetectedUrl(null),
  };
}
