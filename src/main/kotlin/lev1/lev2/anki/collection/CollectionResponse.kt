package lev1.lev2.anki.collection

import java.time.Instant
import java.util.*

data class CollectionResponse(
  val id: UUID,
  val parentId: UUID?,
  val name: String,
  val sortOrder: Int,
  val createdAt: Instant,
  val updatedAt: Instant,
)

data class CollectionNodeResponse(
  val id: UUID,
  val parentId: UUID?,
  val name: String,
  val sortOrder: Int,
  val createdAt: Instant,
  val updatedAt: Instant,
  val children: List<CollectionNodeResponse>,
)

data class CollectionsResponse(val items: List<CollectionResponse>)

data class CollectionTreeResponse(val items: List<CollectionNodeResponse>)

fun Collection.toResponse() = CollectionResponse(
  id = id,
  parentId = parent?.id,
  name = name,
  sortOrder = sortOrder,
  createdAt = createdAt,
  updatedAt = updatedAt,
)

fun CollectionNode.toResponse(): CollectionNodeResponse = CollectionNodeResponse(
  id = id,
  parentId = parentId,
  name = name,
  sortOrder = sortOrder,
  createdAt = createdAt,
  updatedAt = updatedAt,
  children = children.map { it.toResponse() },
)
