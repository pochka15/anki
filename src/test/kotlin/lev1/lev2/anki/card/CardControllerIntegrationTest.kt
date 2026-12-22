package lev1.lev2.anki.card

import lev1.lev2.anki.AnkiProperties
import lev1.lev2.anki.asset.Asset
import lev1.lev2.anki.asset.AssetRepository
import lev1.lev2.anki.collection.Collection
import lev1.lev2.anki.collection.CollectionRepository
import lev1.lev2.anki.embed.Embed
import lev1.lev2.anki.embed.EmbedRepository
import org.assertj.core.api.Assertions.assertThat
import org.junit.jupiter.api.BeforeEach
import org.junit.jupiter.api.Nested
import org.junit.jupiter.api.Test
import org.springframework.beans.factory.annotation.Autowired
import org.springframework.boot.test.context.SpringBootTest
import org.springframework.boot.test.web.server.LocalServerPort
import org.springframework.boot.testcontainers.service.connection.ServiceConnection
import org.springframework.test.context.DynamicPropertyRegistry
import org.springframework.test.context.DynamicPropertySource
import org.springframework.test.web.servlet.client.RestTestClient
import org.springframework.test.web.servlet.client.expectBody
import org.springframework.web.context.WebApplicationContext
import org.springframework.web.socket.TextMessage
import org.springframework.web.socket.WebSocketSession
import org.springframework.web.socket.client.standard.StandardWebSocketClient
import org.springframework.web.socket.handler.TextWebSocketHandler
import org.testcontainers.junit.jupiter.Container
import org.testcontainers.junit.jupiter.Testcontainers
import org.testcontainers.postgresql.PostgreSQLContainer
import java.nio.file.Files
import java.nio.file.Path
import java.time.Duration
import java.time.Instant
import java.util.*
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit

@SpringBootTest(webEnvironment = SpringBootTest.WebEnvironment.RANDOM_PORT)
@Testcontainers
class CardControllerIntegrationTest {

  companion object {
    @Container
    @ServiceConnection
    val postgres = PostgreSQLContainer("postgres:18")

    private val tempDir: Path = Files.createTempDirectory("anki-card-it-")
    private val editFilePath: Path = tempDir.resolve("card-edit.txt")
    private val bulkResourcesDir: Path = tempDir.resolve("bulk-resources")

    @Suppress("unused")
    @JvmStatic
    @DynamicPropertySource
    fun registerDynamicProperties(registry: DynamicPropertyRegistry) {
      registry.add("anki.local-file-path") { editFilePath.toString() }
      registry.add("anki.bulk-resources-dir") { bulkResourcesDir.toString() }
    }
  }

  @LocalServerPort
  private var port: Int = 0

  @Autowired
  private lateinit var ankiProperties: AnkiProperties

  @Autowired
  private lateinit var cardRepository: CardRepository

  @Autowired
  private lateinit var collectionRepository: CollectionRepository

  @Autowired
  private lateinit var embedRepository: EmbedRepository

  @Autowired
  private lateinit var assetRepository: AssetRepository

  @Autowired
  private lateinit var bulkImportBatchStore: BulkImportBatchStore

  private lateinit var restClient: RestTestClient

  @BeforeEach
  fun setUp(context: WebApplicationContext) {
    restClient = RestTestClient.bindToApplicationContext(context).build()

    embedRepository.deleteAll()
    assetRepository.deleteAll()
    collectionRepository.deleteAll()
    bulkImportBatchStore.clear()

    Files.createDirectories(ankiProperties.bulkResourcesDir().toPath())
    val editFile = ankiProperties.localFile().toPath()
    Files.createDirectories(editFile.parent)
    Files.deleteIfExists(editFile)
  }

