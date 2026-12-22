package lev1.lev2.anki.card

import java.time.Instant
import java.util.*

enum class EditOwner {
  CLI, WEB;

  val wire: String get() = name.lowercase()

  companion object {
    fun parse(value: String): EditOwner? = entries.find { it.wire == value.lowercase() }
  }
}

data class EditSession(val cardId: UUID, val owner: EditOwner, val startedAt: Instant = Instant.now())

class EditConflictException(val session: EditSession) :
  RuntimeException("Card ${session.cardId} is being edited from ${session.owner.wire}")

data class EditSessionStartedEvent(val session: EditSession)

data object EditSessionEndedEvent

data class EditSessionResponse(val session: EditSessionData?)

data class EditSessionData(val cardId: UUID, val owner: String, val startedAt: Instant)

fun EditSession.toData() = EditSessionData(cardId, owner.wire, startedAt)

data class EditConflictResponse(val message: String, val session: EditSessionData)
