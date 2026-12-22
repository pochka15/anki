package lev1.lev2.anki.card

import lev1.lev2.anki.asset.Asset
import lev1.lev2.anki.embed.Embed
import java.util.*

data class ParsedCard(
  val cardId: UUID,
  val questionText: String,
  val answerText: String,
  val resourceLinks: List<ResourceLink>,
)

object CardSerialization {

  private const val SEP = "----------"

  fun serialize(card: Card, embeds: List<Embed>, assets: List<Asset>): String = buildString {
    append(card.id)
    append("\n\n$SEP\n\n")
    append(card.questionText)
    append("\n\n$SEP\n\n")
    append(card.answerText)
    append("\n\n$SEP\n\n")
    if (card.resourceLinks.isNotEmpty()) {
      card.resourceLinks.forEach { link ->
        val source = link.source.name.lowercase()
        val title = when (link.source) {
          ResourceSource.EMBEDDED -> embeds.find { it.id == link.id }?.title ?: ""
          ResourceSource.ASSET -> assets.find { it.id == link.id }?.filename?.substringBeforeLast('.') ?: ""
        }
        appendLine("$source;${link.id};$title")
      }
    }
  }

  fun parseCardId(content: String): UUID? =
    content.lineSequence().firstOrNull()?.trim()?.let { runCatching { UUID.fromString(it) }.getOrNull() }

  fun parse(content: String): ParsedCard? {
    val parts = content.split(SEP)
    if (parts.size < 3) return null
    val cardId = runCatching { UUID.fromString(parts[0].trim()) }.getOrNull() ?: return null
    return ParsedCard(
      cardId = cardId,
      questionText = parts[1].trim(),
      answerText = parts[2].trim(),
      resourceLinks = if (parts.size > 3) parseResourceLinks(parts[3]) else emptyList(),
    )
  }

  fun parseResourceLinks(section: String): List<ResourceLink> =
    section.lines()
      .map { it.trim() }
      .filter { it.isNotEmpty() && !it.startsWith("//") }
      .mapNotNull { line ->
        val parts = line.split(";", limit = 3)
        if (parts.size < 2) return@mapNotNull null
        val source = when (parts[0]) {
          "embedded" -> ResourceSource.EMBEDDED
          "asset" -> ResourceSource.ASSET
          else -> return@mapNotNull null
        }
        val id = runCatching { UUID.fromString(parts[1]) }.getOrNull() ?: return@mapNotNull null
        ResourceLink(id = id, source = source)
      }

  fun appendResourceLine(content: String, title: String, kind: String, resourceId: UUID): String {
    val updated = content.replaceFirst("$$", "[[$title]]")
    return "$updated$kind;$resourceId;$title\n"
  }
}
