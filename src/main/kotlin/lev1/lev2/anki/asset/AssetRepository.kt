package lev1.lev2.anki.asset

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

private fun ResultRow.toAsset() = Asset(
  id = this[AssetsTable.id].value,
  s3Key = this[AssetsTable.s3Key],
  filename = this[AssetsTable.filename],
  extension = this[AssetsTable.extension],
  alt = this[AssetsTable.alt],
  description = this[AssetsTable.description],
)

@ExposedRepository
class AssetRepository {
  fun findById(id: UUID): Optional<Asset> = Optional.ofNullable(findByIdOrNull(id))

  fun findByIdOrNull(id: UUID): Asset? =
    AssetsTable.selectAll().where { AssetsTable.id eq id }.map { it.toAsset() }.singleOrNull()

  fun findAllById(ids: Collection<UUID>): List<Asset> =
    if (ids.isEmpty()) emptyList()
    else AssetsTable.selectAll().where { AssetsTable.id inList ids }.map { it.toAsset() }

  @Transactional
  fun save(asset: Asset): Asset {
    val exists = findByIdOrNull(asset.id) != null
    if (exists) {
      AssetsTable.update({ AssetsTable.id eq asset.id }) {
        it[s3Key] = asset.s3Key
        it[filename] = asset.filename
        it[extension] = asset.extension
        it[alt] = asset.alt
        it[description] = asset.description
      }
    } else {
      AssetsTable.insert {
        it[id] = asset.id
        it[s3Key] = asset.s3Key
        it[filename] = asset.filename
        it[extension] = asset.extension
        it[alt] = asset.alt
        it[description] = asset.description
      }
    }
    return asset
  }

  @Transactional
  fun deleteAll() {
    AssetsTable.deleteAll()
  }
}
