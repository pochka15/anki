package lev1.lev2.anki.embed

import java.util.*

data class EmbedItemData(
  val id: UUID,
  val title: String,
  val language: String?,
  val code: String,
  val description: String?,
)

data class EmbedsResponse(val items: List<EmbedItemData>)

fun Embed.toData() = EmbedItemData(
  id = id,
  title = title,
  language = language,
  code = code,
  description = description,
)

