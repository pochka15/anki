export type ApiEditOwner = "cli" | "web";

export interface ApiEditSession {
  cardId: string;
  owner: ApiEditOwner;
  startedAt: string;
}

export interface ApiEditSessionResponse {
  session: ApiEditSession | null;
}

export interface ApiEditConflictResponse {
  message: string;
  session: ApiEditSession;
}
