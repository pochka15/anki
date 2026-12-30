package lev1.lev2.anki.settings

import lev1.lev2.anki.card.Card
import lev1.lev2.anki.card.CardEditService
import lev1.lev2.anki.card.CardRepository
import lev1.lev2.anki.collection.Collection
import lev1.lev2.anki.collection.CollectionRepository
import org.assertj.core.api.Assertions.assertThat
import org.junit.jupiter.api.AfterEach
import org.junit.jupiter.api.BeforeEach
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.io.TempDir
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
import java.nio.file.Files
import java.nio.file.Path

@SpringBootTest
@Testcontainers
class SettingsControllerIntegrationTest {

  companion object {
    @Container
    @ServiceConnection
    val postgres = PostgreSQLContainer("postgres:18")

    private val defaults: Path = Files.createTempDirectory("anki-settings-it-")

    @Suppress("unused")
    @JvmStatic
    @DynamicPropertySource
    fun registerProperties(registry: DynamicPropertyRegistry) {
      registry.add("anki.default-bridge-file-path") { defaults.resolve("bridge.txt").toString() }
      registry.add("anki.default-bulk-resources-dir") { defaults.resolve("bulk").toString() }
    }
  }

  @TempDir
  private lateinit var dir: Path

  @Autowired
  private lateinit var settingsRepository: SettingsRepository

  @Autowired
  private lateinit var cardEditService: CardEditService

  @Autowired
  private lateinit var cardRepository: CardRepository

  @Autowired
  private lateinit var collectionRepository: CollectionRepository

  private lateinit var restClient: RestTestClient

  @BeforeEach
  fun setUp(context: WebApplicationContext) {
    restClient = RestTestClient.bindToApplicationContext(context).build()
  }

  @AfterEach
  fun reset() {
    cardEditService.endEdit()
    cardEditService.moveBridgeFile { settingsRepository.deleteAll() }
  }

  private fun settings(): SettingsData =
    restClient.get().uri("/api/settings").exchange().expectStatus().isOk
      .expectBody<SettingsData>().returnResult().responseBody!!

  private fun update(req: UpdateSettingsRequest) =
    restClient.patch().uri("/api/settings").body(req).exchange()

  private fun rejection(req: UpdateSettingsRequest, status: Int): String =
    update(req).expectStatus().isEqualTo(status)
      .expectBody<Map<String, String>>().returnResult().responseBody!!.getValue("message")

  private fun card(): Card {
    val collection = collectionRepository.save(Collection(name = "settings"))
    return cardRepository.save(Card(collection = collection, questionText = "Q", answerText = "A"))
  }

  @Test
  fun `defaults are used until a path is saved, and one field can change alone`() {
    val defaultFile = defaults.resolve("bridge.txt").toString()
    assertThat(settings()).isEqualTo(SettingsData(defaultFile, defaults.resolve("bulk").toString()))

    update(UpdateSettingsRequest(bulkResourcesDir = " $dir ")).expectStatus().isOk

    assertThat(settings()).isEqualTo(SettingsData(defaultFile, dir.toString()))
  }

  @Test
  fun `a home path is expanded`() {
    update(UpdateSettingsRequest(bulkResourcesDir = "~")).expectStatus().isOk
    assertThat(settings().bulkResourcesDir).isEqualTo(System.getProperty("user.home"))
  }

  @Test
  fun `unusable paths are rejected and nothing is saved`() {
    val before = settings()

    assertThat(rejection(UpdateSettingsRequest(bridgeFilePath = "bridge.txt"), 400)).contains("absolute path")
    assertThat(rejection(UpdateSettingsRequest(bridgeFilePath = "$dir"), 400)).contains("is a folder")
    assertThat(rejection(UpdateSettingsRequest(bridgeFilePath = "$dir/nope/b.txt"), 400)).contains("does not exist")
    assertThat(rejection(UpdateSettingsRequest(bridgeFilePath = "$dir/b.txt", bulkResourcesDir = "$dir/nope"), 400))
      .contains("does not exist")

    assertThat(settings()).isEqualTo(before)
  }

  @Test
  fun `the bridge file cannot move while a card is open in it`() {
    cardEditService.startEdit(card())
    val before = settings()

    val message = rejection(UpdateSettingsRequest(bridgeFilePath = "$dir/b.txt"), 409)

    assertThat(message).contains("finish editing")
    assertThat(settings()).isEqualTo(before)
    update(UpdateSettingsRequest(bulkResourcesDir = "$dir")).expectStatus().isOk
  }

  @Test
  fun `after a move the new file is written and watched`() {
    cardEditService.ensureWatching()
    val moved = dir.resolve("moved.txt").toFile()
    update(UpdateSettingsRequest(bridgeFilePath = moved.path)).expectStatus().isOk
    val card = card()

    cardEditService.startEdit(card)
    assertThat(moved.readText()).contains(card.id.toString())
    Thread.sleep(500)
    moved.writeText(moved.readText().replace("Q", "Edited in the new file"))

    val deadline = System.currentTimeMillis() + 15_000
    while (System.currentTimeMillis() < deadline && question(card) == "Q") Thread.sleep(200)
    assertThat(question(card)).isEqualTo("Edited in the new file")
  }

  private fun question(card: Card) = cardRepository.findById(card.id).orElseThrow().questionText
}
