// Keep in sync with `references()` in repl/src/engine/agent.rs and `REFERENCE_REGEX` in BulkCardService.kt.
const REFERENCE_REGEX = /\[\[([^\]]+)]]/g;

export const extractReferences = (text: string): string[] =>
  Array.from(text.matchAll(REFERENCE_REGEX), (match) => match[1]);