  @Nested
  inner class BasicScenarios {

    @Test
    fun `create get update and delete card`() {
      val collection = collection("cards")

      val created = card(
        collection = collection,
        question = "Q1",
        answer = "A1",
        sortOrder = 3,
      )

      assertThat(created.collectionId).isEqualTo(collection.id)
      assertThat(created.questionText).isEqualTo("Q1")
      assertThat(created.answerText).isEqualTo("A1")
      assertThat(created.sortOrder).isEqualTo(3)

      val fetched = getCard(created.id)
      assertThat(fetched.id).isEqualTo(created.id)

      Thread.sleep(5)
      val updated = updateCard(
        created.id,
        UpdateCardRequest(
          questionText = "Q2",
          answerText = "A2",
          sortOrder = 9,
        )
      )

      assertThat(updated.questionText).isEqualTo("Q2")
      assertThat(updated.answerText).isEqualTo("A2")
      assertThat(updated.sortOrder).isEqualTo(9)
      assertThat(updated.updatedAt).isAfter(fetched.updatedAt)

      restClient.delete()
        .uri("/api/cards/{id}", created.id)
        .exchange()
        .expectStatus().isNoContent

      assertThat(cardRepository.findById(created.id)).isEmpty
    }

    @Test
    fun `update with collection id moves the card to that collection`() {
      val from = collection("from")
      val to = collection("to")
      val created = card(collection = from, question = "Q", answer = "A", sortOrder = 0)

      val moved = updateCard(created.id, UpdateCardRequest(collectionId = to.id, sortOrder = 4))

      assertThat(moved.collectionId).isEqualTo(to.id)
      assertThat(moved.sortOrder).isEqualTo(4)
      assertThat(getCards(from.id)).isEmpty()
      assertThat(getCards(to.id).map { it.id }).containsExactly(created.id)
    }

    @Test
    fun `update with unknown collection id returns 404`() {
      val created = card(collection = collection("c"), question = "Q", answer = "A", sortOrder = 0)

      restClient.patch()
        .uri("/api/cards/{id}", created.id)
        .body(UpdateCardRequest(collectionId = UUID.randomUUID()))
        .exchange()
        .expectStatus().isNotFound
    }

    @Test
    fun `get cards by collection returns cards sorted by sort order`() {
      val c1 = collection("C1")
      val c2 = collection("C2")

      card(collection = c1, question = "c1-2", sortOrder = 2)
      val c1First = card(collection = c1, question = "c1-0", sortOrder = 0)
      card(collection = c1, question = "c1-1", sortOrder = 1)
      val c2Card = card(collection = c2, question = "c2-0", sortOrder = 0)

      val c1Cards = getCards(collectionId = c1.id)
      assertThat(c1Cards.map { it.questionText }).containsExactly("c1-0", "c1-1", "c1-2")

      val all = getCards(collectionId = null)
      assertThat(all.map { it.id }).contains(c1First.id, c2Card.id)
    }

    @Test
    fun `create with insertAfter shifts existing card sort order`() {
      val collection = collection("ordered")

      val c0 = card(collection = collection, question = "c0", sortOrder = 0)
      val c1 = card(collection = collection, question = "c1", sortOrder = 1)
      val c2 = card(collection = collection, question = "c2", sortOrder = 2)

      val inserted = card(collection = collection, question = "inserted", sortOrder = 1, insertAfter = true)

      val ordered = getCards(collection.id)
      assertThat(ordered.map { it.id }).containsExactly(c0.id, inserted.id, c1.id, c2.id)
      assertThat(ordered.map { it.sortOrder }).containsExactly(0, 1, 2, 3)
    }

    @Test
    fun `reorder swaps sort orders of cards`() {
      val collection = collection("reorder")
      val first = card(collection = collection, question = "first", sortOrder = 0)
      val second = card(collection = collection, question = "second", sortOrder = 1)

      restClient.post()
        .uri("/api/cards/reorder")
        .body(ReorderRequest(cardId1 = first.id, cardId2 = second.id))
        .exchange()
        .expectStatus().isNoContent

      val reordered = getCards(collection.id)
      assertThat(reordered.map { it.questionText }).containsExactly("second", "first")
      assertThat(reordered.map { it.sortOrder }).containsExactly(0, 1)
    }

    @Test
    fun `get resources returns embedded and asset items in card link order`() {
      val collection = collection("resources")
      val embed = embed(title = "Snippet title", language = "kotlin", code = "println(1)")
      val asset = asset(filename = "main.kt", extension = "kt", alt = "sample")

      val card = card(
        collection = collection,
        question = "Uses resources",
        resourceLinks = listOf(embeddedLink(embed), assetLink(asset)),
      )

      //language=JSON
      val expectedShape = """
        {
          "items": [
            {
              "kind": "embed",
              "id": "${embed.id}",
              "title": "Snippet title"
            },
            {
              "kind": "code",
              "id": "${asset.id}",
              "filename": "main.kt"
            }
          ]
        }
      """.trimIndent()
      assertThat(expectedShape).contains("\"items\"")

      restClient.get()
        .uri("/api/cards/{id}/resources", card.id)
        .exchange()
        .expectStatus().isOk()
        .expectBody()
        .json(expectedShape)
        .jsonPath("$.items[1].url").exists()
    }

    @Test
    fun `get unknown card returns 404`() {
      restClient.get()
        .uri("/api/cards/{id}", UUID.randomUUID())
        .exchange()
        .expectStatus().isNotFound
    }
  }

