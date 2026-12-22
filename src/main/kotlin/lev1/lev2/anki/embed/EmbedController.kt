package lev1.lev2.anki.embed

import org.springframework.http.HttpStatus
import org.springframework.web.bind.annotation.*
import java.util.*

data class UpdateCodeRequest(val code: String)

@RestController
@RequestMapping("/api/embeds")
class EmbedController(private val embedService: EmbedService) {

  @GetMapping
  fun getByIds(@RequestParam ids: List<UUID>): EmbedsResponse =
    EmbedsResponse(embedService.getByIds(ids).map { it.toData() })

  @PostMapping
  @ResponseStatus(HttpStatus.CREATED)
  fun create(@RequestBody req: CreateEmbedRequest): EmbedItemData =
    embedService.create(req).toData()

  @PatchMapping("/{id}/code")
  fun updateCode(@PathVariable id: UUID, @RequestBody req: UpdateCodeRequest): EmbedItemData =
    embedService.updateCode(id, req.code).toData()
}

