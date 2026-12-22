package lev1.lev2.anki

import org.springframework.boot.context.properties.ConfigurationProperties
import java.io.File

@ConfigurationProperties(prefix = "anki")
data class AnkiProperties(
  val localFilePath: String,
  val bulkResourcesDir: String,
) {
  fun localFile(): File = File(localFilePath)
  fun bulkResourcesDir(): File = File(bulkResourcesDir)
}
