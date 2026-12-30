package lev1.lev2.anki

import org.springframework.boot.context.properties.ConfigurationProperties

@ConfigurationProperties(prefix = "anki")
data class AnkiProperties(
  val defaultBridgeFilePath: String,
  val defaultBulkResourcesDir: String,
)
