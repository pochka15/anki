package lev1.lev2.anki.embed

import java.util.*

class Embed(
  val id: UUID = UUID.randomUUID(),
  title: String,
  language: String? = null,
  code: String,
  description: String? = null,
) {
  var title: String = title
  var language: String? = language
  var code: String = code
  var description: String? = description

  override fun equals(other: Any?): Boolean {
    if (this === other) return true
    if (other !is Embed) return false
    return id == other.id
  }

  override fun hashCode(): Int = id.hashCode()
}