  @Nested
  inner class EditingFlow {

    @Test
    fun `starting edit writes card content into configured local file`() {
      val collection = collection("edit")
      val embed = embed(title = "utils", code = "fun sum(a:Int,b:Int)=a+b")
      val asset = asset(filename = "image.png", extension = "png")
      val card = card(
        collection = collection,
        question = "Question with [[utils]]",
        answer = "Answer",
        resourceLinks = listOf(embeddedLink(embed), assetLink(asset)),
      )

      restClient.post()
        .uri("/api/cards/{id}/edit", card.id)
        .exchange()
        .expectStatus().isNoContent

      val content = awaitEditFileContent()
      assertThat(content.lineSequence().first().trim()).isEqualTo(card.id.toString())
      assertThat(content).contains("Question with [[utils]]")
      assertThat(content).contains("Answer")
      assertThat(content).contains("embedded;${embed.id};utils")
      assertThat(content).contains("asset;${asset.id};image")

      val fetchedEditFile = restClient.get()
        .uri("/api/cards/edit-file")
        .exchange()
        .expectStatus().isOk()
        .expectBody<EditFileResponse>()
        .returnResult()
        .responseBody!!
      assertThat(fetchedEditFile.content).isEqualTo(content)
    }

    @Test
    fun `watcher applies external file edits back to card in database`() {
      val collection = collection("watcher")
      val card = card(collection = collection, question = "Original question", answer = "Original answer")

      restClient.post()
        .uri("/api/cards/{id}/edit", card.id)
        .exchange()
        .expectStatus().isNoContent

      awaitEditFileContent()

      val editedContent = """
        ${card.id}

        ----------

        Updated question from external editor

        ----------

        Updated answer from external editor

        ----------
      """.trimIndent()

      ankiProperties.localFile().writeText(editedContent)
      Thread.sleep(160)
      ankiProperties.localFile().appendText("\n")

      awaitUntil(timeout = Duration.ofSeconds(6)) {
        val updated = cardRepository.findById(card.id).orElse(null) ?: return@awaitUntil false
        updated.questionText == "Updated question from external editor" &&
          updated.answerText == "Updated answer from external editor"
      }

      val updated = cardRepository.findById(card.id).orElseThrow()
      assertThat(updated.questionText).isEqualTo("Updated question from external editor")
      assertThat(updated.answerText).isEqualTo("Updated answer from external editor")
    }

    @Test
    fun `watcher adds resource links from lines below last delimiter`() {
      val collection = collection("watcher-add-resource")
      val embed = embed(title = "new-embed", code = "println(42)")
      val asset = asset(filename = "diagram.png", extension = "png")
      val card = card(collection = collection, question = "Q", answer = "A")

      restClient.post().uri("/api/cards/{id}/edit", card.id).exchange().expectStatus().isNoContent
      awaitEditFileContent()

      ankiProperties.localFile().writeText(
        editedContent(
          cardId = card.id,
          question = "Q",
          answer = "A",
          resourceLines = listOf(
            embeddedLine(embed),
            assetLine(asset),
          ),
        )
      )

      awaitUntil(timeout = Duration.ofSeconds(6)) {
        val updated = cardRepository.findById(card.id).orElse(null) ?: return@awaitUntil false
        updated.resourceLinks == listOf(
          embeddedLink(embed),
          assetLink(asset),
        )
      }

      val updated = cardRepository.findById(card.id).orElseThrow()
      assertThat(updated.resourceLinks).containsExactly(
        embeddedLink(embed),
        assetLink(asset),
      )
    }

    @Test
    fun `watcher removes resource links when list becomes empty`() {
      val collection = collection("watcher-remove-resource")
      val embed = embed(title = "existing-embed", code = "x")
      val asset = asset(filename = "file.png", extension = "png")
      val card = card(
        collection = collection,
        question = "Q",
        answer = "A",
        resourceLinks = listOf(embeddedLink(embed), assetLink(asset)),
      )

      restClient.post().uri("/api/cards/{id}/edit", card.id).exchange().expectStatus().isNoContent
      awaitEditFileContent()

      ankiProperties.localFile().writeText(
        editedContent(
          cardId = card.id,
          question = "Q",
          answer = "A",
          resourceLines = emptyList(),
        )
      )

      awaitUntil(timeout = Duration.ofSeconds(6)) {
        val updated = cardRepository.findById(card.id).orElse(null) ?: return@awaitUntil false
        updated.resourceLinks.isEmpty()
      }

      assertThat(cardRepository.findById(card.id).orElseThrow().resourceLinks).isEmpty()
    }

    @Test
    fun `watcher replaces resources and ignores malformed lines`() {
      val collection = collection("watcher-replace-resource")
      val oldEmbed = embed(title = "old", code = "old")
      val newAsset = asset(filename = "manual.pdf", extension = "pdf")
      val card = card(
        collection = collection,
        question = "Q",
        answer = "A",
        resourceLinks = listOf(embeddedLink(oldEmbed)),
      )

      restClient.post().uri("/api/cards/{id}/edit", card.id).exchange().expectStatus().isNoContent
      awaitEditFileContent()

      ankiProperties.localFile().writeText(
        editedContent(
          cardId = card.id,
          question = "Q2",
          answer = "A2",
          resourceLines = listOf(
            "// comment",
            "bad line",
            "broken, unknown, 123",
            assetLine(newAsset),
          ),
        )
      )

      awaitUntil(timeout = Duration.ofSeconds(6)) {
        val updated = cardRepository.findById(card.id).orElse(null) ?: return@awaitUntil false
        updated.questionText == "Q2" &&
          updated.answerText == "A2" &&
          updated.resourceLinks == listOf(assetLink(newAsset))
      }

      val updated = cardRepository.findById(card.id).orElseThrow()
      assertThat(updated.resourceLinks).containsExactly(assetLink(newAsset))
    }

    @Test
    fun `watcher edit triggers sync websocket message`() {
      val collection = collection("ws-sync")
      val card = card(collection = collection, question = "Q", answer = "A")

      val messages = LinkedBlockingQueue<String>()
      val wsSession = StandardWebSocketClient().execute(
        object : TextWebSocketHandler() {
          override fun handleTextMessage(session: WebSocketSession, message: TextMessage) {
            messages.add(message.payload)
          }
        },
        "ws://localhost:$port/ws/sync"
      ).get(5, TimeUnit.SECONDS)

      wsSession.use {
        restClient.post()
          .uri("/api/cards/{id}/edit", card.id)
          .exchange()
          .expectStatus().isNoContent

        awaitEditFileContent()

        ankiProperties.localFile().writeText(
          editedContent(
            cardId = card.id,
            question = "Updated Q",
            answer = "Updated A",
            resourceLines = emptyList(),
          )
        )

        assertThat(awaitMessage(messages) { it.startsWith("sync ") }).isEqualTo("sync ${card.id}")
      }
    }
  }

