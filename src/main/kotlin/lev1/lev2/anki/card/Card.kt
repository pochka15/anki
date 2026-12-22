package lev1.lev2.anki.card

import lev1.lev2.anki.collection.Collection
import java.time.Instant
import java.util.*

class Card(
  var id: UUID = UUID.randomUUID(),
  var collection: Collection,
  var questionText: String = "",
  var answerText: String = "",
  resourceLinks: List<ResourceLink> = emptyList(),
  var sortOrder: Int = 0,
  var createdAt: Instant = Instant.now(),
  var updatedAt: Instant = Instant.now(),
) {
  var resourceLinks: MutableList<ResourceLink> = resourceLinks.toMutableList()

  override fun equals(other: Any?): Boolean {
    if (this === other) return true
    if (other !is Card) return false
    return id == other.id
  }

  override fun hashCode(): Int = id.hashCode()
}
