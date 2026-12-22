package lev1.lev2.anki.collection

import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.annotation.Transactional
import org.springframework.web.server.ResponseStatusException
import java.time.Instant
import java.util.*

data class CollectionNode(
  val id: UUID,
  val parentId: UUID?,
  val name: String,
  val sortOrder: Int,
  val createdAt: Instant,
  val updatedAt: Instant,
  val children: List<CollectionNode> = emptyList(),
)

data class CreateCollectionRequest(
  val parentId: UUID? = null,
  val name: String,
  val sortOrder: Int = 0,
)

data class UpdateCollectionRequest(
  val parentId: UUID? = null,
  val name: String? = null,
  val sortOrder: Int? = null,
)

@Service
class CollectionService(
  private val collectionRepository: CollectionRepository,
) {
  fun getAll(): List<Collection> = collectionRepository.findAll()

  fun get(id: UUID): Collection =
    collectionRepository.findByIdOrNull(id)
      ?: throw ResponseStatusException(HttpStatus.NOT_FOUND, "Collection not found")

  fun getChildren(parentId: UUID?): List<Collection> =
    if (parentId == null) collectionRepository.findByParentIsNullOrderBySortOrderAscNameAsc()
    else collectionRepository.findByParentIdOrderBySortOrderAscNameAsc(parentId)

  fun getTree(): List<CollectionNode> = buildTree(collectionRepository.findAll())

  @Transactional
  fun create(req: CreateCollectionRequest): Collection {
    val parent = req.parentId?.let { collectionRepository.findByIdOrNull(it) }
    return collectionRepository.save(Collection(parent = parent, name = req.name, sortOrder = req.sortOrder))
  }

  @Transactional
  fun update(id: UUID, req: UpdateCollectionRequest): Collection {
    val existing = get(id)
    if (req.parentId != null) {
      existing.parent = collectionRepository.findByIdOrNull(req.parentId)
        ?: throw ResponseStatusException(HttpStatus.NOT_FOUND, "Parent collection not found")
    }
    if (req.name != null) existing.name = req.name
    if (req.sortOrder != null) existing.sortOrder = req.sortOrder
    existing.updatedAt = Instant.now()
    return collectionRepository.save(existing)
  }

  fun delete(id: UUID) = collectionRepository.deleteByIdCascading(id)

  private fun buildTree(collections: List<Collection>): List<CollectionNode> {
    val comparator = compareBy<CollectionNode>({ it.sortOrder }, { it.name })
    val childrenOf = collections.groupBy { it.parent?.id }

    fun toNode(c: Collection): CollectionNode = CollectionNode(
      id = c.id,
      parentId = c.parent?.id,
      name = c.name,
      sortOrder = c.sortOrder,
      createdAt = c.createdAt,
      updatedAt = c.updatedAt,
      children = childrenOf[c.id].orEmpty().map { toNode(it) }.sortedWith(comparator),
    )

    return childrenOf[null].orEmpty().map { toNode(it) }.sortedWith(comparator)
  }
}