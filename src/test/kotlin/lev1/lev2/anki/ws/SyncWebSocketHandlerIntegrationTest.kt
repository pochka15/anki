package lev1.lev2.anki.ws

import lev1.lev2.anki.card.BridgeFileChangedEvent
import org.assertj.core.api.Assertions.assertThat
import org.junit.jupiter.api.Test
import org.springframework.beans.factory.annotation.Autowired
import org.springframework.boot.test.context.SpringBootTest
import org.springframework.boot.test.web.server.LocalServerPort
import org.springframework.boot.testcontainers.service.connection.ServiceConnection
import org.springframework.context.ApplicationEventPublisher
import org.springframework.web.socket.TextMessage
import org.springframework.web.socket.WebSocketSession
import org.springframework.web.socket.client.standard.StandardWebSocketClient
import org.springframework.web.socket.handler.TextWebSocketHandler
import org.testcontainers.junit.jupiter.Container
import org.testcontainers.junit.jupiter.Testcontainers
import org.testcontainers.postgresql.PostgreSQLContainer
import java.util.*
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit

@SpringBootTest(webEnvironment = SpringBootTest.WebEnvironment.RANDOM_PORT)
@Testcontainers
class SyncWebSocketHandlerIntegrationTest {

  companion object {
    @Container
    @ServiceConnection
    val postgres = PostgreSQLContainer("postgres:18")
  }

  @LocalServerPort
  private var port: Int = 0

  @Autowired
  private lateinit var eventPublisher: ApplicationEventPublisher

  private fun connect(): Pair<WebSocketSession, LinkedBlockingQueue<String>> {
    val messages = LinkedBlockingQueue<String>()
    val session = StandardWebSocketClient().execute(
      object : TextWebSocketHandler() {
        override fun handleTextMessage(session: WebSocketSession, message: TextMessage) {
          messages.add(message.payload)
        }
      },
      "ws://localhost:$port/ws/sync"
    ).get(5, TimeUnit.SECONDS)
    return session to messages
  }

  @Test
  fun `ping pong over real websocket`() {
    val (session, messages) = connect()
    session.use { session ->
      session.sendMessage(TextMessage("ping"))
      assertThat(messages.poll(2, TimeUnit.SECONDS)).isEqualTo("pong")
    }
  }

  @Test
  fun `bridge file changed event reaches all connected clients`() {
    val (session1, messages1) = connect()
    val (session2, messages2) = connect()
    try {
      val cardId = UUID.randomUUID()
      eventPublisher.publishEvent(BridgeFileChangedEvent(cardId))
      assertThat(messages1.poll(2, TimeUnit.SECONDS)).isEqualTo("sync $cardId")
      assertThat(messages2.poll(2, TimeUnit.SECONDS)).isEqualTo("sync $cardId")
    } finally {
      session1.close()
      session2.close()
    }
  }

  @Test
  fun `disconnected client does not receive broadcast`() {
    val (session, messages) = connect()
    session.close()
    Thread.sleep(100) // allow close handshake to propagate
    eventPublisher.publishEvent(BridgeFileChangedEvent(UUID.randomUUID()))
    assertThat(messages.poll(500, TimeUnit.MILLISECONDS)).isNull()
  }
}
