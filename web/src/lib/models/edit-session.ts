export interface ApiEditSession {
  cardId: string;
  startedAt: string;
}

export interface ApiEditSessionResponse {
  session: ApiEditSession | null;
}
