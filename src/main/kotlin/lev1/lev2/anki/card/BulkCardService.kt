package lev1.lev2.anki.card

import lev1.lev2.anki.asset.AssetService
import lev1.lev2.anki.collection.CollectionRepository
import lev1.lev2.anki.embed.CreateEmbedRequest
import lev1.lev2.anki.embed.EmbedService
import lev1.lev2.anki.settings.SettingsService
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.annotation.Transactional
import org.springframework.web.server.ResponseStatusException
import tools.jackson.databind.ObjectMapper
import java.io.File
import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException
import java.util.*

data class BulkCardItem(val questionText: String, val answerText: String)
data class BulkCardsJson(val cards: List<BulkCardItem>)
data class BulkImportRequest(val collectionId: UUID, val content: String? = null)
data class BulkResourcesResponse(val names: List<String>)

/** What the bridge file currently stages for import; [cardCount] 0 means nothing importable. */
data class StagedImportState(
  val cardCount: Int = 0,
  val missingResources: List<String> = emptyList(),
  val fingerprint: String = "",
)

@Service
class BulkCardService(
  private val settingsService: SettingsService,
  private val collectionRepository: CollectionRepository,
  private val cardRepository: CardRepository,
  private val embedService: EmbedService,
  private val assetService: AssetService,
  private val objectMapper: ObjectMapper,
) {
  companion object {
    private val IMAGE_EXTENSIONS = setOf("jpg", "jpeg", "png", "gif", "webp", "bmp", "svg")

    // Keep in sync with `references()` in repl/src/engine/agent.rs and web/src/lib/references.ts.
    private val REFERENCE_REGEX = Regex("""\[\[([^]]+)]]""")
  }

  fun listBulkResources(): BulkResourcesResponse =
    BulkResourcesResponse(names = bulkFilesByName().keys.toList())

  /** Hidden files are left out because `.DS_Store` would have an empty name. */
  private fun bulkFilesByName(): Map<String, File> =
    (settingsService.bulkResourcesDir().listFiles() ?: emptyArray())
      .filter { it.isFile && !it.name.startsWith(".") }
      .associateBy { it.nameWithoutExtension }

  fun stagedImport(): StagedImportState {
    val file = settingsService.bridgeFile()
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

    val content = req.content ?: readBridgeFileContent()
    val json = objectMapper.readValue(content, BulkCardsJson::class.java)

    val referencedIds = json.cards
      .flatMap { REFERENCE_REGEX.findAll("${it.questionText} ${it.answerText}").map { m -> m.groupValues[1] } }
      .toSet()

    val available = listBulkResources().names.toSet()
    val resourceMap = uploadByName(referencedIds.filter { it in available })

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

  fun uploadByName(names: List<String>): Map<String, ResourceLink> {
    val filesByName = bulkFilesByName()
    val missing = names.filter { it !in filesByName }
    if (missing.isNotEmpty()) {
      throw ResponseStatusException(HttpStatus.BAD_REQUEST, "Missing resource file(s): ${missing.joinToString()}")
    }
    // Read every text file first, so a bad one stops the request before anything is uploaded.
    val codeByName = names
      .filter { filesByName.getValue(it).extension.lowercase() !in IMAGE_EXTENSIONS }
      .associateWith { readCode(filesByName.getValue(it)) }
    return names.associateWith { name ->
      val file = filesByName.getValue(name)
      val ext = file.extension.lowercase()
      if (ext in IMAGE_EXTENSIONS) {
        ResourceLink(id = assetService.upload(file).id, source = ResourceSource.ASSET)
      } else {
        val embed = embedService.create(
          CreateEmbedRequest(title = name, code = codeByName.getValue(name), language = ext.ifEmpty { null })
        )
        ResourceLink(id = embed.id, source = ResourceSource.EMBEDDED)
      }
    }
  }

  private fun readCode(file: File): String {
    val text = try {
      Charsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(file.readBytes())).toString()
    } catch (_: CharacterCodingException) {
      null
    }
    // PostgreSQL text cannot hold NUL.
    if (text == null || '\u0000' in text) {
      throw ResponseStatusException(HttpStatus.BAD_REQUEST, "${file.name} is neither an image nor a UTF-8 text file")
    }
    return text
  }

  private fun readBridgeFileContent(): String {
    val bridgeFile = settingsService.bridgeFile()
    if (!bridgeFile.exists()) throw ResponseStatusException(HttpStatus.BAD_REQUEST, "Bridge file not found")
    return bridgeFile.readText()
  }
}