  @Nested
  inner class EditSessions {

    @BeforeEach
    fun endAnyLeftoverSession() {
      restClient.delete().uri("/api/cards/edit-session").exchange().expectStatus().isNoContent
    }

    private fun startEdit(cardId: UUID, query: String = "") =
      restClient.post().uri("/api/cards/{id}/edit$query", cardId).exchange()

    private fun currentSession(): EditSessionResponse =
      restClient.get().uri("/api/cards/edit-session").exchange()
        .expectStatus().isOk
        .expectBody<EditSessionResponse>()
        .returnResult()
        .responseBody!!

    @Test
    fun `no session at first and the started one is reported with its owner`() {
      assertThat(currentSession().session).isNull()
      val card = card(collection = collection("session"))

      startEdit(card.id, "?owner=cli").expectStatus().isNoContent

      val session = currentSession().session!!
      assertThat(session.cardId).isEqualTo(card.id)
      assertThat(session.owner).isEqualTo("cli")
    }

    @Test
    fun `owner defaults to web`() {
      val card = card(collection = collection("default-owner"))
      startEdit(card.id).expectStatus().isNoContent
      assertThat(currentSession().session!!.owner).isEqualTo("web")
    }

    @Test
    fun `unknown owner is rejected`() {
      val card = card(collection = collection("bad-owner"))
      startEdit(card.id, "?owner=robot").expectStatus().isBadRequest
    }

    @Test
    fun `other owner is refused with the holding session and nothing is overwritten`() {
      val collection = collection("conflict")
      val a = card(collection = collection, question = "Card A")
      val b = card(collection = collection, question = "Card B")
      startEdit(a.id, "?owner=cli").expectStatus().isNoContent
      val before = awaitEditFileContent()

      val conflict = startEdit(b.id, "?owner=web")
        .expectStatus().isEqualTo(409)
        .expectBody<EditConflictResponse>()
        .returnResult()
        .responseBody!!

      assertThat(conflict.session.cardId).isEqualTo(a.id)
      assertThat(conflict.session.owner).isEqualTo("cli")
      assertThat(currentSession().session!!.cardId).isEqualTo(a.id)
      assertThat(ankiProperties.localFile().readText()).isEqualTo(before)
    }

    @Test
    fun `takeover hands the session and the file to the new owner`() {
      val collection = collection("takeover")
      val a = card(collection = collection, question = "Card A")
      val b = card(collection = collection, question = "Card B")
      startEdit(a.id, "?owner=cli").expectStatus().isNoContent

      startEdit(b.id, "?owner=web&takeover=true").expectStatus().isNoContent

      val session = currentSession().session!!
      assertThat(session.cardId).isEqualTo(b.id)
      assertThat(session.owner).isEqualTo("web")
      assertThat(ankiProperties.localFile().readText().lineSequence().first().trim()).isEqualTo(b.id.toString())
    }

    @Test
    fun `same owner can move to another card without takeover`() {
      val collection = collection("switch")
      val a = card(collection = collection)
      val b = card(collection = collection)
      startEdit(a.id, "?owner=cli").expectStatus().isNoContent

      startEdit(b.id, "?owner=cli").expectStatus().isNoContent

      assertThat(currentSession().session!!.cardId).isEqualTo(b.id)
    }

    @Test
    fun `ending the session clears it and the watcher stops saving`() {
      val card = card(collection = collection("end"), question = "Original", answer = "A")
      startEdit(card.id).expectStatus().isNoContent
      awaitEditFileContent()

      restClient.delete().uri("/api/cards/edit-session").exchange().expectStatus().isNoContent
      assertThat(currentSession().session).isNull()

      ankiProperties.localFile().writeText(
        editedContent(card.id, question = "Changed after end", answer = "A", resourceLines = emptyList())
      )
      Thread.sleep(800)

      assertThat(cardRepository.findById(card.id).orElseThrow().questionText).isEqualTo("Original")
    }

    @Test
    fun `ending the session right after a write still saves that write`() {
      val card = card(collection = collection("end-flush"), question = "Original", answer = "A")
      startEdit(card.id, "?owner=cli").expectStatus().isNoContent
      awaitEditFileContent()

      ankiProperties.localFile().writeText(
        editedContent(card.id, question = "Written just before done", answer = "A", resourceLines = emptyList())
      )
      restClient.delete().uri("/api/cards/edit-session").exchange().expectStatus().isNoContent

      assertThat(cardRepository.findById(card.id).orElseThrow().questionText).isEqualTo("Written just before done")
    }

    @Test
    fun `switching cards right after a write saves the previous card and does not clobber the file`() {
      val collection = collection("switch-flush")
      val a = card(collection = collection, question = "A original", answer = "A")
      val b = card(collection = collection, question = "B original", answer = "B")
      startEdit(a.id, "?owner=cli").expectStatus().isNoContent
      awaitEditFileContent()

      ankiProperties.localFile().writeText(
        editedContent(a.id, question = "A edited", answer = "A", resourceLines = emptyList())
      )
      startEdit(b.id, "?owner=cli").expectStatus().isNoContent

      assertThat(cardRepository.findById(a.id).orElseThrow().questionText).isEqualTo("A edited")
      assertThat(ankiProperties.localFile().readText()).contains("B original")
    }

    @Test
    fun `restarting the same card right after a write keeps the write`() {
      val card = card(collection = collection("restart-flush"), question = "Original", answer = "A")
      startEdit(card.id, "?owner=cli").expectStatus().isNoContent
      awaitEditFileContent()

      ankiProperties.localFile().writeText(
        editedContent(card.id, question = "Typed in editor", answer = "A", resourceLines = emptyList())
      )
      startEdit(card.id, "?owner=cli").expectStatus().isNoContent

      assertThat(ankiProperties.localFile().readText()).contains("Typed in editor")
    }

    @Test
    fun `watcher never saves a file that holds another card to the session card`() {
      val collection = collection("foreign-file")
      val a = card(collection = collection, question = "Card A", answer = "A")
      val b = card(collection = collection, question = "Card B", answer = "B")
      startEdit(a.id).expectStatus().isNoContent
      awaitEditFileContent()

      ankiProperties.localFile().writeText(
        editedContent(b.id, question = "Overwritten", answer = "B", resourceLines = emptyList())
      )
      Thread.sleep(800)

      assertThat(cardRepository.findById(a.id).orElseThrow().questionText).isEqualTo("Card A")
      assertThat(cardRepository.findById(b.id).orElseThrow().questionText).isEqualTo("Card B")
    }

    @Test
    fun `resource append is refused when the file holds a different card than the session`() {
      val collection = collection("resource-mismatch")
      val a = card(collection = collection, question = "Card A")
      val b = card(collection = collection, question = "Card B")
      startEdit(a.id).expectStatus().isNoContent
      awaitEditFileContent()
      val foreign = editedContent(b.id, question = "Card B $$", answer = "B", resourceLines = emptyList())
      ankiProperties.localFile().writeText(foreign)

      restClient.post()
        .uri("/api/resources/embeds")
        .body(mapOf("title" to "snippet", "code" to "x = 1"))
        .exchange()
        .expectStatus().isEqualTo(409)

      assertThat(ankiProperties.localFile().readText()).isEqualTo(foreign)
    }

    @Test
    fun `session start and end are announced over the websocket`() {
      val card = card(collection = collection("ws-session"))
      val messages = LinkedBlockingQueue<String>()
      val wsSession = StandardWebSocketClient().execute(
        object : TextWebSocketHandler() {
          override fun handleTextMessage(session: WebSocketSession, message: TextMessage) {
            messages.add(message.payload)
          }
        },
        "ws://localhost:$port/ws/sync"
      ).get(5, TimeUnit.SECONDS)

      wsSession.use {
        startEdit(card.id, "?owner=cli").expectStatus().isNoContent
        assertThat(awaitMessage(messages) { it.startsWith("session:") })
          .isEqualTo("session:started cli ${card.id}")

        restClient.delete().uri("/api/cards/edit-session").exchange().expectStatus().isNoContent
        assertThat(awaitMessage(messages) { it.startsWith("session:") }).isEqualTo("session:ended")
      }
    }
  }

