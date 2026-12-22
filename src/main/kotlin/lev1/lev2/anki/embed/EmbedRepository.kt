package lev1.lev2.anki.embed

import lev1.lev2.anki.common.ExposedRepository
import org.jetbrains.exposed.v1.core.ResultRow
import org.jetbrains.exposed.v1.core.eq
import org.jetbrains.exposed.v1.core.inList
import org.jetbrains.exposed.v1.jdbc.deleteAll
import org.jetbrains.exposed.v1.jdbc.insert
import org.jetbrains.exposed.v1.jdbc.selectAll
import org.jetbrains.exposed.v1.jdbc.update
import org.springframework.transaction.annotation.Transactional
import java.util.*

private fun ResultRow.toEmbed() = Embed(
  id = this[EmbedsTable.id].value,
  title = this[EmbedsTable.title],
  language = this[EmbedsTable.language],
  code = this[EmbedsTable.code],
  description = this[EmbedsTable.description],
)

@ExposedRepository
class EmbedRepository {
  fun findById(id: UUID): Optional<Embed> = Optional.ofNullable(findByIdOrNull(id))

  fun findByIdOrNull(id: UUID): Embed? =
    EmbedsTable.selectAll().where { EmbedsTable.id eq id }.map { it.toEmbed() }.singleOrNull()

  fun findAll(): List<Embed> = EmbedsTable.selectAll().map { it.toEmbed() }

  fun findAllById(ids: Collection<UUID>): List<Embed> =
    if (ids.isEmpty()) emptyList()
    else EmbedsTable.selectAll().where { EmbedsTable.id inList ids }.map { it.toEmbed() }

  @Transactional
  fun save(embed: Embed): Embed {
    val exists = findByIdOrNull(embed.id) != null
    if (exists) {
      EmbedsTable.update({ EmbedsTable.id eq embed.id }) {
        it[title] = embed.title
        it[language] = embed.language
        it[code] = embed.code
        it[description] = embed.description
      }
    } else {
      EmbedsTable.insert {
        it[id] = embed.id
        it[title] = embed.title
        it[language] = embed.language
        it[code] = embed.code
        it[description] = embed.description
      }
    }
    return embed
  }

  @Transactional
  fun deleteAll() {
    EmbedsTable.deleteAll()
  }
}
