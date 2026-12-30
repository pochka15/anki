package lev1.lev2.anki.card

import java.time.Instant
import java.util.*

data class EditSession(val cardId: UUID, val startedAt: Instant = Instant.now())

class EditConflictException(val session: EditSession) :
  RuntimeException("Card ${session.cardId} is being edited")

data class EditSessionStartedEvent(val session: EditSession)

data object EditSessionEndedEvent

data class EditSessionResponse(val session: EditSessionData?)

data class EditSessionData(val cardId: UUID, val startedAt: Instant)

fun EditSession.toData() = EditSessionData(cardId, startedAt)
