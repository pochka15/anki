package lev1.lev2.anki.collection

import lev1.lev2.anki.card.Card
import lev1.lev2.anki.card.CardRepository
import org.assertj.core.api.Assertions.assertThat
import org.junit.jupiter.api.BeforeEach
import org.junit.jupiter.api.Test
import org.springframework.beans.factory.annotation.Autowired
import org.springframework.boot.test.context.SpringBootTest
import org.springframework.boot.testcontainers.service.connection.ServiceConnection
import org.springframework.test.web.servlet.client.RestTestClient
import org.springframework.test.web.servlet.client.expectBody
import org.springframework.web.context.WebApplicationContext
import org.testcontainers.junit.jupiter.Container
import org.testcontainers.junit.jupiter.Testcontainers
import org.testcontainers.postgresql.PostgreSQLContainer
import java.util.*

@SpringBootTest(webEnvironment = SpringBootTest.WebEnvironment.RANDOM_PORT)
@Testcontainers
class CollectionControllerIntegrationTest {

    companion object {
        @Container
        @ServiceConnection
        val postgres = PostgreSQLContainer("postgres:18")
    }

    @Autowired
    private lateinit var collectionRepository: CollectionRepository

    @Autowired
    private lateinit var cardRepository: CardRepository

    private lateinit var restClient: RestTestClient

    @BeforeEach
    fun setUp(context: WebApplicationContext) {
        restClient = RestTestClient.bindToApplicationContext(context).build()
        collectionRepository.deleteAll()
    }

    @Test
    fun `create collections and read roots children and by id`() {
        val rootB = createCollection(name = "B", sortOrder = 1)
        val rootA = createCollection(name = "A", sortOrder = 1)
        val rootC = createCollection(name = "C", sortOrder = 0)

        val alpha = createCollection(parentId = rootA.id, name = "alpha", sortOrder = 1)
        val child1 = createCollection(parentId = rootA.id, name = "child-1", sortOrder = 1)
        val child2 = createCollection(parentId = rootA.id, name = "child-2", sortOrder = 2)

        val roots = getRoots()
        assertThat(roots.map { it.name }).containsExactly("C", "A", "B")

        val childrenOfA = getChildren(rootA.id)
        assertThat(childrenOfA.map { it.name }).containsExactly("alpha", "child-1", "child-2")
        assertThat(childrenOfA.map { it.parentId }).containsOnly(rootA.id)

        val fetchedAlpha = getCollection(alpha.id)
        assertThat(fetchedAlpha.id).isEqualTo(alpha.id)
        assertThat(fetchedAlpha.parentId).isEqualTo(rootA.id)

        val all = getAllCollections()
        assertThat(all.map { it.id }).containsExactlyInAnyOrder(
            rootB.id,
            rootA.id,
            rootC.id,
            alpha.id,
            child1.id,
            child2.id,
        )
    }

    @Test
    fun `get tree returns nested structure sorted by sort order then name`() {
        val rootA = createCollection(name = "A", sortOrder = 1)
        val rootZ = createCollection(name = "Z", sortOrder = 0)

        val a2 = createCollection(parentId = rootA.id, name = "a2", sortOrder = 2)
        val a1b = createCollection(parentId = rootA.id, name = "a1b", sortOrder = 1)
        val a1a = createCollection(parentId = rootA.id, name = "a1a", sortOrder = 1)

        val a1aLeaf2 = createCollection(parentId = a1a.id, name = "leaf-2", sortOrder = 2)
        val a1aLeaf1 = createCollection(parentId = a1a.id, name = "leaf-1", sortOrder = 1)

        val tree = getTree()

        assertThat(tree.map { it.id }).containsExactly(rootZ.id, rootA.id)

        val aNode = tree.single { it.id == rootA.id }
        assertThat(aNode.children.map { it.name }).containsExactly("a1a", "a1b", "a2")

        val a1aNode = aNode.children.single { it.id == a1a.id }
        assertThat(a1aNode.children.map { it.name }).containsExactly("leaf-1", "leaf-2")

        // Ensure these created nodes are part of the tree and not dropped.
        assertThat(aNode.children.map { it.id }).contains(a2.id, a1b.id)
        assertThat(a1aNode.children.map { it.id }).contains(a1aLeaf1.id, a1aLeaf2.id)
    }

