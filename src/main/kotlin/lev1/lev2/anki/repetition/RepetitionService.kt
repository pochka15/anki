package lev1.lev2.anki.repetition

import lev1.lev2.anki.collection.CollectionRepository
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.annotation.Transactional
import org.springframework.web.server.ResponseStatusException
import java.time.Instant
import java.time.LocalDate
import java.util.*

data class PlanRepetitionRequest(
  val inDays: Int? = null,
  val auto: Boolean = false,
)

/** Days until the next repetition, by the round being planned (1-based). */
private val AUTO_INTERVAL_DAYS = listOf(2, 7, 14)
private const val AUTO_INTERVAL_DAYS_AFTER_LAST = 30

fun autoIntervalDays(round: Int): Int =
  AUTO_INTERVAL_DAYS.getOrNull(round - 1) ?: AUTO_INTERVAL_DAYS_AFTER_LAST

data class UpdateRepetitionRequest(
  val round: Int? = null,
  val nextRepeatOn: LocalDate? = null,
)

@Service
class RepetitionService(
  private val repetitionRepository: RepetitionRepository,
  private val collectionRepository: CollectionRepository,
) {
  fun getAll(): List<RepetitionItemData> {
    val names = collectionRepository.findAll().associate { it.id to it.name }
    return repetitionRepository.findAllOrderByNextRepeatOn().mapNotNull { r ->
      names[r.collectionId]?.let { r.toItemData(it) }
    }
  }

  /**
   * Planning bumps the round, unless a repetition is still pending (not yet due) —
   * then it only moves the date, so re-planning does not inflate the counter.
   */
  @Transactional
  fun plan(collectionId: UUID, req: PlanRepetitionRequest): RepetitionItemData {
    val collection = collectionRepository.findByIdOrNull(collectionId)
      ?: throw ResponseStatusException(HttpStatus.NOT_FOUND, "Collection not found")
    if (req.auto == (req.inDays != null)) {
      throw ResponseStatusException(HttpStatus.BAD_REQUEST, "Provide either inDays or auto")
    }
    if (req.inDays != null && req.inDays < 1) {
      throw ResponseStatusException(HttpStatus.BAD_REQUEST, "inDays must be at least 1")
    }

    val today = LocalDate.now()
    val existing = repetitionRepository.findByCollectionId(collectionId)
    val pending = existing != null && existing.nextRepeatOn.isAfter(today)
    val round = when {
      existing == null -> 1
      pending -> existing.round
      else -> existing.round + 1
    }
    val days = req.inDays ?: autoIntervalDays(round)

    val saved = repetitionRepository.save(
      CollectionRepetition(
        collectionId = collectionId,
        round = round,
        nextRepeatOn = today.plusDays(days.toLong()),
        updatedAt = Instant.now(),
      )
    )
    return saved.toItemData(collection.name)
  }

  @Transactional
  fun update(collectionId: UUID, req: UpdateRepetitionRequest): RepetitionItemData {
    val existing = repetitionRepository.findByCollectionId(collectionId)
      ?: throw ResponseStatusException(HttpStatus.NOT_FOUND, "Repetition not found")
    if (req.round != null && req.round < 1) {
      throw ResponseStatusException(HttpStatus.BAD_REQUEST, "round must be at least 1")
    }
    val saved = repetitionRepository.save(
      existing.copy(
        round = req.round ?: existing.round,
        nextRepeatOn = req.nextRepeatOn ?: existing.nextRepeatOn,
        updatedAt = Instant.now(),
      )
    )
    val name = collectionRepository.findByIdOrNull(collectionId)?.name.orEmpty()
    return saved.toItemData(name)
  }

  @Transactional
  fun delete(collectionId: UUID) {
    if (repetitionRepository.findByCollectionId(collectionId) == null) {
      throw ResponseStatusException(HttpStatus.NOT_FOUND, "Repetition not found")
    }
    repetitionRepository.deleteByCollectionId(collectionId)
  }
}
