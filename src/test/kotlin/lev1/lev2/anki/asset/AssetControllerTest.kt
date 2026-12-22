package lev1.lev2.anki.asset

import org.assertj.core.api.Assertions.assertThat
import org.junit.jupiter.api.BeforeEach
import org.junit.jupiter.api.Test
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

@SpringBootTest(webEnvironment = SpringBootTest.WebEnvironment.RANDOM_PORT)
@Testcontainers
class AssetControllerTest {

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

        @Suppress("unused")
        @DynamicPropertySource
        @JvmStatic
        fun configureS3(registry: DynamicPropertyRegistry) {
            registry.add("s3.endpoint") { "http://${minio.host}:${minio.getMappedPort(9000)}" }
        }
    }

    @LocalServerPort
    private var port: Int = 0

    private lateinit var restClient: RestTestClient

    @BeforeEach
    fun setUp() {
        restClient = RestTestClient.bindToServer().baseUrl("http://localhost:$port").build()
    }

    private fun multipartFile(resource: ClassPathResource, mediaType: MediaType) =
        MultipartBodyBuilder().apply {
            part("file", resource).contentType(mediaType)
        }.build()

    @Test
    fun `upload jpeg returns asset metadata`() {
        val asset = restClient.post()
            .uri("/api/assets")
            .contentType(MediaType.MULTIPART_FORM_DATA)
            .body(multipartFile(ClassPathResource("files/sample.jpg"), MediaType.IMAGE_JPEG))
            .exchange()
            .expectStatus().isCreated
            .expectBody<AssetItemData>()
            .returnResult()
            .responseBody!!

        assertThat(asset.filename).isEqualTo("sample.jpg")
        assertThat(asset.extension).isEqualTo("jpg")
        assertThat(asset.id).isNotNull()
    }

    @Test
    fun `upload kotlin file returns asset metadata`() {
        val asset = restClient.post()
            .uri("/api/assets")
            .contentType(MediaType.MULTIPART_FORM_DATA)
            .body(multipartFile(ClassPathResource("files/HelloWorld.kt"), MediaType.TEXT_PLAIN))
            .exchange()
            .expectStatus().isCreated
            .expectBody<AssetItemData>()
            .returnResult()
            .responseBody!!

        assertThat(asset.filename).isEqualTo("HelloWorld.kt")
        assertThat(asset.extension).isEqualTo("kt")
        assertThat(asset.id).isNotNull()
    }

    @Test
    fun `get presigned url returns signed url for uploaded file`() {
        val assetId = restClient.post()
            .uri("/api/assets")
            .contentType(MediaType.MULTIPART_FORM_DATA)
            .body(multipartFile(ClassPathResource("files/sample.jpg"), MediaType.IMAGE_JPEG))
            .exchange()
            .expectStatus().isCreated
            .expectBody<AssetItemData>()
            .returnResult()
            .responseBody!!.id

        val urlResponse = restClient.get()
            .uri("/api/assets/$assetId/url")
            .exchange()
            .expectStatus().isOk
            .expectBody<PresignedUrlResponse>()
            .returnResult()
            .responseBody!!

        assertThat(urlResponse.url).contains("sample.jpg")
        assertThat(urlResponse.url).contains("X-Amz-Signature")
    }
}