    @Test
    fun `update changes provided fields and refreshes updated at`() {
        val root = createCollection(name = "root")
        val child = createCollection(parentId = root.id, name = "old-name", sortOrder = 1)
        val beforeUpdate = getCollection(child.id)

        Thread.sleep(5)

        val updated = updateCollection(
            id = child.id,
            req = UpdateCollectionRequest(name = "new-name", sortOrder = 7),
        )

        assertThat(updated.id).isEqualTo(child.id)
        assertThat(updated.parentId).isEqualTo(root.id)
        assertThat(updated.name).isEqualTo("new-name")
        assertThat(updated.sortOrder).isEqualTo(7)
        assertThat(updated.updatedAt).isAfter(beforeUpdate.updatedAt)
    }

    @Test
    fun `delete removes target subtree and its cards but keeps unrelated data`() {
        val rootToDelete = createCollection(name = "root-delete")
        val child = createCollection(parentId = rootToDelete.id, name = "child")
        val grandChild = createCollection(parentId = child.id, name = "grand-child")
        val untouchedRoot = createCollection(name = "untouched-root")

        fun find(id: UUID) = collectionRepository.findById(id).get()
        val rootCard = cardRepository.save(Card(collection = find(rootToDelete.id), questionText = "q1"))
        val childCard = cardRepository.save(Card(collection = find(child.id), questionText = "q2"))
        val grandChildCard = cardRepository.save(Card(collection = find(grandChild.id), questionText = "q3"))
        val untouchedCard = cardRepository.save(Card(collection = find(untouchedRoot.id), questionText = "q4"))

        restClient.delete()
            .uri("/api/collections/{id}", rootToDelete.id)
            .exchange()
            .expectStatus().isNoContent

        val remainingCollections = collectionRepository.findAll()
        assertThat(remainingCollections.map { it.id }).containsExactly(untouchedRoot.id)

        val remainingCards = cardRepository.findAll()
        assertThat(remainingCards.map { it.id }).containsExactly(untouchedCard.id)
        assertThat(remainingCards.map { it.collection.id }).containsExactly(untouchedRoot.id)

        assertThat(remainingCards.map { it.id })
            .doesNotContain(rootCard.id, childCard.id, grandChildCard.id)
    }

    @Test
    fun `get unknown id returns 404`() {
        restClient.get()
            .uri("/api/collections/{id}", UUID.randomUUID())
            .exchange()
            .expectStatus().isNotFound
    }

    private fun createCollection(
        name: String,
        parentId: UUID? = null,
        sortOrder: Int = 0,
    ): CollectionResponse =
        restClient.post()
            .uri("/api/collections")
            .body(CreateCollectionRequest(parentId = parentId, name = name, sortOrder = sortOrder))
            .exchange()
            .expectStatus().isCreated
            .expectBody<CollectionResponse>()
            .returnResult()
            .responseBody!!

    private fun updateCollection(id: UUID, req: UpdateCollectionRequest): CollectionResponse =
        restClient.patch()
            .uri("/api/collections/{id}", id)
            .body(req)
            .exchange()
            .expectStatus().isOk
            .expectBody<CollectionResponse>()
            .returnResult()
            .responseBody!!

    private fun getCollection(id: UUID): CollectionResponse =
        restClient.get()
            .uri("/api/collections/{id}", id)
            .exchange()
            .expectStatus().isOk
            .expectBody<CollectionResponse>()
            .returnResult()
            .responseBody!!

    private fun getAllCollections(): List<CollectionResponse> =
        restClient.get()
            .uri("/api/collections")
            .exchange()
            .expectStatus().isOk
            .expectBody<CollectionsResponse>()
            .returnResult()
            .responseBody!!
            .items

    private fun getRoots(): List<CollectionResponse> =
        restClient.get()
            .uri("/api/collections/roots")
            .exchange()
            .expectStatus().isOk
            .expectBody<CollectionsResponse>()
            .returnResult()
            .responseBody!!
            .items

    private fun getChildren(parentId: UUID): List<CollectionResponse> =
        restClient.get()
            .uri("/api/collections/{id}/children", parentId)
            .exchange()
            .expectStatus().isOk
            .expectBody<CollectionsResponse>()
            .returnResult()
            .responseBody!!
            .items

    private fun getTree(): List<CollectionNodeResponse> =
        restClient.get()
            .uri("/api/collections/tree")
            .exchange()
            .expectStatus().isOk
            .expectBody<CollectionTreeResponse>()
            .returnResult()
            .responseBody!!
            .items
}