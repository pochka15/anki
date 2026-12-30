package lev1.lev2.anki.settings

import lev1.lev2.anki.card.CardEditService
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.*

@RestController
@RequestMapping("/api/settings")
class SettingsController(
  private val settingsService: SettingsService,
  private val cardEditService: CardEditService,
) {
  @GetMapping
  fun get(): SettingsData = settingsService.get()

  @PatchMapping
  fun update(@RequestBody req: UpdateSettingsRequest): SettingsData =
    if (req.bridgeFilePath == null) settingsService.update(req)
    else cardEditService.moveBridgeFile { settingsService.update(req) }

  @ExceptionHandler(SettingsException::class)
  fun onRejected(e: SettingsException): ResponseEntity<Map<String, String?>> =
    ResponseEntity.status(e.status).body(mapOf("message" to e.message))
}
