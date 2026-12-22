package lev1.lev2.anki.asset

import jakarta.annotation.PostConstruct
import org.springframework.http.HttpStatus
import org.springframework.stereotype.Service
import org.springframework.web.multipart.MultipartFile
import org.springframework.web.server.ResponseStatusException
import software.amazon.awssdk.core.sync.RequestBody
import software.amazon.awssdk.services.s3.S3Client
import software.amazon.awssdk.services.s3.model.NoSuchBucketException
import software.amazon.awssdk.services.s3.presigner.S3Presigner
import software.amazon.awssdk.services.s3.presigner.model.GetObjectPresignRequest
import java.util.*

@Service
class AssetService(
  private val assetRepository: AssetRepository,
  private val s3Client: S3Client,
  private val s3Presigner: S3Presigner,
  private val s3Properties: S3Properties,
) {
  @PostConstruct
  fun ensureBucketExists() {
    try {
      s3Client.headBucket { it.bucket(s3Properties.bucket) }
    } catch (_: NoSuchBucketException) {
      s3Client.createBucket { it.bucket(s3Properties.bucket) }
    } catch (_: Exception) {
      // S3 endpoint unreachable at startup — will fail on first actual operation
    }
  }

  fun getByIds(ids: List<UUID>): List<Asset> = assetRepository.findAllById(ids).toList()

  fun upload(file: MultipartFile, alt: String?, description: String?): Asset {
    val filename = file.originalFilename ?: file.name
    val extension = filename.substringAfterLast('.', "")
    val asset = Asset(s3Key = "", filename = filename, extension = extension, alt = alt, description = description)
    asset.s3Key = "${asset.id}/$filename"
    s3Client.putObject(
      { it.bucket(s3Properties.bucket).key(asset.s3Key).contentType(file.contentType ?: "application/octet-stream") },
      RequestBody.fromBytes(file.bytes),
    )
    return assetRepository.save(asset)
  }

  fun upload(file: java.io.File, alt: String? = null, description: String? = null): Asset {
    val filename = file.name
    val extension = filename.substringAfterLast('.', "")
    val contentType = java.net.URLConnection.guessContentTypeFromName(filename) ?: "application/octet-stream"
    val asset = Asset(s3Key = "", filename = filename, extension = extension, alt = alt, description = description)
    asset.s3Key = "${asset.id}/$filename"
    s3Client.putObject(
      { it.bucket(s3Properties.bucket).key(asset.s3Key).contentType(contentType) },
      RequestBody.fromFile(file),
    )
    return assetRepository.save(asset)
  }

  fun generatePresignedUrl(asset: Asset): String =
    s3Presigner.presignGetObject(
      GetObjectPresignRequest.builder()
        .signatureDuration(s3Properties.presignedUrlExpiry)
        .getObjectRequest { it.bucket(s3Properties.bucket).key(asset.s3Key) }
        .build()
    ).url().toString()

  fun getPresignedUrl(id: UUID): String {
    val asset = assetRepository.findByIdOrNull(id)
      ?: throw ResponseStatusException(HttpStatus.NOT_FOUND, "Asset not found")
    return generatePresignedUrl(asset)
  }
}
