package lev1.lev2.anki.repetition

import lev1.lev2.anki.collection.CollectionRepository
import lev1.lev2.anki.collection.CollectionResponse
import lev1.lev2.anki.collection.CreateCollectionRequest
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
import java.time.LocalDate
import java.util.*

@SpringBootTest(webEnvironment = SpringBootTest.WebEnvironment.RANDOM_PORT)
@Testcontainers
class RepetitionControllerIntegrationTest {

    companion object {
        @Container
        @ServiceConnection
        val postgres = PostgreSQLContainer("postgres:18")
    }

    @Autowired
    private lateinit var collectionRepository: CollectionRepository

    @Autowired
    private lateinit var repetitionRepository: RepetitionRepository

    private lateinit var restClient: RestTestClient

    @BeforeEach
    fun setUp(context: WebApplicationContext) {
        restClient = RestTestClient.bindToApplicationContext(context).build()
        collectionRepository.deleteAll()
    }

    @Test
    fun `planning in days creates round one`() {
        val collection = createCollection("A")

        val planned = plan(collection.id, PlanRepetitionRequest(inDays = 8))

        assertThat(planned.round).isEqualTo(1)
        assertThat(planned.collectionName).isEqualTo("A")
        assertThat(planned.nextRepeatOn).isEqualTo(LocalDate.now().plusDays(8))
    }

    @Test
    fun `replanning a pending repetition keeps the round`() {
        val collection = createCollection("A")
        plan(collection.id, PlanRepetitionRequest(inDays = 8))

        val replanned = plan(collection.id, PlanRepetitionRequest(inDays = 3))

        assertThat(replanned.round).isEqualTo(1)
        assertThat(replanned.nextRepeatOn).isEqualTo(LocalDate.now().plusDays(3))
    }

    @Test
    fun `planning after a repetition is due bumps the round and auto picks interval by round`() {
        val collection = createCollection("A")
        val first = plan(collection.id, PlanRepetitionRequest(auto = true))
        assertThat(first.round).isEqualTo(1)
        assertThat(first.nextRepeatOn).isEqualTo(LocalDate.now().plusDays(2))

        val expected = listOf(7L, 14L, 30L)
        expected.forEachIndexed { i, days ->
            makeDue(collection.id)
            val next = plan(collection.id, PlanRepetitionRequest(auto = true))
            assertThat(next.round).isEqualTo(i + 2)
            assertThat(next.nextRepeatOn).isEqualTo(LocalDate.now().plusDays(days))
        }
    }

    @Test
    fun `list is sorted by date and deleting a collection removes its repetition`() {
        val a = createCollection("A")
        val b = createCollection("B")
        plan(a.id, PlanRepetitionRequest(inDays = 10))
        plan(b.id, PlanRepetitionRequest(inDays = 2))

        assertThat(getAll().map { it.collectionName }).containsExactly("B", "A")

        restClient.delete().uri("/api/collections/{id}", b.id).exchange().expectStatus().isNoContent

        assertThat(getAll().map { it.collectionName }).containsExactly("A")
    }

    @Test
    fun `invalid requests are rejected`() {
        val collection = createCollection("A")

        listOf(PlanRepetitionRequest(), PlanRepetitionRequest(inDays = 3, auto = true), PlanRepetitionRequest(inDays = 0))
            .forEach {
                restClient.post().uri("/api/collections/{id}/repetition", collection.id).body(it)
                    .exchange().expectStatus().isBadRequest
            }
        restClient.post().uri("/api/collections/{id}/repetition", UUID.randomUUID())
            .body(PlanRepetitionRequest(auto = true))
            .exchange().expectStatus().isNotFound
    }

    @Test
    fun `update changes round and date and delete removes the repetition`() {
        val collection = createCollection("A")
        plan(collection.id, PlanRepetitionRequest(inDays = 8))
        val date = LocalDate.now().plusDays(20)

        val updated = restClient.patch()
            .uri("/api/collections/{id}/repetition", collection.id)
            .body(UpdateRepetitionRequest(round = 3, nextRepeatOn = date))
            .exchange()
            .expectStatus().isOk
            .expectBody<RepetitionItemData>()
            .returnResult()
            .responseBody!!
        assertThat(updated.round).isEqualTo(3)
        assertThat(updated.nextRepeatOn).isEqualTo(date)

        restClient.patch().uri("/api/collections/{id}/repetition", collection.id)
            .body(UpdateRepetitionRequest(round = 0))
            .exchange().expectStatus().isBadRequest

        restClient.delete().uri("/api/collections/{id}/repetition", collection.id)
            .exchange().expectStatus().isNoContent
        assertThat(getAll()).isEmpty()
        restClient.delete().uri("/api/collections/{id}/repetition", collection.id)
            .exchange().expectStatus().isNotFound
        restClient.patch().uri("/api/collections/{id}/repetition", collection.id)
            .body(UpdateRepetitionRequest(round = 2))
            .exchange().expectStatus().isNotFound
    }

    private fun makeDue(collectionId: UUID) {
        val current = repetitionRepository.findByCollectionId(collectionId)!!
        repetitionRepository.save(current.copy(nextRepeatOn = LocalDate.now()))
    }

    private fun createCollection(name: String): CollectionResponse =
        restClient.post()
            .uri("/api/collections")
            .body(CreateCollectionRequest(name = name))
            .exchange()
            .expectStatus().isCreated
            .expectBody<CollectionResponse>()
            .returnResult()
            .responseBody!!

    private fun plan(id: UUID, req: PlanRepetitionRequest): RepetitionItemData =
        restClient.post()
            .uri("/api/collections/{id}/repetition", id)
            .body(req)
            .exchange()
            .expectStatus().isOk
            .expectBody<RepetitionItemData>()
            .returnResult()
            .responseBody!!

    private fun getAll(): List<RepetitionItemData> =
        restClient.get()
            .uri("/api/repetitions")
            .exchange()
            .expectStatus().isOk
            .expectBody<RepetitionsResponse>()
            .returnResult()
            .responseBody!!
            .items
}
