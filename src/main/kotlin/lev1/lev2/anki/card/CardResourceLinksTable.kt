package lev1.lev2.anki.card

import org.jetbrains.exposed.v1.core.ReferenceOption
import org.jetbrains.exposed.v1.core.Table
import org.jetbrains.exposed.v1.core.java.javaUUID

// No primary key — matches the real `card_resource_links` table (backs the old JPA
// `@ElementCollection` with `@OrderColumn`), ordered explicitly via `linkOrder`.
object CardResourceLinksTable : Table("card_resource_links") {
  val cardId = reference(
    name = "card_id",
    foreign = CardsTable,
    onDelete = ReferenceOption.CASCADE,
    onUpdate = ReferenceOption.NO_ACTION,
    fkName = "card_resource_links_card_id_fkey",
  )
  val resourceId = javaUUID("resource_id")
  val resourceSource = enumerationByName<ResourceSource>("source", 20)
  val linkOrder = integer("link_order")
}
