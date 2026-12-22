package lev1.lev2.anki.ws

import lev1.lev2.anki.card.CardEditService
import lev1.lev2.anki.card.EditFileChangedEvent
import lev1.lev2.anki.card.EditSessionEndedEvent
import lev1.lev2.anki.card.EditSessionStartedEvent
import org.springframework.context.event.EventListener
import org.springframework.stereotype.Component
import org.springframework.web.socket.CloseStatus
import org.springframework.web.socket.TextMessage
import org.springframework.web.socket.WebSocketSession
import org.springframework.web.socket.handler.TextWebSocketHandler
import java.util.concurrent.CopyOnWriteArraySet

@Component
class SyncWebSocketHandler(
  private val cardEditService: CardEditService,
) : TextWebSocketHandler() {

  private val sessions = CopyOnWriteArraySet<WebSocketSession>()

  override fun afterConnectionEstablished(session: WebSocketSession) {
    sessions += session
    cardEditService.ensureWatching()
  }

  override fun afterConnectionClosed(session: WebSocketSession, status: CloseStatus) {
    sessions -= session
  }

  override fun handleTextMessage(session: WebSocketSession, message: TextMessage) {
    if (message.payload == "ping") session.sendMessage(TextMessage("pong"))
  }

  @EventListener
  fun onEditFileChanged(event: EditFileChangedEvent) {
    broadcast("sync ${event.cardId}")
  }

  @EventListener
  fun onEditSessionStarted(event: EditSessionStartedEvent) {
    broadcast("session:started ${event.session.owner.wire} ${event.session.cardId}")
  }

  @EventListener
  fun onEditSessionEnded(@Suppress("UNUSED_PARAMETER") event: EditSessionEndedEvent) {
    broadcast("session:ended")
  }

  fun broadcast(message: String) {
    sessions.filter { it.isOpen }.forEach { it.sendMessage(TextMessage(message)) }
  }
}
