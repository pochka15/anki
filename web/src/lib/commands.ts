import type { ApiPlanRepetitionRequest } from "@/lib/models/repetitions";

export type ParsedCommand =
  { type: "delete" } | { type: "repeat"; req: ApiPlanRepetitionRequest };

export const COMMAND_HELP = [
  { usage: "delete", description: "delete this collection" },
  { usage: "repeat in <days>", description: "plan the next repetition round" },
  {
    usage: "repeat auto",
    description: "plan it by round (2, 7, 14, then 30 days)",
  },
] as const;

export function parseCommand(input: string): ParsedCommand | null {
  const text = input.trim().replace(/\s+/g, " ");
  if (text === "delete") return { type: "delete" };
  if (text === "repeat auto") return { type: "repeat", req: { auto: true } };
  const match = /^repeat in (\d+)$/.exec(text);
  if (match) {
    const inDays = Number(match[1]);
    if (inDays >= 1) return { type: "repeat", req: { inDays } };
  }
  return null;
}
