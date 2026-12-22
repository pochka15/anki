package lev1.lev2.anki.card

import lev1.lev2.anki.AnkiProperties
import org.springframework.http.HttpStatus
import org.springframework.web.bind.annotation.*
import org.springframework.web.server.ResponseStatusException
import java.io.File
import java.time.Instant
import java.util.*

data class ReorderRequest(val cardId1: UUID, val cardId2: UUID)

data class AnnounceBulkImportBatchRequest(val timestamp: Instant, val dir: String)

@RestController
@RequestMapping("/api/cards")
class CardController(
  private val cardService: CardService,
  private val cardEditService: CardEditService,
  private val bulkCardService: BulkCardService,
  private val ankiProperties: AnkiProperties,
  private val bulkImportBatchStore: BulkImportBatchStore,
) {
  private val editFile get() = ankiProperties.localFile()

  @GetMapping
  fun getAll(@RequestParam collectionId: UUID?): CardsResponse =
    CardsResponse(
      if (collectionId != null) cardService.getByCollection(collectionId).map { it.toCardItemData() }
      else cardService.getAllCards().map { it.toCardItemData() }
    )

  @GetMapping("/{id}")
  fun get(@PathVariable id: UUID): CardItemData =
    cardService.getCard(id).toCardItemData()

  @PostMapping
  @ResponseStatus(HttpStatus.CREATED)
  fun create(
    @RequestBody req: CreateCardRequest,
    @RequestParam insertAfter: Boolean = false,
  ): CardItemData =
    if (insertAfter) cardService.createAfter(req).toCardItemData()
    else cardService.createCard(req).toCardItemData()

  @PatchMapping("/{id}")
  fun update(@PathVariable id: UUID, @RequestBody req: UpdateCardRequest): CardItemData =
    cardService.updateCard(id, req).toCardItemData()

  @DeleteMapping("/{id}")
  @ResponseStatus(HttpStatus.NO_CONTENT)
  fun delete(@PathVariable id: UUID): Unit = cardService.deleteCard(id)

  @PostMapping("/reorder")
  @ResponseStatus(HttpStatus.NO_CONTENT)
  fun reorder(@RequestBody req: ReorderRequest): Unit =
    cardService.reorder(req.cardId1, req.cardId2)

  @GetMapping("/{id}/resources")
  fun getResources(@PathVariable id: UUID): CardResourcesResponse =
    cardService.getResources(id)

  @PostMapping("/bulk")
  fun bulkImport(@RequestBody req: BulkImportRequest): CardsResponse =
    bulkCardService.bulkImport(req)

  /** Writes the card to the local file so the user's external editor can pick it up. */
  @PostMapping("/{id}/edit")
  @ResponseStatus(HttpStatus.NO_CONTENT)
  fun edit(
    @PathVariable id: UUID,
    @RequestParam(defaultValue = "web") owner: String,
    @RequestParam(defaultValue = "false") takeover: Boolean,
  ) {
    val editOwner = EditOwner.parse(owner)
      ?: throw ResponseStatusException(HttpStatus.BAD_REQUEST, "owner must be 'cli' or 'web'")
    val card = cardService.getCard(id)
    cardEditService.startEdit(card, editOwner, takeover)
  }

  @GetMapping("/edit-session")
  fun getEditSession(): EditSessionResponse =
    EditSessionResponse(cardEditService.currentSession()?.toData())

  @DeleteMapping("/edit-session")
  @ResponseStatus(HttpStatus.NO_CONTENT)
  fun endEditSession() = cardEditService.endEdit()

  @ExceptionHandler(EditConflictException::class)
  @ResponseStatus(HttpStatus.CONFLICT)
  fun onEditConflict(e: EditConflictException) =
    EditConflictResponse(e.message ?: "Edit conflict", e.session.toData())

  @GetMapping("/edit-file")
  fun getEditFile(): Map<String, String> =
    mapOf("content" to if (editFile.exists()) editFile.readText() else "")

  @GetMapping("/edit-file-path")
  fun getEditFilePath(): Map<String, String> =
    mapOf("path" to ankiProperties.localFilePath)

  @PostMapping("/bulk-import-batch")
  @ResponseStatus(HttpStatus.NO_CONTENT)
  fun announceBulkImportBatch(@RequestBody req: AnnounceBulkImportBatchRequest) {
    bulkImportBatchStore.set(BulkImportBatch(req.timestamp, req.dir))
  }

  @GetMapping("/bulk-import-batch")
  fun getBulkImportBatch(): Map<String, Any?> {
    val batch = bulkImportBatchStore.get() ?: return mapOf("batch" to null)
    val dir = File(batch.dir)
    val files = dir.takeIf { it.isDirectory }
      ?.listFiles { f -> f.isFile && f.name.endsWith(".json") }
      ?.sortedBy { it.name }
      ?.map { mapOf("fileName" to it.name, "content" to it.readText()) }
      ?: emptyList()
    return mapOf(
      "batch" to mapOf("timestamp" to batch.timestamp, "dir" to batch.dir, "files" to files)
    )
  }
}
