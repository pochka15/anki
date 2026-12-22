package lev1.lev2.anki.collection

import org.springframework.http.HttpStatus
import org.springframework.web.bind.annotation.*
import java.util.*

@RestController
@RequestMapping("/api/collections")
class CollectionController(private val collectionService: CollectionService) {

  @GetMapping
  fun getAll(): CollectionsResponse =
    CollectionsResponse(collectionService.getAll().map { it.toResponse() })

  @GetMapping("/tree")
  fun getTree(): CollectionTreeResponse =
    CollectionTreeResponse(collectionService.getTree().map { it.toResponse() })

  @GetMapping("/roots")
  fun getRoots(): CollectionsResponse =
    CollectionsResponse(collectionService.getChildren(null).map { it.toResponse() })

  @GetMapping("/{id}")
  fun get(@PathVariable id: UUID): CollectionResponse =
    collectionService.get(id).toResponse()

  @GetMapping("/{id}/children")
  fun getChildren(@PathVariable id: UUID): CollectionsResponse =
    CollectionsResponse(collectionService.getChildren(id).map { it.toResponse() })

  @PostMapping
  @ResponseStatus(HttpStatus.CREATED)
  fun create(@RequestBody req: CreateCollectionRequest): CollectionResponse =
    collectionService.create(req).toResponse()

  @PatchMapping("/{id}")
  fun update(@PathVariable id: UUID, @RequestBody req: UpdateCollectionRequest): CollectionResponse =
    collectionService.update(id, req).toResponse()

  @DeleteMapping("/{id}")
  @ResponseStatus(HttpStatus.NO_CONTENT)
  fun delete(@PathVariable id: UUID): Unit = collectionService.delete(id)
}
