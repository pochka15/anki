package lev1.lev2.anki.collection

import org.jetbrains.exposed.v1.core.dao.id.java.UUIDTable
import org.jetbrains.exposed.v1.core.java.javaUUID
import org.jetbrains.exposed.v1.javatime.timestamp

// `parent_id` has no DB-level foreign key (see V1__init.sql) — it's a plain nullable UUID column,
// not a `reference()`, so the hand-written Table matches the real schema exactly.
object CollectionsTable : UUIDTable("collections") {
  val parentId = javaUUID("parent_id").nullable()
  val name = varchar("name", 255)
  val sortOrder = integer("sort_order").default(0)
  val createdAt = timestamp("created_at")
  val updatedAt = timestamp("updated_at")

  init {
    index("collections_parent_sort_idx", false, parentId, sortOrder)
  }
}
