package lev1.lev2.anki.collection

import java.time.Instant
import java.util.*

class Collection(
  val id: UUID = UUID.randomUUID(),
  parent: Collection? = null,
  var name: String,
  var sortOrder: Int = 0,
  val createdAt: Instant = Instant.now(),
  var updatedAt: Instant = Instant.now(),
) {
  var parent: Collection? = parent

  override fun equals(other: Any?): Boolean {
    if (this === other) return true
    if (other !is Collection) return false
    return id == other.id
  }

  override fun hashCode(): Int = id.hashCode()

  companion object {
    fun shallow(id: UUID) = Collection(id = id, name = "")
  }
}
