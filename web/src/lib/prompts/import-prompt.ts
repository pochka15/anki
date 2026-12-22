const BACKTICKS = "```";

export interface ImportPromptOptions {
  minCards?: number;
  includeResourcesNote?: boolean;
  includeMermaid?: boolean;
  /** When set, frames the prompt as a multi-collection request. */
  collectionNames?: string[];
}

const formatBlock =
  () => `Generates Anki cards in JSON format. Use the following format:
${BACKTICKS}json
{
  "cards": [
    {
      "questionText": "...",
      "answerText": "..."
    }
  ]
}
${BACKTICKS}`;

const lineBreaksNote = () =>
  `You can add line breaks in the question and answer text using \\n. Use markdown syntax rarely, because I read it as a plain text anyway.`;

const minCardsNote = (min: number) =>
  `Make sure to include at least ${min} cards in your response. Each card should be unique and cover different topics.`;

const resourcesNote = () =>
  `You can reference resources using [[resource_name]] syntax in questions or answers. Resources are files available in a ~/Desktop/anki directory and should be referenced without file extensions. If a referenced resource doesn't exist, it will cause an error.`;

const mermaidNote = () =>
  `I have mmdc (mermaid-cli) installed. Feel free to generate a diagram as a Mermaid file, save it as a resource with a descriptive name, and reference it with [[resource_name]] the same way as any other resource.`;

const multiCollectionNote = (collectionNames: string[]) => {
  const list = collectionNames.filter(Boolean);
  const framing =
    list.length > 0
      ? `Generate a separate JSON file per collection for: ${list.join(", ")}.`
      : `Generate a separate JSON file per collection — one topic per file.`;
  return `${framing} Reply with one fenced code block per file, each preceded by the intended file name.`;
};

export function buildImportPrompt(options: ImportPromptOptions = {}): string {
  const {
    minCards = 5,
    includeResourcesNote = true,
    includeMermaid = false,
    collectionNames,
  } = options;

  const sections = [formatBlock(), lineBreaksNote(), minCardsNote(minCards)];
  if (includeResourcesNote) sections.push(resourcesNote());
  if (includeMermaid) sections.push(mermaidNote());
  if (collectionNames) sections.push(multiCollectionNote(collectionNames));
  return sections.join("\n\n");
}
