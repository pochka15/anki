package lev1.lev2.anki.settings

import org.jetbrains.exposed.v1.core.Table

object SettingsTable : Table("settings") {
  val key = varchar("key", 100)
  val value = text("value")

  override val primaryKey = PrimaryKey(key)
}
