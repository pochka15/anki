package lev1.lev2.anki.card

import lev1.lev2.anki.collection.CollectionsTable
import org.jetbrains.exposed.v1.core.ReferenceOption
import org.jetbrains.exposed.v1.core.dao.id.java.UUIDTable
import org.jetbrains.exposed.v1.javatime.timestamp

object CardsTable : UUIDTable("cards") {
  val collectionId = reference(
    name = "collection_id",
    foreign = CollectionsTable,
    onDelete = ReferenceOption.CASCADE,
    onUpdate = ReferenceOption.NO_ACTION,
    fkName = "cards_collection_id_fkey",
  )
  val questionText = text("question_text").default("")
  val answerText = text("answer_text").default("")
  val sortOrder = integer("sort_order").default(0)
  val createdAt = timestamp("created_at")
  val updatedAt = timestamp("updated_at")

  init {
    index("cards_collection_sort_idx", false, collectionId, sortOrder)
  }
}
