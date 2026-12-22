package lev1.lev2.anki.asset

import org.springframework.http.HttpStatus
import org.springframework.http.MediaType
import org.springframework.web.bind.annotation.*
import org.springframework.web.multipart.MultipartFile
import java.util.*

@RestController
@RequestMapping("/api/assets")
class AssetController(private val assetService: AssetService) {

  @GetMapping
  fun getByIds(@RequestParam ids: List<UUID>): AssetsResponse =
    AssetsResponse(assetService.getByIds(ids).map { it.toItemData() })

  @PostMapping(consumes = [MediaType.MULTIPART_FORM_DATA_VALUE])
  @ResponseStatus(HttpStatus.CREATED)
  fun upload(
    @RequestPart file: MultipartFile,
    @RequestPart(required = false) alt: String?,
    @RequestPart(required = false) description: String?,
  ): AssetItemData = assetService.upload(file, alt, description).toItemData()

  @GetMapping("/{id}/url")
  fun getPresignedUrl(@PathVariable id: UUID): PresignedUrlResponse =
    PresignedUrlResponse(assetService.getPresignedUrl(id))
}
