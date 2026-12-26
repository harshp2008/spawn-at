// Plugin versions. Material 3 Expressive is stable in material3 1.5.0 (Compose BOM 2026.12.00),
// which needs compileSdk 37 and AGP 9.1 or newer; AGP 9 has Kotlin built in. The Compose compiler
// plugin must have the same version as Kotlin.
buildscript {
    dependencies { classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.2.21") }
}
plugins {
    id("com.android.application") version "9.3.3" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.2.21" apply false
}
