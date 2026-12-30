package lev1.lev2.anki.card

import jakarta.annotation.PreDestroy
import org.springframework.http.MediaType
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RestController
import org.springframework.web.servlet.mvc.method.annotation.SseEmitter
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/**
 * Streams what the bridge file stages for import. The state is polled while at least one client listens,
 * and an event goes out on connect and whenever the staged cards or the missing resources change.
 */
@RestController
@RequestMapping("/api/cards/staged-import")
class StagedImportController(private val bulkCardService: BulkCardService) {
  private val emitters = CopyOnWriteArrayList<SseEmitter>()
  private val scheduler =
    Executors.newSingleThreadScheduledExecutor { r -> Thread(r, "staged-import").apply { isDaemon = true } }

  @Volatile
  private var last: StagedImportState? = null

  init {
    scheduler.scheduleWithFixedDelay(::poll, 1, 1, TimeUnit.SECONDS)
  }

  @GetMapping("/stream", produces = [MediaType.TEXT_EVENT_STREAM_VALUE])
  fun stream(): SseEmitter {
    val emitter = SseEmitter(0L)
    emitter.onCompletion { emitters -= emitter }
    emitter.onTimeout { emitters -= emitter }
    emitter.onError { emitters -= emitter }
    emitters += emitter
    send(emitter, bulkCardService.stagedImport())
    return emitter
  }

  private fun poll() {
    if (emitters.isEmpty()) {
      last = null
      return
    }
    val state = try {
      bulkCardService.stagedImport()
    } catch (_: Exception) {
      return
    }
    if (state == last) return
    last = state
    emitters.forEach { send(it, state) }
  }

  private fun send(emitter: SseEmitter, state: StagedImportState) {
    try {
      emitter.send(SseEmitter.event().name("staged").data(state, MediaType.APPLICATION_JSON))
    } catch (_: Exception) {
      emitters -= emitter
    }
  }

  @PreDestroy
  fun shutdown() {
    scheduler.shutdownNow()
  }
}
