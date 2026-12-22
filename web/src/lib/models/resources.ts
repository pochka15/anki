import { z } from "zod";

export const apiResourceLinkSchema = z.object({
  id: z.string(),
  source: z.enum(["embedded", "asset"]),
});

export type ApiResourceLink = z.infer<typeof apiResourceLinkSchema>;

export const apiEmbedResourceSchema = z.object({
  id: z.string().optional(),
  kind: z.literal("embed"),
  title: z.string(),
  language: z.string().nullable().optional(),
  code: z.string(),
  description: z.string().nullable().optional(),
});

export const apiAssetResourceSchema = z.object({
  id: z.string().optional(),
  kind: z.enum(["image", "pdf", "code", "file"]),
  filename: z.string(),
  extension: z.string(),
  alt: z.string().nullable().optional(),
  description: z.string().nullable().optional(),
});

export type ApiEmbedResource = z.infer<typeof apiEmbedResourceSchema>;
export type ApiAssetResource = z.infer<typeof apiAssetResourceSchema>;
