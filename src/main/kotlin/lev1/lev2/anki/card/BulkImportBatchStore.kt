package lev1.lev2.anki.card

import org.springframework.stereotype.Component
import java.time.Instant

data class BulkImportBatch(val timestamp: Instant, val dir: String)

@Component
class BulkImportBatchStore {
  @Volatile private var current: BulkImportBatch? = null

  fun set(batch: BulkImportBatch) {
    current = batch
  }

  fun get(): BulkImportBatch? = current

  fun clear() {
    current = null
  }
}
