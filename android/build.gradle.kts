plugins {
    id("com.android.application") version "8.13.2" apply false
    id("com.android.library") version "8.13.2" apply false
    id("org.jetbrains.kotlin.android") version "2.4.21" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.4.21" apply false
    id("org.jetbrains.kotlin.jvm") version "2.4.21" apply false
    id("org.jetbrains.kotlin.plugin.serialization") version "2.4.21" apply false
}

val output = providers.environmentVariable("ANDROID_OUTPUT_DIR").get()
require(file(output).isAbsolute) { "ANDROID_OUTPUT_DIR must be an absolute disposable directory" }
allprojects { layout.buildDirectory.set(file("$output/gradle/$name")) }
