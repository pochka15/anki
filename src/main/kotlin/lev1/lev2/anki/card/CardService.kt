package lev1.lev2.anki.card

import lev1.lev2.anki.asset.AssetService
import lev1.lev2.anki.collection.Collection
import lev1.lev2.anki.collection.CollectionRepository
import lev1.lev2.anki.embed.EmbedService
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.annotation.Transactional
import org.springframework.web.server.ResponseStatusException
import java.time.Instant
import java.util.*

data class CreateCardRequest(
  val collectionId: UUID,
  val questionText: String = "",
  val answerText: String = "",
  val resourceLinks: List<ResourceLink> = emptyList(),
  val sortOrder: Int = 0,
) {
  fun toCard(collection: Collection) = Card(
    collection = collection,
    questionText = questionText,
    answerText = answerText,
    resourceLinks = resourceLinks,
    sortOrder = sortOrder,
  )
}

data class UpdateCardRequest(
  val questionText: String? = null,
  val answerText: String? = null,
  val resourceLinks: List<ResourceLink>? = null,
  val sortOrder: Int? = null,
  val collectionId: UUID? = null,
  val addResourcesFromBulkDir: List<String>? = null,
)

@Service
class CardService(
  private val cardRepository: CardRepository,
  private val collectionRepository: CollectionRepository,
  private val embedService: EmbedService,
  private val assetService: AssetService,
  private val bulkCardService: BulkCardService,
) {
  fun getAllCards(): List<Card> = cardRepository.findAllByOrderByCollectionIdAscSortOrderAsc()

  fun getByCollection(collectionId: UUID): List<Card> =
    cardRepository.findByCollectionIdOrderBySortOrderAsc(collectionId)

  fun getCard(id: UUID): Card =
    cardRepository.findByIdOrNull(id)
      ?: throw ResponseStatusException(HttpStatus.NOT_FOUND, "Card not found")

  @Transactional
  fun createCard(req: CreateCardRequest): Card {
    val collection = collectionRepository.findByIdOrNull(req.collectionId)
      ?: throw ResponseStatusException(HttpStatus.NOT_FOUND, "Collection not found")
    return cardRepository.save(req.toCard(collection))
  }

  @Transactional
  fun createAfter(req: CreateCardRequest): Card {
    val collection = collectionRepository.findByIdOrNull(req.collectionId)
      ?: throw ResponseStatusException(HttpStatus.NOT_FOUND, "Collection not found")
    cardRepository.incrementSortOrderFrom(req.collectionId, req.sortOrder)
    return cardRepository.save(req.toCard(collection))
  }

  @Transactional
  fun updateCard(id: UUID, req: UpdateCardRequest): Card {
    val card = getCard(id)
    if (req.questionText != null) card.questionText = req.questionText
    if (req.answerText != null) card.answerText = req.answerText
    if (req.resourceLinks != null) card.resourceLinks = req.resourceLinks.toMutableList()
    if (req.addResourcesFromBulkDir != null) link(card, req.addResourcesFromBulkDir)
    if (req.sortOrder != null) card.sortOrder = req.sortOrder
    if (req.collectionId != null && req.collectionId != card.collection.id) {
      card.collection = collectionRepository.findByIdOrNull(req.collectionId)
        ?: throw ResponseStatusException(HttpStatus.NOT_FOUND, "Collection not found")
    }
    card.updatedAt = Instant.now()
    return cardRepository.save(card)
  }

  private fun link(card: Card, names: List<String>) {
    val linked = getResourceNames(card.resourceLinks)
    val wanted = names.distinct().filter { it !in linked }
    card.resourceLinks = (card.resourceLinks + bulkCardService.uploadByName(wanted).values).toMutableList()
  }

  private fun getResourceNames(links: List<ResourceLink>): Set<String> {
    val embedIds = links.filter { it.source == ResourceSource.EMBEDDED }.map { it.id }
    val assetIds = links.filter { it.source == ResourceSource.ASSET }.map { it.id }
    val embeds = if (embedIds.isEmpty()) emptyList() else embedService.getByIds(embedIds).map { it.title }
    val assets = if (assetIds.isEmpty()) emptyList() else
      assetService.getByIds(assetIds).map { it.filename.substringBeforeLast('.') }
    return (embeds + assets).toSet()
  }

  fun deleteCard(id: UUID) = cardRepository.deleteById(id)

  @Transactional
  fun reorder(cardId1: UUID, cardId2: UUID) {
    val card1 = getCard(cardId1)
    val card2 = getCard(cardId2)
    val tmp = card1.sortOrder
    card1.sortOrder = card2.sortOrder
    card2.sortOrder = tmp
    cardRepository.save(card1)
    cardRepository.save(card2)
  }

  fun getResources(cardId: UUID): CardResourcesResponse {
    val card = getCard(cardId)

    val embedIds = card.resourceLinks.filter { it.source == ResourceSource.EMBEDDED }.map { it.id }
    val assetIds = card.resourceLinks.filter { it.source == ResourceSource.ASSET }.map { it.id }

    val embedsById = embedService.getByIds(embedIds).associateBy { it.id }
    val assetsById = assetService.getByIds(assetIds).associateBy { it.id }

    val items: List<CardResourceItem> = card.resourceLinks.mapNotNull { link ->
      when (link.source) {
        ResourceSource.EMBEDDED -> embedsById[link.id]?.toEmbedResourceItem()
        ResourceSource.ASSET -> assetsById[link.id]?.let {
          val url = assetService.generatePresignedUrl(it)
          it.toAssetResourceItem(url)
        }
      }
    }

    return CardResourcesResponse(items = items)
  }
}
