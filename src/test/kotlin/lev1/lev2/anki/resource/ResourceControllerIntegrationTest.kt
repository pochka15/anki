package lev1.lev2.anki.resource

import lev1.lev2.anki.asset.AssetRepository
import lev1.lev2.anki.embed.EmbedRepository
import org.assertj.core.api.Assertions.assertThat
import org.junit.jupiter.api.BeforeEach
import org.junit.jupiter.api.Nested
import org.junit.jupiter.api.Test
import org.springframework.beans.factory.annotation.Autowired
import org.springframework.boot.test.context.SpringBootTest
import org.springframework.boot.test.web.server.LocalServerPort
import org.springframework.boot.testcontainers.service.connection.ServiceConnection
import org.springframework.core.io.ClassPathResource
import org.springframework.http.MediaType
import org.springframework.http.client.MultipartBodyBuilder
import org.springframework.test.context.DynamicPropertyRegistry
import org.springframework.test.context.DynamicPropertySource
import org.springframework.test.web.servlet.client.RestTestClient
import org.springframework.test.web.servlet.client.expectBody
import org.testcontainers.containers.GenericContainer
import org.testcontainers.containers.wait.strategy.Wait
import org.testcontainers.junit.jupiter.Container
import org.testcontainers.junit.jupiter.Testcontainers
import org.testcontainers.postgresql.PostgreSQLContainer
import java.nio.file.Files
import java.nio.file.Path
import java.util.*

@SpringBootTest(webEnvironment = SpringBootTest.WebEnvironment.RANDOM_PORT)
@Testcontainers
class ResourceControllerIntegrationTest {

  companion object {
    @Container
    @ServiceConnection
    val postgres = PostgreSQLContainer("postgres:18")

    @Container
    val minio: GenericContainer<*> = GenericContainer("minio/minio:latest")
      .withCommand("server", "/data")
      .withExposedPorts(9000)
      .withEnv("MINIO_ROOT_USER", "minioadmin")
      .withEnv("MINIO_ROOT_PASSWORD", "minioadmin")
      .waitingFor(Wait.forHttp("/minio/health/live").forPort(9000))

    private val tempDir: Path = Files.createTempDirectory("anki-resource-it-")
    private val bridgeFilePath: Path = tempDir.resolve("edit.txt")

    @Suppress("unused", "HttpUrlsUsage")
    @JvmStatic
    @DynamicPropertySource
    fun configureProperties(registry: DynamicPropertyRegistry) {
      registry.add("s3.endpoint") { "http://${minio.host}:${minio.getMappedPort(9000)}" }
      registry.add("anki.default-bridge-file-path") { bridgeFilePath.toString() }
      registry.add("anki.default-bulk-resources-dir") { tempDir.resolve("bulk").toString() }
    }
  }

  @LocalServerPort
  private var port: Int = 0

  @Autowired
  private lateinit var embedRepository: EmbedRepository

  @Autowired
  private lateinit var assetRepository: AssetRepository

  private lateinit var restClient: RestTestClient

  private val cardId: UUID = UUID.randomUUID()

  @BeforeEach
  fun setUp() {
    restClient = RestTestClient.bindToServer().baseUrl("http://localhost:$port").build()
    embedRepository.deleteAll()
    assetRepository.deleteAll()
    Files.deleteIfExists(bridgeFilePath)
  }

  private fun writeBridgeFile(content: String) {
    Files.createDirectories(bridgeFilePath.parent)
    bridgeFilePath.toFile().writeText(content)
  }

  private fun editContent(withPlaceholder: Boolean = false): String = buildString {
    appendLine(cardId)
    appendLine()
    appendLine("----------")
    appendLine()
    appendLine(if (withPlaceholder) "Question with $$ here" else "Question")
    appendLine()
    appendLine("----------")
    appendLine()
    appendLine("Answer")
    appendLine()
    appendLine("----------")
    appendLine()
  }

