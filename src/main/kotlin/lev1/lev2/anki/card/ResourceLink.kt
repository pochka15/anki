package lev1.lev2.anki.card

import com.fasterxml.jackson.annotation.JsonProperty
import java.util.*

enum class ResourceSource {
  @JsonProperty("embedded")
  EMBEDDED,

  @JsonProperty("asset")
  ASSET,
}

data class ResourceLink(
  val id: UUID,
  val source: ResourceSource,
)
