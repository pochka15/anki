package lev1.lev2.anki.card

import lev1.lev2.anki.asset.Asset
import lev1.lev2.anki.embed.Embed
import java.time.Instant
import java.util.*

data class CardItemData(
  val id: UUID,
  val collectionId: UUID,
  val questionText: String,
  val answerText: String,
  val resourceLinks: List<ResourceLink>,
  val sortOrder: Int,
  val createdAt: Instant,
  val updatedAt: Instant,
)

data class CardsResponse(val items: List<CardItemData>)

sealed class CardResourceItem {
  abstract val kind: String
  abstract val id: UUID
}

data class EmbedResourceItem(
  override val id: UUID,
  override val kind: String = "embed",
  val title: String,
  val language: String?,
  val code: String,
  val description: String?,
) : CardResourceItem()

data class AssetResourceItem(
  override val id: UUID,
  override val kind: String,   // "image", "pdf", "code", "file" — derived from asset extension
  val url: String,
  val filename: String,
  val extension: String,
  val alt: String?,
  val description: String?,
) : CardResourceItem()

data class CardResourcesResponse(
  val items: List<CardResourceItem>,
)

private val IMAGE_EXTENSIONS = setOf("jpg", "jpeg", "png", "gif", "webp", "svg", "bmp")

fun String.toAssetKind(): String = when (lowercase()) {
  in IMAGE_EXTENSIONS -> "image"
  "kt", "java", "ts", "tsx", "js", "py", "go", "rs", "json", "yaml", "yml", "sh", "md" -> "code"
  else -> "file"
}

fun Card.toCardItemData() = CardItemData(
  id = id,
  collectionId = collection.id,
  questionText = questionText,
  answerText = answerText,
  resourceLinks = resourceLinks,
  sortOrder = sortOrder,
  createdAt = createdAt,
  updatedAt = updatedAt,
)

fun Embed.toEmbedResourceItem() = EmbedResourceItem(
  id = id,
  title = title,
  language = language,
  code = code,
  description = description,
)

fun Asset.toAssetResourceItem(presignedUrl: String) = AssetResourceItem(
  id = id,
  kind = extension.toAssetKind(),
  url = presignedUrl,
  filename = filename,
  extension = extension,
  alt = alt,
  description = description,
)