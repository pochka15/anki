package lev1.lev2.anki.resource

import lev1.lev2.anki.asset.AssetService
import lev1.lev2.anki.card.BulkCardService
import lev1.lev2.anki.card.BulkResourcesResponse
import lev1.lev2.anki.card.CardEditService
import lev1.lev2.anki.card.CardSerialization
import lev1.lev2.anki.card.EditConflictException
import lev1.lev2.anki.embed.CreateEmbedRequest
import lev1.lev2.anki.embed.EmbedService
import lev1.lev2.anki.settings.SettingsService
import org.springframework.http.HttpStatus
import org.springframework.http.MediaType
import org.springframework.web.bind.annotation.*
import org.springframework.web.multipart.MultipartFile
import org.springframework.web.server.ResponseStatusException
import java.util.*

data class EmbedRequest(
  val title: String,
  val code: String,
  val language: String? = null,
  val description: String? = null,
)

data class ResourceResponse(
  val success: Boolean,
  val cardId: UUID,
  val resourceId: UUID,
  val kind: String,
  val title: String,
)

@RestController
@RequestMapping("/api/resources")
class ResourceController(
  private val settingsService: SettingsService,
  private val embedService: EmbedService,
  private val assetService: AssetService,
  private val bulkCardService: BulkCardService,
  private val cardEditService: CardEditService,
) {

  @GetMapping("/bulk")
  fun listBulkResources(): BulkResourcesResponse = bulkCardService.listBulkResources()

  @GetMapping("/bulk-dir-path")
  fun getBulkDirPath(): Map<String, String> =
    mapOf("path" to settingsService.bulkResourcesDir().path)

  private fun readBridgeFile(): Pair<java.io.File, String> {
    val bridgeFile = settingsService.bridgeFile()
    if (!bridgeFile.exists()) throw ResponseStatusException(HttpStatus.BAD_REQUEST, "Bridge file not found")
    return bridgeFile to bridgeFile.readText()
  }

  private fun extractCardId(fileContent: String): UUID {
    val cardId = CardSerialization.parseCardId(fileContent)
      ?: throw ResponseStatusException(HttpStatus.BAD_REQUEST, "Card ID not found in bridge file")
    try {
      cardEditService.requireSessionCard(cardId)
    } catch (e: EditConflictException) {
      throw ResponseStatusException(HttpStatus.CONFLICT, "Bridge file holds a different card than the active session", e)
    }
    return cardId
  }

  @PostMapping("/embeds")
  fun createEmbed(@RequestBody req: EmbedRequest): ResourceResponse {
    val (bridgeFile, fileContent) = readBridgeFile()
    val cardId = extractCardId(fileContent)

    val embed = embedService.create(
      CreateEmbedRequest(
        title = req.title,
        code = req.code,
        language = req.language,
        description = req.description,
      )
    )

    bridgeFile.writeText(CardSerialization.appendResourceLine(fileContent, req.title, "embedded", embed.id))

    return ResourceResponse(
      success = true,
      cardId = cardId,
      resourceId = embed.id,
      kind = "embedded",
      title = req.title
    )
  }

  @PostMapping("/images", consumes = [MediaType.MULTIPART_FORM_DATA_VALUE])
  fun createImage(
    @RequestParam file: MultipartFile,
    @RequestParam(required = false) title: String?,
    @RequestParam(required = false) alt: String?,
    @RequestParam(required = false) description: String?,
  ): ResourceResponse {
    val (bridgeFile, fileContent) = readBridgeFile()
    val cardId = extractCardId(fileContent)

    val resolvedTitle = title ?: (file.originalFilename ?: file.name).substringBeforeLast('.')
    val asset = assetService.upload(file, alt, description)

    bridgeFile.writeText(CardSerialization.appendResourceLine(fileContent, resolvedTitle, "asset", asset.id))

    return ResourceResponse(
      success = true,
      cardId = cardId,
      resourceId = asset.id,
      kind = "image",
      title = resolvedTitle
    )
  }
}
