package lev1.lev2.anki.common

import org.springframework.stereotype.Repository
import org.springframework.transaction.annotation.Transactional

@Target(AnnotationTarget.CLASS)
@Retention(AnnotationRetention.RUNTIME)
@Repository
@Transactional(readOnly = true)
annotation class ExposedRepository
