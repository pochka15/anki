import type { ApiEditSession } from "@/lib/models/edit-session";

export function EditSessionBadge({
  session,
  position,
}: {
  session: ApiEditSession | null;
  position?: number;
}) {
  if (!session) return null;
  return (
    <span className="rounded-md border bg-muted px-2 py-0.5 text-xs text-muted-foreground">
      editing in {session.owner}
      {position ? ` · #${position}` : ""}
    </span>
  );
}
