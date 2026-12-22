package lev1.lev2.anki.repetition

import lev1.lev2.anki.common.ExposedRepository
import org.jetbrains.exposed.v1.core.*
import org.jetbrains.exposed.v1.jdbc.*
import org.springframework.transaction.annotation.Transactional
import java.util.*

private fun ResultRow.toRepetition() = CollectionRepetition(
  collectionId = this[CollectionRepetitionsTable.collectionId].value,
  round = this[CollectionRepetitionsTable.round],
  nextRepeatOn = this[CollectionRepetitionsTable.nextRepeatOn],
  updatedAt = this[CollectionRepetitionsTable.updatedAt],
)

@ExposedRepository
class RepetitionRepository {
  fun findByCollectionId(collectionId: UUID): CollectionRepetition? =
    CollectionRepetitionsTable.selectAll()
      .where { CollectionRepetitionsTable.collectionId eq collectionId }
      .map { it.toRepetition() }
      .singleOrNull()

  fun findAllOrderByNextRepeatOn(): List<CollectionRepetition> =
    CollectionRepetitionsTable.selectAll()
      .orderBy(CollectionRepetitionsTable.nextRepeatOn to SortOrder.ASC)
      .map { it.toRepetition() }

  @Transactional
  fun save(repetition: CollectionRepetition): CollectionRepetition {
    CollectionRepetitionsTable.upsert {
      it[collectionId] = repetition.collectionId
      it[round] = repetition.round
      it[nextRepeatOn] = repetition.nextRepeatOn
      it[updatedAt] = repetition.updatedAt
    }
    return repetition
  }

  @Transactional
  fun deleteByCollectionId(collectionId: UUID) {
    CollectionRepetitionsTable.deleteWhere { CollectionRepetitionsTable.collectionId eq collectionId }
  }

  @Transactional
  fun deleteAll() {
    CollectionRepetitionsTable.deleteAll()
  }
}