  @Nested
  inner class BulkImportBatchEndpoint {

    @Test
    fun `returns no batch when nothing has been announced`() {
      val response = fetchBatch()
      assertThat(response.batch).isNull()
    }

    @Test
    fun `announcing a batch exposes its json files with counts and ignores non-json files`() {
      val batchDir = Files.createTempDirectory("anki-batch-")
      Files.writeString(
        batchDir.resolve("Topic One.json"),
        """{"cards":[{"questionText":"Q1","answerText":"A1"}]}""",
      )
      Files.writeString(
        batchDir.resolve("Topic Two.json"),
        """{"cards":[{"questionText":"Q2","answerText":"A2"},{"questionText":"Q3","answerText":"A3"}]}""",
      )
      Files.writeString(batchDir.resolve("notes.txt"), "not json, should be ignored")
      val timestamp = Instant.parse("2026-01-01T12:00:00Z")

      announceBatch(timestamp, batchDir)

      val batch = fetchBatch().batch!!
      assertThat(batch.timestamp).isEqualTo(timestamp)
      assertThat(batch.dir).isEqualTo(batchDir.toString())
      assertThat(batch.files.map { it.fileName })
        .containsExactlyInAnyOrder("Topic One.json", "Topic Two.json")
      assertThat(batch.files.first { it.fileName == "Topic One.json" }.content)
        .contains("Q1")
    }

    @Test
    fun `re-announcing replaces the previous batch`() {
      val firstDir = Files.createTempDirectory("anki-batch-a-")
      val secondDir = Files.createTempDirectory("anki-batch-b-")
      Files.writeString(secondDir.resolve("New.json"), """{"cards":[]}""")

      announceBatch(Instant.now(), firstDir)
      announceBatch(Instant.now(), secondDir)

      val batch = fetchBatch().batch!!
      assertThat(batch.dir).isEqualTo(secondDir.toString())
      assertThat(batch.files.map { it.fileName }).containsExactly("New.json")
    }

    @Test
    fun `returns empty files when announced directory does not exist`() {
      val missingDir = Files.createTempDirectory("anki-batch-missing-").resolve("gone")

      announceBatch(Instant.now(), missingDir)

      assertThat(fetchBatch().batch!!.files).isEmpty()
    }

    private fun announceBatch(timestamp: Instant, dir: Path) {
      restClient.post()
        .uri("/api/cards/bulk-import-batch")
        .body(AnnounceBulkImportBatchRequest(timestamp = timestamp, dir = dir.toString()))
        .exchange()
        .expectStatus().isNoContent
    }

    private fun fetchBatch(): BatchResponse =
      restClient.get()
        .uri("/api/cards/bulk-import-batch")
        .exchange()
        .expectStatus().isOk()
        .expectBody<BatchResponse>()
        .returnResult()
        .responseBody!!
  }

