package lev1.lev2.anki.card

import lev1.lev2.anki.collection.Collection
import lev1.lev2.anki.common.ExposedRepository
import org.jetbrains.exposed.v1.core.*
import org.jetbrains.exposed.v1.jdbc.*
import org.springframework.transaction.annotation.Transactional
import java.util.*

private fun ResultRow.toCard(): Card = Card(
  id = this[CardsTable.id].value,
  collection = Collection.shallow(this[CardsTable.collectionId].value),
  questionText = this[CardsTable.questionText],
  answerText = this[CardsTable.answerText],
  resourceLinks = emptyList(),
  sortOrder = this[CardsTable.sortOrder],
  createdAt = this[CardsTable.createdAt],
  updatedAt = this[CardsTable.updatedAt],
)

@ExposedRepository
class CardRepository {

  private fun hydrateResourceLinks(cards: List<Card>) {
    if (cards.isEmpty()) return
    val cardIds = cards.map { it.id }
    val linksByCardId = CardResourceLinksTable.selectAll()
      .where { CardResourceLinksTable.cardId inList cardIds }
      .orderBy(
        CardResourceLinksTable.cardId to SortOrder.ASC,
        CardResourceLinksTable.linkOrder to SortOrder.ASC,
      )
      .groupBy(
        { it[CardResourceLinksTable.cardId].value },
        { row ->
          ResourceLink(
            id = row[CardResourceLinksTable.resourceId],
            source = row[CardResourceLinksTable.resourceSource]
          )
        },
      )
    cards.forEach { card -> card.resourceLinks = (linksByCardId[card.id] ?: emptyList()).toMutableList() }
  }

  private fun List<Card>.hydrated(): List<Card> = also { hydrateResourceLinks(it) }

  private fun Card?.hydrated(): Card? = also { if (it != null) hydrateResourceLinks(listOf(it)) }

  fun findById(id: UUID): Optional<Card> = Optional.ofNullable(findByIdOrNull(id))

  fun findByIdOrNull(id: UUID): Card? =
    CardsTable.selectAll().where { CardsTable.id eq id }.map { it.toCard() }.singleOrNull().hydrated()

  fun findAll(): List<Card> = CardsTable.selectAll().map { it.toCard() }.hydrated()

  fun findAllByOrderByCollectionIdAscSortOrderAsc(): List<Card> =
    CardsTable.selectAll()
      .orderBy(CardsTable.collectionId to SortOrder.ASC, CardsTable.sortOrder to SortOrder.ASC)
      .map { it.toCard() }
      .hydrated()

  fun findByCollectionIdOrderBySortOrderAsc(collectionId: UUID): List<Card> =
    CardsTable.selectAll()
      .where { CardsTable.collectionId eq collectionId }
      .orderBy(CardsTable.sortOrder to SortOrder.ASC)
      .map { it.toCard() }
      .hydrated()

  @Transactional
  fun save(card: Card): Card {
    val exists = CardsTable.selectAll().where { CardsTable.id eq card.id }.limit(1).any()
    if (exists) {
      CardsTable.update({ CardsTable.id eq card.id }) {
        it[collectionId] = card.collection.id
        it[questionText] = card.questionText
        it[answerText] = card.answerText
        it[sortOrder] = card.sortOrder
        it[updatedAt] = card.updatedAt
      }
    } else {
      CardsTable.insert {
        it[id] = card.id
        it[collectionId] = card.collection.id
        it[questionText] = card.questionText
        it[answerText] = card.answerText
        it[sortOrder] = card.sortOrder
        it[createdAt] = card.createdAt
        it[updatedAt] = card.updatedAt
      }
    }
    replaceResourceLinks(card.id, card.resourceLinks)
    return card
  }

  private fun replaceResourceLinks(cardId: UUID, links: List<ResourceLink>) {
    CardResourceLinksTable.deleteWhere { CardResourceLinksTable.cardId eq cardId }
    if (links.isEmpty()) return
    CardResourceLinksTable.batchInsert(links.withIndex()) { (index, link) ->
      this[CardResourceLinksTable.cardId] = cardId
      this[CardResourceLinksTable.resourceId] = link.id
      this[CardResourceLinksTable.resourceSource] = link.source
      this[CardResourceLinksTable.linkOrder] = index
    }
  }

  @Transactional
  fun deleteById(id: UUID) {
    CardsTable.deleteWhere { CardsTable.id eq id }
  }

  @Transactional
  fun deleteAll() {
    CardsTable.deleteAll()
  }

  @Transactional
  fun incrementSortOrderFrom(collectionId: UUID, sortOrder: Int) {
    CardsTable.update({ (CardsTable.collectionId eq collectionId) and (CardsTable.sortOrder greaterEq sortOrder) }) {
      it[CardsTable.sortOrder] = CardsTable.sortOrder + 1
    }
  }
}
