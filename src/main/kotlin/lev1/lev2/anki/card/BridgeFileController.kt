package lev1.lev2.anki.card

import lev1.lev2.anki.settings.SettingsService
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RestController

data class BridgeFileResponse(val path: String, val content: String)

@RestController
@RequestMapping("/api/bridge-file")
class BridgeFileController(private val settingsService: SettingsService) {

  @GetMapping
  fun get(): BridgeFileResponse {
    val file = settingsService.bridgeFile()
    return BridgeFileResponse(path = file.path, content = if (file.isFile) file.readText() else "")
  }
}
