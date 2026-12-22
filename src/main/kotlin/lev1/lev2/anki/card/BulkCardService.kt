package lev1.lev2.anki.card

import lev1.lev2.anki.AnkiProperties
import lev1.lev2.anki.asset.AssetService
import lev1.lev2.anki.collection.CollectionRepository
import lev1.lev2.anki.embed.CreateEmbedRequest
import lev1.lev2.anki.embed.EmbedService
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.annotation.Transactional
import org.springframework.web.server.ResponseStatusException
import tools.jackson.databind.ObjectMapper
import java.util.*

data class BulkCardItem(val questionText: String, val answerText: String)
data class BulkCardsJson(val cards: List<BulkCardItem>)
data class BulkImportRequest(val collectionId: UUID, val content: String? = null)
data class BulkResourcesResponse(val names: List<String>)

/** What the edit file currently stages for import; [cardCount] 0 means nothing importable. */
data class StagedImportState(
  val cardCount: Int = 0,
  val missingResources: List<String> = emptyList(),
  val fingerprint: String = "",
)

@Service
class BulkCardService(
  private val ankiProperties: AnkiProperties,
  private val collectionRepository: CollectionRepository,
  private val cardRepository: CardRepository,
  private val embedService: EmbedService,
  private val assetService: AssetService,
  private val objectMapper: ObjectMapper,
) {
  companion object {
    private val IMAGE_EXTENSIONS = setOf("jpg", "jpeg", "png", "gif", "webp", "bmp", "svg")
    private val REFERENCE_REGEX = Regex("""\[\[([^]]+)]]""")
  }

  fun listBulkResources(): BulkResourcesResponse {
    val dir = ankiProperties.bulkResourcesDir()
    val names = dir.listFiles()?.map { it.nameWithoutExtension } ?: emptyList()
    return BulkResourcesResponse(names = names)
  }

  fun stagedImport(): StagedImportState {
    val file = ankiProperties.localFile()
    val content = try {
      if (file.isFile) file.readText() else return StagedImportState()
    } catch (_: Exception) {
      return StagedImportState()
    }
    val json = try {
      objectMapper.readValue(content, BulkCardsJson::class.java)
    } catch (_: Exception) {
      return StagedImportState()
    }
    if (json.cards.isEmpty()) return StagedImportState()

    val referenced = json.cards
      .flatMap { REFERENCE_REGEX.findAll("${it.questionText} ${it.answerText}").map { m -> m.groupValues[1] } }
      .toCollection(linkedSetOf())
    val available = listBulkResources().names.toSet()
    return StagedImportState(
      cardCount = json.cards.size,
      missingResources = referenced.filter { it !in available },
      fingerprint = content.hashCode().toString(),
    )
  }

  @Transactional
  fun bulkImport(req: BulkImportRequest): CardsResponse {
    val collection = collectionRepository.findByIdOrNull(req.collectionId)
      ?: throw ResponseStatusException(HttpStatus.NOT_FOUND, "Collection not found")

    val content = req.content ?: readEditFileContent()
    val json = objectMapper.readValue(content, BulkCardsJson::class.java)

    val referencedIds = json.cards
      .flatMap { REFERENCE_REGEX.findAll("${it.questionText} ${it.answerText}").map { m -> m.groupValues[1] } }
      .toSet()

    val bulkDir = ankiProperties.bulkResourcesDir()
    val filesByHumanId = (bulkDir.listFiles() ?: emptyArray()).associateBy { it.nameWithoutExtension }

    val resourceMap = mutableMapOf<String, ResourceLink>()
    for (humanId in referencedIds) {
      val file = filesByHumanId[humanId] ?: continue
      val ext = file.extension.lowercase()
      val link = if (ext in IMAGE_EXTENSIONS) {
        ResourceLink(id = assetService.upload(file).id, source = ResourceSource.ASSET)
      } else {
        ResourceLink(
          id = embedService.create(
            CreateEmbedRequest(title = humanId, code = file.readText(), language = ext.ifEmpty { null })
          ).id,
          source = ResourceSource.EMBEDDED,
        )
      }
      resourceMap[humanId] = link
    }

    val maxSortOrder = cardRepository.findByCollectionIdOrderBySortOrderAsc(req.collectionId)
      .maxOfOrNull { it.sortOrder } ?: 0

    val savedCards = json.cards.mapIndexed { index, item: BulkCardItem ->
      val links = REFERENCE_REGEX.findAll("${item.questionText} ${item.answerText}")
        .mapNotNull { match -> resourceMap[match.groupValues[1]] }
        .toList()
      cardRepository.save(
        Card(
          collection = collection,
          questionText = item.questionText,
          answerText = item.answerText,
          resourceLinks = links,
          sortOrder = maxSortOrder + index + 1,
        )
      )
    }

    return CardsResponse(savedCards.map { card -> card.toCardItemData() })
  }

  private fun readEditFileContent(): String {
    val editFile = ankiProperties.localFile()
    if (!editFile.exists()) throw ResponseStatusException(HttpStatus.BAD_REQUEST, "Edit file not found")
    return editFile.readText()
  }
}
