package lev1.lev2.anki.card

import lev1.lev2.anki.AnkiProperties
import lev1.lev2.anki.asset.AssetService
import lev1.lev2.anki.embed.EmbedService
import org.springframework.context.ApplicationEventPublisher
import org.springframework.stereotype.Service
import java.nio.file.FileSystems
import java.nio.file.Path
import java.nio.file.StandardWatchEventKinds
import java.time.Instant
import java.util.*
import java.util.concurrent.TimeUnit

data class EditFileChangedEvent(val cardId: UUID)

@Service
class CardEditService(
  private val ankiProperties: AnkiProperties,
  private val cardRepository: CardRepository,
  private val embedService: EmbedService,
  private val assetService: AssetService,
  private val applicationEventPublisher: ApplicationEventPublisher,
) {
  @Volatile
  private var session: EditSession? = null

  @Volatile
  private var watcherStarted = false

  fun currentSession(): EditSession? = session

  /** The same owner may switch cards freely; another owner's session needs [takeover]. */
  @Synchronized
  fun startEdit(card: Card, owner: EditOwner = EditOwner.WEB, takeover: Boolean = false): EditSession {
    val current = session
    if (current != null && current.owner != owner && !takeover) throw EditConflictException(current)

    val editFile = ankiProperties.localFile().absoluteFile
    editFile.parentFile?.mkdirs()
    ensureWatching()

    // Save what the previous session wrote but the watcher has not picked up yet, then work from the saved card.
    flushPending()
    val card = cardRepository.findByIdOrNull(card.id) ?: card

    val started = EditSession(card.id, owner)
    session = started

    val embedIds = card.resourceLinks.filter { it.source == ResourceSource.EMBEDDED }.map { it.id }
    val assetIds = card.resourceLinks.filter { it.source == ResourceSource.ASSET }.map { it.id }
    val embeds = if (embedIds.isNotEmpty()) embedService.getByIds(embedIds) else emptyList()
    val assets = if (assetIds.isNotEmpty()) assetService.getByIds(assetIds) else emptyList()
    editFile.writeText(CardSerialization.serialize(card, embeds, assets))
    applicationEventPublisher.publishEvent(EditSessionStartedEvent(started))
    return started
  }

  @Synchronized
  fun endEdit() {
    if (session == null) return
    flushPending()
    session = null
    applicationEventPublisher.publishEvent(EditSessionEndedEvent)
  }

  /** Without a session any card is allowed. */
  fun requireSessionCard(cardId: UUID) {
    val current = session ?: return
    if (current.cardId != cardId) throw EditConflictException(current)
  }

  @Synchronized
  fun ensureWatching() {
    if (watcherStarted) return
    watcherStarted = true
    startWatching()
  }

  private fun startWatching() {
    Thread {
      val editFile = ankiProperties.localFile().absoluteFile
      editFile.parentFile?.mkdirs()

      val dir = (editFile.parentFile ?: editFile.absoluteFile.parentFile).toPath()
      val watchService = FileSystems.getDefault().newWatchService()
      dir.register(
        watchService,
        StandardWatchEventKinds.ENTRY_MODIFY,
        StandardWatchEventKinds.ENTRY_CREATE,
      )

      var lastContent = if (editFile.exists()) editFile.readText() else ""

      while (true) {
        val key = watchService.poll(30, TimeUnit.SECONDS) ?: continue

        val relevant = key.pollEvents().any { event ->
          (event.context() as? Path)?.toString() == editFile.name
        }

        if (relevant) {
          Thread.sleep(80) // wait for write to complete
          try {
            val cardId = session?.cardId
            val newContent = editFile.readText()
            if (cardId != null && newContent != lastContent) {
              lastContent = newContent
              parseAndSave(cardId, newContent)
              applicationEventPublisher.publishEvent(EditFileChangedEvent(cardId))
            }
          } catch (_: Exception) {
            // file temporarily unavailable during atomic write
          }
        }

        if (!key.reset()) break
      }

      watchService.close()
    }.apply { isDaemon = true }.start()
  }

  /** So ending or switching a session never drops a write the watcher has not seen yet. */
  private fun flushPending() {
    val current = session ?: return
    val file = ankiProperties.localFile()
    if (!file.exists()) return
    try {
      parseAndSave(current.cardId, file.readText())
    } catch (_: Exception) {
      // unreadable right now: nothing to flush
    }
  }

  private fun parseAndSave(cardId: UUID, content: String) {
    val parsed = CardSerialization.parse(content) ?: return
    // The file may have been replaced by another card (or edited by hand): never save it to this card.
    if (parsed.cardId != cardId) return
    val card = cardRepository.findByIdOrNull(cardId) ?: return
    if (card.questionText == parsed.questionText && card.answerText == parsed.answerText &&
      card.resourceLinks == parsed.resourceLinks
    ) return
    card.questionText = parsed.questionText
    card.answerText = parsed.answerText
    card.resourceLinks = parsed.resourceLinks.toMutableList()
    card.updatedAt = Instant.now()
    cardRepository.save(card)
  }
}
