package lev1.lev2.anki.settings

import lev1.lev2.anki.common.ExposedRepository
import org.jetbrains.exposed.v1.core.eq
import org.jetbrains.exposed.v1.jdbc.*
import org.springframework.transaction.annotation.Transactional

@ExposedRepository
class SettingsRepository {
  fun find(key: String): String? =
    SettingsTable.selectAll().where { SettingsTable.key eq key }.map { it[SettingsTable.value] }.singleOrNull()

  @Transactional
  fun save(key: String, value: String) {
    SettingsTable.upsert {
      it[SettingsTable.key] = key
      it[SettingsTable.value] = value
    }
  }

  @Transactional
  fun deleteAll() {
    SettingsTable.deleteAll()
  }
}
