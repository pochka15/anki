export interface ApiEmbedResponse {
  id: string;
  title: string;
  language: string | null;
  code: string;
  description: string | null;
}

export interface ApiCreateEmbedRequest {
  title: string;
  language?: string | null;
  code: string;
  description?: string | null;
}
