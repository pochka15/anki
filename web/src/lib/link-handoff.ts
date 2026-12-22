import { toast } from "sonner";

const COLLECTION_PATH = /^\/collections\/[0-9a-f-]{36}(\/study)?\/?$/i;

export const parseAnkiLink = (text: string, origin: string): URL | null => {
  try {
    const url = new URL(text.trim());
    if (url.origin !== origin || !COLLECTION_PATH.test(url.pathname)) {
      return null;
    }
    return url;
  } catch {
    return null;
  }
};

/** The REPL hands cards over as a page link; `?card=<n>` is the card's 1-based position. */
export async function copyPageLink() {
  try {
    await navigator.clipboard.writeText(window.location.href);
    toast.success("Link copied");
  } catch (e) {
    toast.error("Could not copy the link", {
      description: e instanceof Error ? e.message : undefined,
    });
  }
}

export async function openLinkFromClipboard() {
  let text: string;
  try {
    text = await navigator.clipboard.readText();
  } catch (e) {
    toast.error("Could not read the clipboard", {
      description: e instanceof Error ? e.message : undefined,
    });
    return;
  }
  const url = parseAnkiLink(text, window.location.origin);
  if (!url) {
    toast.error("Clipboard is not an anki link");
    return;
  }
  // A full load: the page reads `?card=` once on mount, and the link may point into another collection.
  window.location.assign(url.href);
}
