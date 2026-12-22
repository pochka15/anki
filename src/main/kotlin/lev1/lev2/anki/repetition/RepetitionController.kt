package lev1.lev2.anki.repetition

import org.springframework.http.HttpStatus
import org.springframework.web.bind.annotation.*
import java.util.*

@RestController
@RequestMapping("/api")
class RepetitionController(private val repetitionService: RepetitionService) {

  @GetMapping("/repetitions")
  fun getAll(): RepetitionsResponse = RepetitionsResponse(repetitionService.getAll())

  @PostMapping("/collections/{id}/repetition")
  fun plan(@PathVariable id: UUID, @RequestBody req: PlanRepetitionRequest): RepetitionItemData =
    repetitionService.plan(id, req)

  @PatchMapping("/collections/{id}/repetition")
  fun update(@PathVariable id: UUID, @RequestBody req: UpdateRepetitionRequest): RepetitionItemData =
    repetitionService.update(id, req)

  @DeleteMapping("/collections/{id}/repetition")
  @ResponseStatus(HttpStatus.NO_CONTENT)
  fun delete(@PathVariable id: UUID): Unit = repetitionService.delete(id)
}
