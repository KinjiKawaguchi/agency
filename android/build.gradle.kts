plugins {
    id("org.jetbrains.kotlin.jvm") version "2.3.21" apply false
    id("org.jetbrains.kotlin.plugin.serialization") version "2.3.21" apply false
}

val output = providers.environmentVariable("ANDROID_OUTPUT_DIR").get()
require(file(output).isAbsolute) { "ANDROID_OUTPUT_DIR must be an absolute disposable directory" }
allprojects { layout.buildDirectory.set(file("$output/gradle/$name")) }
