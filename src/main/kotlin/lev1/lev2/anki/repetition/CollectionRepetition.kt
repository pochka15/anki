package lev1.lev2.anki.repetition

import java.time.Instant
import java.time.LocalDate
import java.util.*

data class CollectionRepetition(
  val collectionId: UUID,
  val round: Int,
  val nextRepeatOn: LocalDate,
  val updatedAt: Instant = Instant.now(),
)
