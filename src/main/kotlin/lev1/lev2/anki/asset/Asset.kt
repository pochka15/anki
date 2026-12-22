package lev1.lev2.anki.asset

import java.util.*

class Asset(
  val id: UUID = UUID.randomUUID(),
  s3Key: String,
  filename: String,
  extension: String,
  alt: String? = null,
  description: String? = null,
) {
  var s3Key: String = s3Key
  var filename: String = filename
  var extension: String = extension
  var alt: String? = alt
  var description: String? = description

  override fun equals(other: Any?): Boolean {
    if (this === other) return true
    if (other !is Asset) return false
    return id == other.id
  }

  override fun hashCode(): Int = id.hashCode()
}
