package lev1.lev2.anki.card

import lev1.lev2.anki.asset.AssetService
import lev1.lev2.anki.embed.EmbedService
import lev1.lev2.anki.settings.SettingsException
import lev1.lev2.anki.settings.SettingsService
import org.springframework.context.ApplicationEventPublisher
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import java.io.File
import java.nio.file.ClosedWatchServiceException
import java.nio.file.FileSystems
import java.nio.file.Path
import java.nio.file.StandardWatchEventKinds
import java.nio.file.WatchService
import java.time.Instant
import java.util.*
import java.util.concurrent.TimeUnit

data class BridgeFileChangedEvent(val cardId: UUID)

@Service
class CardEditService(
  private val settingsService: SettingsService,
  private val cardRepository: CardRepository,
  private val embedService: EmbedService,
  private val assetService: AssetService,
  private val applicationEventPublisher: ApplicationEventPublisher,
) {
  @Volatile
  private var session: EditSession? = null

  @Volatile
  private var watchService: WatchService? = null

  fun currentSession(): EditSession? = session

  @Synchronized
  fun startEdit(card: Card): EditSession {
    val bridgeFile = settingsService.bridgeFile().absoluteFile
    bridgeFile.parentFile?.mkdirs()
    ensureWatching()

    // Save what the previous session wrote but the watcher has not picked up yet, then work from the saved card.
    flushPending()
    val card = cardRepository.findByIdOrNull(card.id) ?: card

    val started = EditSession(card.id)
    session = started

    val embedIds = card.resourceLinks.filter { it.source == ResourceSource.EMBEDDED }.map { it.id }
    val assetIds = card.resourceLinks.filter { it.source == ResourceSource.ASSET }.map { it.id }
    val embeds = if (embedIds.isNotEmpty()) embedService.getByIds(embedIds) else emptyList()
    val assets = if (assetIds.isNotEmpty()) assetService.getByIds(assetIds) else emptyList()
    bridgeFile.writeText(CardSerialization.serialize(card, embeds, assets))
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

  /** Runs [save], which changes the path, and watches the new file. Refused while a card is open in the current one. */
  @Synchronized
  fun <T> moveBridgeFile(save: () -> T): T {
    if (session != null) {
      throw SettingsException(HttpStatus.CONFLICT, "A card is open in the bridge file: finish editing it first")
    }
    val saved = save()
    watchService?.let {
      it.close()
      watchService = startWatching()
    }
    return saved
  }

  @Synchronized
  fun ensureWatching() {
    if (watchService == null) watchService = startWatching()
  }

  private fun startWatching(): WatchService {
    val bridgeFile = settingsService.bridgeFile().absoluteFile
    bridgeFile.parentFile.mkdirs()
    val watchService = FileSystems.getDefault().newWatchService()
    bridgeFile.parentFile.toPath().register(
      watchService,
      StandardWatchEventKinds.ENTRY_MODIFY,
      StandardWatchEventKinds.ENTRY_CREATE,
    )
    Thread {
      try {
        watch(watchService, bridgeFile)
      } catch (_: ClosedWatchServiceException) {
        // the bridge file moved: another thread watches the new one
      }
    }.apply { isDaemon = true }.start()
    return watchService
  }

  private fun watch(watchService: WatchService, bridgeFile: File) {
    var lastContent = if (bridgeFile.exists()) bridgeFile.readText() else ""

    while (true) {
      val key = watchService.poll(30, TimeUnit.SECONDS) ?: continue

      val relevant = key.pollEvents().any { event ->
        (event.context() as? Path)?.toString() == bridgeFile.name
      }

      if (relevant) {
        Thread.sleep(80) // wait for write to complete
        try {
          val cardId = session?.cardId
          val newContent = bridgeFile.readText()
          if (cardId != null && newContent != lastContent) {
            lastContent = newContent
            parseAndSave(cardId, newContent)
            applicationEventPublisher.publishEvent(BridgeFileChangedEvent(cardId))
          }
        } catch (_: Exception) {
          // file temporarily unavailable during atomic write
        }
      }

      if (!key.reset()) break
    }
  }

  /** So ending or switching a session never drops a write the watcher has not seen yet. */
  private fun flushPending() {
    val current = session ?: return
    val file = settingsService.bridgeFile()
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
