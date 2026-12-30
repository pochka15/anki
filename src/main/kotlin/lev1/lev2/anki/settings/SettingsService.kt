package lev1.lev2.anki.settings

import lev1.lev2.anki.AnkiProperties
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.transaction.annotation.Transactional
import java.io.File

data class SettingsData(val bridgeFilePath: String, val bulkResourcesDir: String)

/** A null field is left as it is. */
data class UpdateSettingsRequest(val bridgeFilePath: String? = null, val bulkResourcesDir: String? = null)

class SettingsException(val status: HttpStatus, message: String) : RuntimeException(message)

/** Paths saved in the settings page, or the defaults from [AnkiProperties] until then. */
@Service
class SettingsService(
  private val settingsRepository: SettingsRepository,
  private val ankiProperties: AnkiProperties,
) {
  private companion object {
    const val BRIDGE_FILE_PATH = "bridge_file_path"
    const val BULK_RESOURCES_DIR = "bulk_resources_dir"
  }

  /** Shared with the user's editor and agents: holds the card being edited, or cards JSON waiting to be imported. */
  fun bridgeFile(): File = File(settingsRepository.find(BRIDGE_FILE_PATH) ?: ankiProperties.defaultBridgeFilePath)

  fun bulkResourcesDir(): File =
    File(settingsRepository.find(BULK_RESOURCES_DIR) ?: ankiProperties.defaultBulkResourcesDir)

  fun get() = SettingsData(bridgeFile().path, bulkResourcesDir().path)

  @Transactional
  fun update(req: UpdateSettingsRequest): SettingsData {
    val bridgeFile = req.bridgeFilePath?.let(::absolute)
    val bulkResourcesDir = req.bulkResourcesDir?.let(::absolute)
    if (bridgeFile != null) {
      if (bridgeFile.isDirectory) reject("$bridgeFile is a folder, not a file")
      if (bridgeFile.parentFile?.isDirectory != true) reject("Folder ${bridgeFile.parent} does not exist")
    }
    if (bulkResourcesDir != null && !bulkResourcesDir.isDirectory) reject("Folder $bulkResourcesDir does not exist")

    if (bridgeFile != null) settingsRepository.save(BRIDGE_FILE_PATH, bridgeFile.path)
    if (bulkResourcesDir != null) settingsRepository.save(BULK_RESOURCES_DIR, bulkResourcesDir.path)
    return get()
  }

  private fun absolute(path: String): File {
    val trimmed = path.trim()
    val home = System.getProperty("user.home")
    val file = File(if (trimmed == "~" || trimmed.startsWith("~/")) home + trimmed.drop(1) else trimmed)
    if (!file.isAbsolute) reject("Use an absolute path, or one that starts with ~/")
    return file.normalize()
  }

  private fun reject(message: String): Nothing = throw SettingsException(HttpStatus.BAD_REQUEST, message)
}
