/**
 * Mirrors CardSerialization.kt.
 *
 * File format:
 *   {cardId}
 *
 *   ----------
 *
 *   {questionText}
 *
 *   ----------
 *
 *   {answerText}
 *
 *   ----------
 *
 *   {source};{id};{title}
 *   ...
 */

import type { ApiResourceLink } from "@/lib/models/resources";

const SEP = "----------";

export interface ParsedCard {
  cardId: string;
  questionText: string;
  answerText: string;
  resourceLinks: ApiResourceLink[];
}

export function parseCardId(content: string): string | null {
  return content.split("\n")[0]?.trim() || null;
}

export function parseResourceLinks(section: string): ApiResourceLink[] {
  return section
    .split("\n")
    .map((l) => l.trim())
    .filter((l) => l.length > 0 && !l.startsWith("//"))
    .flatMap((line) => {
      const parts = line.split(";");
      if (parts.length < 2) return [];
      const source = parts[0]?.trim();
      if (source !== "embedded" && source !== "asset") return [];
      const id = parts[1]?.trim();
      if (!id) return [];
      return [{ id, source } satisfies ApiResourceLink];
    });
}

export function parseCard(content: string): ParsedCard | null {
  const parts = content.split(SEP);
  if (parts.length < 3) return null;
  const cardId = parts[0]?.trim();
  if (!cardId) return null;
  return {
    cardId,
    questionText: parts[1]?.trim() ?? "",
    answerText: parts[2]?.trim() ?? "",
    resourceLinks: parts.length > 3 ? parseResourceLinks(parts[3]) : [],
  };
}