  private fun createCollection(name: String): Collection =
    collectionRepository.save(Collection(name = name))

  // Small DSL-like builders to keep test setup readable.
  private fun collection(name: String = "collection"): Collection = createCollection(name)

  private fun card(
    collection: Collection,
    question: String = "",
    answer: String = "",
    sortOrder: Int = 0,
    resourceLinks: List<ResourceLink> = emptyList(),
    insertAfter: Boolean = false,
  ): CardItemData = createCard(
    CreateCardRequest(
      collectionId = collection.id,
      questionText = question,
      answerText = answer,
      resourceLinks = resourceLinks,
      sortOrder = sortOrder,
    ),
    insertAfter = insertAfter,
  )

  private fun embed(
    title: String = "embed",
    code: String = "code",
    language: String? = null,
    description: String? = null,
  ): Embed = embedRepository.save(Embed(title = title, code = code, language = language, description = description))

  private fun asset(
    filename: String = "file.png",
    extension: String = filename.substringAfterLast('.', ""),
    alt: String? = null,
    description: String? = null,
    s3Key: String = "assets/test/$filename",
  ): Asset = assetRepository.save(
    Asset(
      s3Key = s3Key,
      filename = filename,
      extension = extension,
      alt = alt,
      description = description,
    )
  )

  private fun embeddedLink(embed: Embed): ResourceLink = ResourceLink(embed.id, ResourceSource.EMBEDDED)

