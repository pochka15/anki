package lev1.lev2.anki.repetition

import lev1.lev2.anki.collection.CollectionsTable
import org.jetbrains.exposed.v1.core.ReferenceOption
import org.jetbrains.exposed.v1.core.Table
import org.jetbrains.exposed.v1.javatime.date
import org.jetbrains.exposed.v1.javatime.timestamp

object CollectionRepetitionsTable : Table("collection_repetitions") {
  val collectionId = reference(
    name = "collection_id",
    foreign = CollectionsTable,
    onDelete = ReferenceOption.CASCADE,
    onUpdate = ReferenceOption.NO_ACTION,
    fkName = "collection_repetitions_collection_id_fkey",
  )
  val round = integer("round")
  val nextRepeatOn = date("next_repeat_on")
  val updatedAt = timestamp("updated_at")

  override val primaryKey = PrimaryKey(collectionId)

  init {
    index("collection_repetitions_next_idx", false, nextRepeatOn)
  }
}
