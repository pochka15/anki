package lev1.lev2.anki

import org.springframework.boot.autoconfigure.SpringBootApplication
import org.springframework.boot.context.properties.ConfigurationPropertiesScan
import org.springframework.boot.runApplication

@SpringBootApplication
@ConfigurationPropertiesScan
class AnkiApplication

fun main(args: Array<String>) {
  runApplication<AnkiApplication>(*args)
}
