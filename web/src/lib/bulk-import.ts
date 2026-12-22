import { z } from "zod";

const importedCardSchema = z.object({
  questionText: z.string(),
  answerText: z.string(),
});

const importedJsonSchema = z.object({
  cards: z.array(importedCardSchema),
});

export type ImportedJson = z.infer<typeof importedJsonSchema>;
export type ImportedCard = z.infer<typeof importedCardSchema>;

const BACKTICKS = "```";

export const IMPORT_PROMPT = `Generates Anki cards in JSON format. Use the following format:
${BACKTICKS}json
{
  "cards": [
    {
      "questionText": "...",
      "answerText": "..."
    }
  ]
}
${BACKTICKS}

You can add line breaks in the question and answer text using \\n. Use markdown syntax rarely, because I read it as a plain text anyway.

Make sure to include at least 5 cards in your response. Each card should be unique and cover different topics.

You can reference resources using [[resource_name]] syntax in questions or answers. Resources are files available in a ~/Desktop/anki directory and should be referenced without file extensions. If a referenced resource doesn't exist, it will cause an error.`;

const REFERENCE_REGEX = /\[\[([^\]]+)]]/g;

export function parseBulkJson(rawContent: string): ImportedJson | null {
  try {
    const parsed = JSON.parse(rawContent);
    const result = importedJsonSchema.safeParse(parsed);
    if (!result.success) return null;
    return result.data;
  } catch {
    return null;
  }
}

export function extractHumanIds(cards: ImportedCard[]): string[] {
  const ids = new Set<string>();
  for (const card of cards) {
    for (const text of [card.questionText, card.answerText]) {
      for (const match of text.matchAll(REFERENCE_REGEX)) {
        if (match[1]) ids.add(match[1]);
      }
    }
  }
  return [...ids];
}

export function getBulkImportFileStatus(
  content: string,
  parsed: ImportedJson | null
): string {
  if (!content) return "No edit file found";
  if (!parsed) return "Invalid cards JSON";
  return `${parsed.cards.length} card${parsed.cards.length === 1 ? "" : "s"} ready`;
}

export function getBulkImportResourceState(
  parsed: ImportedJson | null,
  availableNames: Iterable<string>
) {
  const humanIds = parsed ? extractHumanIds(parsed.cards) : [];
  const available = new Set(availableNames);
  const missingIds = humanIds.filter((id) => !available.has(id));

  const resourceStatus =
    humanIds.length === 0
      ? "No resources referenced"
      : missingIds.length === 0
        ? `All ${humanIds.length} resource${humanIds.length === 1 ? "" : "s"} found`
        : `Missing: ${missingIds.slice(0, 3).join(", ")}${missingIds.length > 3 ? ` +${missingIds.length - 3} more` : ""}`;

  return { humanIds, missingIds, resourceStatus };
}

export function getSuggestedCollectionName(fileName: string): string {
  return fileName.replace(/\.json$/i, "").trim();
}
