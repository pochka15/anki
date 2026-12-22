package lev1.lev2.anki.repetition

import java.time.LocalDate
import java.util.*

data class RepetitionItemData(
  val collectionId: UUID,
  val collectionName: String,
  val round: Int,
  val nextRepeatOn: LocalDate,
)

data class RepetitionsResponse(val items: List<RepetitionItemData>)

fun CollectionRepetition.toItemData(collectionName: String) = RepetitionItemData(
  collectionId = collectionId,
  collectionName = collectionName,
  round = round,
  nextRepeatOn = nextRepeatOn,
)
