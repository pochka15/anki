package lev1.lev2.anki.card

import lev1.lev2.anki.collection.Collection
import lev1.lev2.anki.collection.CollectionRepository
import lev1.lev2.anki.embed.EmbedRepository
import lev1.lev2.anki.settings.SettingsService
import org.assertj.core.api.Assertions.assertThat
import org.junit.jupiter.api.BeforeEach
import org.junit.jupiter.api.Test
import org.springframework.beans.factory.annotation.Autowired
import org.springframework.boot.test.context.SpringBootTest
import org.springframework.boot.testcontainers.service.connection.ServiceConnection
import org.springframework.test.context.DynamicPropertyRegistry
import org.springframework.test.context.DynamicPropertySource
import org.springframework.test.web.servlet.client.RestTestClient
import org.springframework.test.web.servlet.client.expectBody
import org.springframework.web.context.WebApplicationContext
import org.testcontainers.junit.jupiter.Container
import org.testcontainers.junit.jupiter.Testcontainers
import org.testcontainers.postgresql.PostgreSQLContainer
import java.io.File
import java.nio.file.Files
import java.nio.file.Path

@SpringBootTest(webEnvironment = SpringBootTest.WebEnvironment.RANDOM_PORT)
@Testcontainers
class BulkCardControllerIntegrationTest {

  companion object {
    @Container
    @ServiceConnection
    val postgres = PostgreSQLContainer("postgres:18")

    private val tempDir: Path = Files.createTempDirectory("anki-bulk-it-")
    private val bridgeFilePath: Path = tempDir.resolve("card-edit.txt")
    private val bulkResourcesDir: Path = tempDir.resolve("bulk-resources")

    @Suppress("unused")
    @JvmStatic
    @DynamicPropertySource
    fun registerProperties(registry: DynamicPropertyRegistry) {
      registry.add("anki.default-bridge-file-path") { bridgeFilePath.toString() }
      registry.add("anki.default-bulk-resources-dir") { bulkResourcesDir.toString() }
    }
  }

  @Autowired
  private lateinit var settingsService: SettingsService

  @Autowired
  private lateinit var collectionRepository: CollectionRepository

  @Autowired
  private lateinit var cardRepository: CardRepository

  @Autowired
  private lateinit var embedRepository: EmbedRepository

  private lateinit var restClient: RestTestClient

  @BeforeEach
  fun setUp(context: WebApplicationContext) {
    restClient = RestTestClient.bindToApplicationContext(context).build()
    embedRepository.deleteAll()
    cardRepository.deleteAll()
    collectionRepository.deleteAll()

    val dir = bulkResourcesDir.toFile()
    dir.listFiles()?.forEach { it.delete() }
    dir.mkdirs()

    Files.deleteIfExists(bridgeFilePath)
  }

  private fun collection(name: String = "bulk"): Collection =
    collectionRepository.save(Collection(name = name))

  private fun bulkFile(name: String, content: String): File =
    File(bulkResourcesDir.toFile(), name).also { it.writeText(content) }

  private fun writeBridgeFile(json: String) =
    bridgeFilePath.toFile().writeText(json)

  @Test
  fun `bulk import creates cards with resource links for referenced files only`() {
    val col = collection()

    bulkFile("quicksort.kt", "fun quicksort(list: List<Int>): List<Int> = TODO()")
    bulkFile("mergesort.ts", "export const mergesort = (arr: number[]) => arr")
    bulkFile("dijkstra.py", "def dijkstra(graph, start): pass")
    bulkFile("bloom.go", "package bloom")
    bulkFile("trie.rs", "pub struct Trie {}")

    writeBridgeFile(
      //language=JSON
      """
      {
        "cards": [
          { "questionText": "Explain [[quicksort]]", "answerText": "Divide and conquer" },
          { "questionText": "When to use [[mergesort]]?", "answerText": "Stable sort needed" }
        ]
      }
      """.trimIndent()
    )

    val result = restClient.post()
      .uri("/api/cards/bulk")
      .body(BulkImportRequest(collectionId = col.id))
      .exchange()
      .expectStatus().isOk
      .expectBody<CardsResponse>()
      .returnResult()
      .responseBody!!

    assertThat(result.items).hasSize(2)

    val embeds = embedRepository.findAll().toList()
    assertThat(embeds).hasSize(2)
    assertThat(embeds.map { it.title }).containsExactlyInAnyOrder("quicksort", "mergesort")

    // Cards carry resource links pointing to the correct embeds
    val quicksortCard = result.items.first { "quicksort" in it.questionText }
    assertThat(quicksortCard.resourceLinks).hasSize(1)
    assertThat(quicksortCard.resourceLinks.first().source).isEqualTo(ResourceSource.EMBEDDED)

    val mergesortCard = result.items.first { "mergesort" in it.questionText }
    assertThat(mergesortCard.resourceLinks).hasSize(1)

    // Unreferenced files are left untouched in the bulk dir
    assertThat(File(bulkResourcesDir.toFile(), "dijkstra.py")).exists()
    assertThat(File(bulkResourcesDir.toFile(), "bloom.go")).exists()
    assertThat(File(bulkResourcesDir.toFile(), "trie.rs")).exists()
  }

