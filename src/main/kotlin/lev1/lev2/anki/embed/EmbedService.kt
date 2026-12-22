package lev1.lev2.anki.embed

import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.annotation.Transactional
import org.springframework.web.server.ResponseStatusException
import java.util.*

data class CreateEmbedRequest(
  val title: String,
  val language: String? = null,
  val code: String,
  val description: String? = null,
)

@Service
class EmbedService(private val embedRepository: EmbedRepository) {

  fun getByIds(ids: List<UUID>): List<Embed> = embedRepository.findAllById(ids).toList()

  fun create(req: CreateEmbedRequest): Embed =
    embedRepository.save(
      Embed(title = req.title, language = req.language, code = req.code, description = req.description)
    )

  @Transactional
  fun updateCode(id: UUID, code: String): Embed {
    val existing = embedRepository.findByIdOrNull(id)
      ?: throw ResponseStatusException(HttpStatus.NOT_FOUND, "Embed not found")
    existing.code = code
    return embedRepository.save(existing)
  }
}