  private fun assetLink(asset: Asset): ResourceLink = ResourceLink(asset.id, ResourceSource.ASSET)

  private fun embeddedLine(embed: Embed, title: String = embed.title): String = "embedded;${embed.id};$title"

  private fun assetLine(asset: Asset, title: String = asset.filename): String = "asset;${asset.id};$title"

  private fun createCard(req: CreateCardRequest, insertAfter: Boolean = false): CardItemData =
    restClient.post()
      .uri("/api/cards?insertAfter={insertAfter}", insertAfter)
      .body(req)
      .exchange()
      .expectStatus().isCreated
      .expectBody<CardItemData>()
      .returnResult()
      .responseBody!!

  private fun updateCard(id: UUID, req: UpdateCardRequest): CardItemData =
    restClient.patch()
      .uri("/api/cards/{id}", id)
      .body(req)
      .exchange()
      .expectStatus().isOk
      .expectBody<CardItemData>()
      .returnResult()
      .responseBody!!

  private fun getCard(id: UUID): CardItemData =
    restClient.get()
      .uri("/api/cards/{id}", id)
      .exchange()
      .expectStatus().isOk
      .expectBody<CardItemData>()
      .returnResult()
      .responseBody!!

  private fun getCards(collectionId: UUID?): List<CardItemData> {
    val path = if (collectionId == null) "/api/cards" else "/api/cards?collectionId={collectionId}"
    val response = if (collectionId == null) {
      restClient.get().uri(path)
        .exchange()
        .expectStatus().isOk
        .expectBody<CardsResponse>()
        .returnResult()
        .responseBody!!
    } else {
      restClient.get().uri(path, collectionId)
        .exchange()
        .expectStatus().isOk
        .expectBody<CardsResponse>()
        .returnResult()
        .responseBody!!
    }
    return response.items
  }

