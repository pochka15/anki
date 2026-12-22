package lev1.lev2.anki.embed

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
class EmbedControllerIntegrationTest {

  companion object {
    @Container
    @ServiceConnection
    val postgres = PostgreSQLContainer("postgres:18")
  }

  @Autowired
  private lateinit var embedRepository: EmbedRepository

  private lateinit var restClient: RestTestClient

  @BeforeEach
  fun setUp(context: WebApplicationContext) {
    restClient = RestTestClient.bindToApplicationContext(context).build()
    embedRepository.deleteAll()
  }

  @Test
  fun `create embed returns all fields with generated id`() {
    val created = createEmbed(
      CreateEmbedRequest(
        title = "My snippet",
        language = "kotlin",
        code = "println(\"hello\")",
        description = "A hello-world example",
      )
    )

    assertThat(created.id).isNotNull()
    assertThat(created.title).isEqualTo("My snippet")
    assertThat(created.language).isEqualTo("kotlin")
    assertThat(created.code).isEqualTo("println(\"hello\")")
    assertThat(created.description).isEqualTo("A hello-world example")
  }

  @Test
  fun `create embed with optional fields absent`() {
    val created = createEmbed(CreateEmbedRequest(title = "Minimal", code = "x = 1"))

    assertThat(created.language).isNull()
    assertThat(created.description).isNull()
  }

  @Test
  fun `get by ids returns matching embeds`() {
    val a = createEmbed(CreateEmbedRequest(title = "A", code = "a"))
    val b = createEmbed(CreateEmbedRequest(title = "B", code = "b"))
    createEmbed(CreateEmbedRequest(title = "C", code = "c"))

    val result = getByIds(listOf(a.id, b.id))

    assertThat(result.map { it.id }).containsExactlyInAnyOrder(a.id, b.id)
    assertThat(result.map { it.title }).containsExactlyInAnyOrder("A", "B")
  }

  @Test
  fun `update code changes only code field`() {
    val created = createEmbed(
      CreateEmbedRequest(title = "snippet", language = "java", code = "old code", description = "desc")
    )

    val updated = updateCode(created.id)

    assertThat(updated.id).isEqualTo(created.id)
    assertThat(updated.code).isEqualTo("new code")
    assertThat(updated.title).isEqualTo(created.title)
    assertThat(updated.language).isEqualTo(created.language)
    assertThat(updated.description).isEqualTo(created.description)
  }

  @Test
  fun `update code on unknown id returns 404`() {
    restClient.patch()
      .uri("/api/embeds/{id}/code", UUID.randomUUID())
      .body(UpdateCodeRequest("some code"))
      .exchange()
      .expectStatus().isNotFound
  }

  private fun createEmbed(req: CreateEmbedRequest): EmbedItemData =
    restClient.post()
      .uri("/api/embeds")
      .body(req)
      .exchange()
      .expectStatus().isCreated
      .expectBody<EmbedItemData>()
      .returnResult()
      .responseBody!!

  private fun getByIds(ids: List<UUID>): List<EmbedItemData> =
    restClient.get()
      .uri("/api/embeds?" + ids.joinToString("&") { "ids=$it" })
      .exchange()
      .expectStatus().isOk
      .expectBody<EmbedsResponse>()
      .returnResult()
      .responseBody!!
      .items

  private fun updateCode(id: UUID): EmbedItemData =
    restClient.patch()
      .uri("/api/embeds/{id}/code", id)
      .body(UpdateCodeRequest("new code"))
      .exchange()
      .expectStatus().isOk
      .expectBody<EmbedItemData>()
      .returnResult()
      .responseBody!!
}