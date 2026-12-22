package lev1.lev2.anki.config

import org.springframework.context.annotation.Configuration
import org.springframework.web.servlet.config.annotation.CorsRegistry
import org.springframework.web.servlet.config.annotation.WebMvcConfigurer

@Configuration
class WebConfig : WebMvcConfigurer {
  override fun addCorsMappings(registry: CorsRegistry) {
    registry.addMapping("/**")
      .allowedOriginPatterns("http://localhost:*", "https://localhost:*")
      .allowedMethods("*")
      .allowedHeaders("*")
      .allowCredentials(true)
  }
}