  private fun awaitEditFileContent(): String {
    awaitUntil(timeout = Duration.ofSeconds(4)) { ankiProperties.localFile().exists() }
    return ankiProperties.localFile().readText()
  }

  private fun editedContent(
    cardId: UUID,
    question: String,
    answer: String,
    resourceLines: List<String>,
  ): String = buildString {
    appendLine(cardId)
    appendLine()
    appendLine("----------")
    appendLine()
    appendLine(question)
    appendLine()
    appendLine("----------")
    appendLine()
    appendLine(answer)
    appendLine()
    appendLine("----------")
    if (resourceLines.isNotEmpty()) {
      appendLine()
      resourceLines.forEach { appendLine(it) }
    }
  }

  private fun awaitUntil(
    timeout: Duration,
    interval: Duration = Duration.ofMillis(60),
    condition: () -> Boolean,
  ) {
    val deadline = System.currentTimeMillis() + timeout.toMillis()
    while (System.currentTimeMillis() < deadline) {
      if (condition()) return
      Thread.sleep(interval.toMillis())
    }
    check(condition()) { "Condition did not complete within ${timeout.toMillis()} ms" }
  }

  private data class EditFileResponse(val content: String)

  private data class EditSessionDto(val cardId: UUID, val owner: String)

  private data class EditSessionResponse(val session: EditSessionDto?)

  private data class EditConflictResponse(val message: String, val session: EditSessionDto)

  private fun awaitMessage(messages: LinkedBlockingQueue<String>, accept: (String) -> Boolean): String? {
    val deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5)
    while (System.nanoTime() < deadline) {
      val message = messages.poll(200, TimeUnit.MILLISECONDS) ?: continue
      if (accept(message)) return message
    }
    return null
  }

  private data class BulkImportFileDto(val fileName: String, val content: String)

  private data class BulkImportBatchDto(
    val timestamp: Instant,
    val dir: String,
    val files: List<BulkImportFileDto>,
  )

  private data class BatchResponse(val batch: BulkImportBatchDto?)

}


