package lev1.lev2.anki.asset

import org.springframework.boot.context.properties.ConfigurationProperties
import java.time.Duration

@ConfigurationProperties(prefix = "s3")
data class S3Properties(
  val endpoint: String,
  val accessKey: String,
  val secretKey: String,
  val bucket: String,
  val region: String = "us-east-1",
  val presignedUrlExpiry: Duration = Duration.ofHours(1),
)
