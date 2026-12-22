package lev1.lev2.anki.asset

import java.util.*

data class AssetItemData(
  val id: UUID,
  val s3Key: String,
  val filename: String,
  val extension: String,
  val alt: String?,
  val description: String?,
)

data class AssetsResponse(val items: List<AssetItemData>)

data class PresignedUrlResponse(val url: String)

fun Asset.toItemData() = AssetItemData(
  id = id,
  s3Key = s3Key,
  filename = filename,
  extension = extension,
  alt = alt,
  description = description,
)