  @Nested
  inner class Embeds {

    @Test
    fun `no bridge file returns 400`() {
      restClient.post()
        .uri("/api/resources/embeds")
        .body(EmbedRequest(title = "snippet", code = "x = 1"))
        .exchange()
        .expectStatus().isBadRequest
    }

    @Test
    fun `returns correct response`() {
      writeBridgeFile(editContent())

      val response = createEmbed(EmbedRequest(title = "my-snippet", code = "println(42)"))

      assertThat(response.success).isTrue()
      assertThat(response.cardId).isEqualTo(cardId)
      assertThat(response.kind).isEqualTo("embedded")
      assertThat(response.title).isEqualTo("my-snippet")
      assertThat(response.resourceId).isNotNull()
    }

    @Test
    fun `replaces placeholder with title link and appends resource line`() {
      writeBridgeFile(editContent(withPlaceholder = true))

      val response = createEmbed(EmbedRequest(title = "utils", code = "fun f() = 1"))

      val file = bridgeFilePath.toFile().readText()
      assertThat(file).doesNotContain("$$")
      assertThat(file).contains("[[utils]]")
      assertThat(file).contains("embedded;${response.resourceId};utils")
    }

    @Test
    fun `without placeholder appends resource line at bottom`() {
      writeBridgeFile(editContent(withPlaceholder = false))

      val response = createEmbed(EmbedRequest(title = "utils", code = "fun f() = 1"))

      val file = bridgeFilePath.toFile().readText()
      assertThat(file).doesNotContain("[[utils]]")
      assertThat(file.trim()).endsWith("embedded;${response.resourceId};utils")
    }

    @Test
    fun `persists embed to database`() {
      writeBridgeFile(editContent())

      val response = createEmbed(EmbedRequest(title = "saved", code = "val x = 42", language = "kotlin"))

      val embed = embedRepository.findById(response.resourceId).orElseThrow()
      assertThat(embed.title).isEqualTo("saved")
      assertThat(embed.code).isEqualTo("val x = 42")
      assertThat(embed.language).isEqualTo("kotlin")
    }

    private fun createEmbed(req: EmbedRequest): ResourceResponse =
      restClient.post()
        .uri("/api/resources/embeds")
        .body(req)
        .exchange()
        .expectStatus().isOk
        .expectBody<ResourceResponse>()
        .returnResult()
        .responseBody!!
  }

  @Nested
  inner class Images {

    @Test
    fun `no bridge file returns 400`() {
      restClient.post()
        .uri("/api/resources/images")
        .contentType(MediaType.MULTIPART_FORM_DATA)
        .body(imageBody())
        .exchange()
        .expectStatus().isBadRequest
    }

    @Test
    fun `returns correct response`() {
      writeBridgeFile(editContent())

      val response = createImage()

      assertThat(response.success).isTrue()
      assertThat(response.cardId).isEqualTo(cardId)
      assertThat(response.kind).isEqualTo("image")
      assertThat(response.resourceId).isNotNull()
    }

    @Test
    fun `derives title from filename when no title given`() {
      writeBridgeFile(editContent())

      val response = createImage()

      assertThat(response.title).isEqualTo("sample")
    }

    @Test
    fun `uses custom title when provided`() {
      writeBridgeFile(editContent())

      val response = createImage(title = "my-diagram")

      assertThat(response.title).isEqualTo("my-diagram")
    }

    @Test
    fun `replaces placeholder with title link and appends resource line`() {
      writeBridgeFile(editContent(withPlaceholder = true))

      val response = createImage(title = "diagram")

      val file = bridgeFilePath.toFile().readText()
      assertThat(file).doesNotContain("$$")
      assertThat(file).contains("[[diagram]]")
      assertThat(file).contains("asset;${response.resourceId};diagram")
    }

    @Test
    fun `without placeholder appends resource line at bottom`() {
      writeBridgeFile(editContent(withPlaceholder = false))

      val response = createImage()

      val file = bridgeFilePath.toFile().readText()
      assertThat(file).doesNotContain("[[")
      assertThat(file.trim()).endsWith("asset;${response.resourceId};${response.title}")
    }

    @Test
    fun `resource line survives parse round-trip as asset link`() {
      writeBridgeFile(editContent(withPlaceholder = false))

      val response = createImage(title = "diagram")

      val fileContent = bridgeFilePath.toFile().readText()
      val parsed = lev1.lev2.anki.card.CardSerialization.parse(fileContent)
      assertThat(parsed).isNotNull()
      assertThat(parsed!!.resourceLinks).hasSize(1)
      assertThat(parsed.resourceLinks[0].id).isEqualTo(response.resourceId)
      assertThat(parsed.resourceLinks[0].source).isEqualTo(lev1.lev2.anki.card.ResourceSource.ASSET)
    }

    @Test
    fun `persists asset to database`() {
      writeBridgeFile(editContent())

      val response = createImage()

      val asset = assetRepository.findById(response.resourceId).orElseThrow()
      assertThat(asset.filename).isEqualTo("sample.jpg")
      assertThat(asset.extension).isEqualTo("jpg")
    }

    private fun imageBody() = MultipartBodyBuilder().apply {
      part("file", ClassPathResource("files/sample.jpg")).contentType(MediaType.IMAGE_JPEG)
    }.build()

    private fun createImage(title: String? = null): ResourceResponse {
      val uri = if (title != null) "/api/resources/images?title=$title" else "/api/resources/images"
      return restClient.post()
        .uri(uri)
        .contentType(MediaType.MULTIPART_FORM_DATA)
        .body(imageBody())
        .exchange()
        .expectStatus().isOk
        .expectBody<ResourceResponse>()
        .returnResult()
        .responseBody!!
    }
  }
}