  @Test
  fun `bulk import assigns incrementing sort orders after existing cards`() {
    val col = collection()
    collectionRepository.save(Collection(name = "other"))

    // Pre-existing card in the collection with sortOrder 5
    cardRepository.save(Card(collection = col, questionText = "existing", sortOrder = 5))

    writeBridgeFile(
      //language=JSON
      """
      {
        "cards": [
          { "questionText": "A", "answerText": "" },
          { "questionText": "B", "answerText": "" }
        ]
      }
      """.trimIndent()
    )

    val result = restClient.post()
      .uri("/api/cards/bulk")
      .body(BulkImportRequest(collectionId = col.id))
      .exchange()
      .expectStatus().isOk
      .expectBody<CardsResponse>()
      .returnResult()
      .responseBody!!

    val sortOrders = result.items.map { it.sortOrder }.sorted()
    assertThat(sortOrders).containsExactly(6, 7)
  }

  @Test
  fun `bulk import accepts inline content without relying on bridge file`() {
    val col = collection()
    bulkFile("quicksort.kt", "fun quicksort(list: List<Int>): List<Int> = TODO()")

    val result = restClient.post()
      .uri("/api/cards/bulk")
      .body(
        BulkImportRequest(
          collectionId = col.id,
          content =
            //language=JSON
            """
            {
              "cards": [
                { "questionText": "Explain [[quicksort]]", "answerText": "Divide and conquer" }
              ]
            }
            """.trimIndent(),
        )
      )
      .exchange()
      .expectStatus().isOk
      .expectBody<CardsResponse>()
      .returnResult()
      .responseBody!!

    assertThat(result.items).hasSize(1)
    assertThat(result.items.first().resourceLinks).hasSize(1)
  }

  @Test
  fun `bulk import returns 400 when bridge file does not exist`() {
    val col = collection()
    // bridgeFilePath deliberately not created

    restClient.post()
      .uri("/api/cards/bulk")
      .body(BulkImportRequest(collectionId = col.id))
      .exchange()
      .expectStatus().isBadRequest
  }

  @Test
  fun `bulk import returns 404 when collection does not exist`() {
    writeBridgeFile("""{"cards":[]}""")

    restClient.post()
      .uri("/api/cards/bulk")
      .body(BulkImportRequest(collectionId = java.util.UUID.randomUUID()))
      .exchange()
      .expectStatus().isNotFound
  }

  @Test
  fun `list bulk resources returns names of all files in bulk dir`() {
    bulkFile("alpha.kt", "")
    bulkFile("beta.ts", "")
    bulkFile("gamma.py", "")

    val result = restClient.get()
      .uri("/api/resources/bulk")
      .exchange()
      .expectStatus().isOk
      .expectBody<BulkResourcesResponse>()
      .returnResult()
      .responseBody!!

    assertThat(result.names).containsExactlyInAnyOrder("alpha", "beta", "gamma")
  }

  @Test
  fun `bulk dir path returns the configured bulk resources directory`() {
    val result = restClient.get()
      .uri("/api/resources/bulk-dir-path")
      .exchange()
      .expectStatus().isOk
      .expectBody<PathResponse>()
      .returnResult()
      .responseBody!!

    assertThat(result.path).isEqualTo(bulkResourcesDir.toString())
  }

  private data class PathResponse(val path: String)

  @Test
  fun `updating a card links bulk files by name once`() {
    bulkFile("query.sql", "select 1")
    val card = cardRepository.save(Card(collection = collection(), questionText = "q", answerText = "a"))

    repeat(2) {
      restClient.patch().uri("/api/cards/${card.id}")
        .body(UpdateCardRequest(answerText = "a\n[[query]]", addResourcesFromBulkDir = listOf("query")))
        .exchange()
        .expectStatus().isOk
    }

    val saved = cardRepository.findByIdOrNull(card.id)!!
    assertThat(saved.answerText).isEqualTo("a\n[[query]]")
    assertThat(saved.resourceLinks).hasSize(1)
    assertThat(embedRepository.findAllById(saved.resourceLinks.map { it.id }).single().title).isEqualTo("query")
  }

  @Test
  fun `a missing bulk file leaves the card unchanged`() {
    bulkFile("query.sql", "select 1")
    val card = cardRepository.save(Card(collection = collection(), questionText = "q", answerText = "a"))

    restClient.patch().uri("/api/cards/${card.id}")
      .body(UpdateCardRequest(answerText = "changed", addResourcesFromBulkDir = listOf("query", "nope")))
      .exchange()
      .expectStatus().isBadRequest

    val saved = cardRepository.findByIdOrNull(card.id)!!
    assertThat(saved.answerText).isEqualTo("a")
    assertThat(saved.resourceLinks).isEmpty()
  }

  @Test
  fun `a binary bulk file that is not an image is refused and leaves the card unchanged`() {
    bulkFile("query.sql", "select 1")
    bulkResourcesDir.resolve("paper.pdf").toFile().writeBytes(byteArrayOf(0x25, 0x50, 0xC3.toByte(), 0x28))
    bulkFile("nul.txt", "a\u0000b")
    val card = cardRepository.save(Card(collection = collection(), questionText = "q", answerText = "a"))

    for (name in listOf("paper", "nul")) {
      restClient.patch().uri("/api/cards/${card.id}")
        .body(UpdateCardRequest(answerText = "changed", addResourcesFromBulkDir = listOf("query", name)))
        .exchange()
        .expectStatus().isBadRequest
    }

    assertThat(cardRepository.findByIdOrNull(card.id)!!.answerText).isEqualTo("a")
    assertThat(embedRepository.findAll()).isEmpty()
  }

  @Test
  fun `hidden files and directories are not bulk resources`() {
    bulkFile("query.sql", "select 1")
    bulkFile(".DS_Store", "x")
    bulkResourcesDir.resolve("bulk-import").toFile().mkdirs()

    val names = restClient.get().uri("/api/resources/bulk").exchange()
      .expectBody<BulkResourcesResponse>().returnResult().responseBody!!.names

    assertThat(names).containsExactly("query")
  }
}
