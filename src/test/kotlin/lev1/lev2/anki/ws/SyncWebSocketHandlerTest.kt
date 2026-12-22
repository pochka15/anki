package lev1.lev2.anki.ws

import lev1.lev2.anki.card.CardEditService
import lev1.lev2.anki.card.EditFileChangedEvent
import lev1.lev2.anki.card.EditOwner
import lev1.lev2.anki.card.EditSession
import lev1.lev2.anki.card.EditSessionEndedEvent
import lev1.lev2.anki.card.EditSessionStartedEvent
import org.junit.jupiter.api.Test
import org.mockito.BDDMockito.given
import org.mockito.Mockito.*
import org.springframework.web.socket.CloseStatus
import org.springframework.web.socket.TextMessage
import org.springframework.web.socket.WebSocketSession
import java.util.*

class SyncWebSocketHandlerTest {

  private val cardEditService: CardEditService = mock(CardEditService::class.java)
  private val handler = SyncWebSocketHandler(cardEditService)

  private fun openSession(): WebSocketSession = mock(WebSocketSession::class.java).also {
    given(it.isOpen).willReturn(true)
  }

  private fun closedSession(): WebSocketSession = mock(WebSocketSession::class.java).also {
    given(it.isOpen).willReturn(false)
  }

  @Test
  fun `ping replies with pong`() {
    val session = openSession()
    handler.handleMessage(session, TextMessage("ping"))
    verify(session).sendMessage(TextMessage("pong"))
  }

  @Test
  fun `other messages are ignored`() {
    val session = openSession()
    handler.handleMessage(session, TextMessage("hello"))
    verifyNoInteractions(session)
  }

  @Test
  fun `connection established starts watcher and tracks session`() {
    val session = openSession()
    handler.afterConnectionEstablished(session)
    verify(cardEditService).ensureWatching()
    handler.broadcast("test")
    verify(session).sendMessage(TextMessage("test"))
  }

  @Test
  fun `connection closed removes session from broadcasts`() {
    val session = openSession()
    handler.afterConnectionEstablished(session)
    handler.afterConnectionClosed(session, CloseStatus.NORMAL)
    handler.broadcast("test")
    verify(session, never()).sendMessage(TextMessage("test"))
  }

  @Test
  fun `edit file changed broadcasts sync to open sessions only`() {
    val open1 = openSession()
    val open2 = openSession()
    val closed = closedSession()
    listOf(open1, open2, closed).forEach { handler.afterConnectionEstablished(it) }

    val cardId = UUID.randomUUID()
    handler.onEditFileChanged(EditFileChangedEvent(cardId))

    verify(open1).sendMessage(TextMessage("sync $cardId"))
    verify(open2).sendMessage(TextMessage("sync $cardId"))
    verify(closed, never()).sendMessage(TextMessage("sync $cardId"))
  }

  @Test
  fun `session started and ended are broadcast with owner and card`() {
    val open = openSession()
    handler.afterConnectionEstablished(open)
    val cardId = UUID.randomUUID()

    handler.onEditSessionStarted(EditSessionStartedEvent(EditSession(cardId, EditOwner.CLI)))
    handler.onEditSessionEnded(EditSessionEndedEvent)

    verify(open).sendMessage(TextMessage("session:started cli $cardId"))
    verify(open).sendMessage(TextMessage("session:ended"))
  }

  @Test
  fun `multiple sessions all receive broadcast`() {
    val sessions = (1..3).map { openSession() }
    sessions.forEach { handler.afterConnectionEstablished(it) }

    handler.broadcast("hello")

    sessions.forEach { verify(it).sendMessage(TextMessage("hello")) }
  }

  @Test
  fun `broadcast count matches open sessions`() {
    val open = (1..2).map { openSession() }
    val closed = (1..2).map { closedSession() }
    (open + closed).forEach { handler.afterConnectionEstablished(it) }

    handler.broadcast("msg")

    open.forEach { verify(it).sendMessage(TextMessage("msg")) }
    closed.forEach { verify(it, never()).sendMessage(TextMessage("msg")) }
  }
}
