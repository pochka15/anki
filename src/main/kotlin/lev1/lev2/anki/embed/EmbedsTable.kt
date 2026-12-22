package lev1.lev2.anki.embed

import org.jetbrains.exposed.v1.core.dao.id.java.UUIDTable

object EmbedsTable : UUIDTable("embeds") {
  val title = varchar("title", 255)
  val language = varchar("language", 50).nullable()
  val code = text("code")
  val description = text("description").nullable()
}
