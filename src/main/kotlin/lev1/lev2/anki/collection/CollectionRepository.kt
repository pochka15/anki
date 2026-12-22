package lev1.lev2.anki.collection

import lev1.lev2.anki.common.ExposedRepository
import org.jetbrains.exposed.v1.core.*
import org.jetbrains.exposed.v1.jdbc.*
import org.springframework.transaction.annotation.Transactional
import java.util.*

private fun ResultRow.toCollection(): Collection {
  val parentId = this[CollectionsTable.parentId]
  return Collection(
    id = this[CollectionsTable.id].value,
    parent = parentId?.let { Collection.shallow(it) },
    name = this[CollectionsTable.name],
    sortOrder = this[CollectionsTable.sortOrder],
    createdAt = this[CollectionsTable.createdAt],
    updatedAt = this[CollectionsTable.updatedAt],
  )
}

@ExposedRepository
class CollectionRepository {
  fun findById(id: UUID): Optional<Collection> = Optional.ofNullable(findByIdOrNull(id))

  fun findByIdOrNull(id: UUID): Collection? =
    CollectionsTable.selectAll().where { CollectionsTable.id eq id }.map { it.toCollection() }.singleOrNull()

  fun findAll(): List<Collection> = CollectionsTable.selectAll().map { it.toCollection() }

  fun findByParentIsNullOrderBySortOrderAscNameAsc(): List<Collection> =
    CollectionsTable.selectAll()
      .where { CollectionsTable.parentId.isNull() }
      .orderBy(CollectionsTable.sortOrder to SortOrder.ASC, CollectionsTable.name to SortOrder.ASC)
      .map { it.toCollection() }

  fun findByParentIdOrderBySortOrderAscNameAsc(parentId: UUID): List<Collection> =
    CollectionsTable.selectAll()
      .where { CollectionsTable.parentId eq parentId }
      .orderBy(CollectionsTable.sortOrder to SortOrder.ASC, CollectionsTable.name to SortOrder.ASC)
      .map { it.toCollection() }

  @Transactional
  fun save(collection: Collection): Collection {
    val exists = findByIdOrNull(collection.id) != null
    if (exists) {
      CollectionsTable.update({ CollectionsTable.id eq collection.id }) {
        it[parentId] = collection.parent?.id
        it[name] = collection.name
        it[sortOrder] = collection.sortOrder
        it[updatedAt] = collection.updatedAt
      }
    } else {
      CollectionsTable.insert {
        it[id] = collection.id
        it[parentId] = collection.parent?.id
        it[name] = collection.name
        it[sortOrder] = collection.sortOrder
        it[createdAt] = collection.createdAt
        it[updatedAt] = collection.updatedAt
      }
    }
    return collection
  }

  @Transactional
  fun deleteByIdCascading(id: UUID) {
    val idsToDelete = collectSubtreeIds(id)
    CollectionsTable.deleteWhere { CollectionsTable.id inList idsToDelete }
  }

  private fun collectSubtreeIds(rootId: UUID): List<UUID> {
    val result = mutableListOf(rootId)
    var frontier = listOf(rootId)
    while (frontier.isNotEmpty()) {
      val children = CollectionsTable.selectAll()
        .where { CollectionsTable.parentId inList frontier }
        .map { it[CollectionsTable.id].value }
      if (children.isEmpty()) break
      result += children
      frontier = children
    }
    return result
  }

  @Transactional
  fun deleteAll() {
    CollectionsTable.deleteAll()
  }
}
