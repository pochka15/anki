package lev1.lev2.anki.asset

import org.jetbrains.exposed.v1.core.dao.id.java.UUIDTable

object AssetsTable : UUIDTable("assets") {
  val s3Key = varchar("s3_key", 255)
  val filename = varchar("filename", 255)
  val extension = varchar("extension", 50)
  val alt = varchar("alt", 255).nullable()
  val description = text("description").nullable()
}
