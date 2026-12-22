export interface ApiAssetItemData {
  id: string;
  s3Key: string;
  filename: string;
  extension: string;
  alt: string | null;
  description: string | null;
}

export interface ApiAssetsResponse {
  items: ApiAssetItemData[];
}

export interface ApiPresignedUrlResponse {
  url: string;
}
