export interface ApiRepetitionItemData {
  collectionId: string;
  collectionName: string;
  round: number;
  nextRepeatOn: string;
}

export interface ApiRepetitionsResponse {
  items: ApiRepetitionItemData[];
}

export interface ApiPlanRepetitionRequest {
  inDays?: number;
  auto?: boolean;
}

export interface ApiUpdateRepetitionRequest {
  round?: number;
  nextRepeatOn?: string;
}
