plugins {
    id("com.android.application") version "8.13.2" apply false
    id("org.jetbrains.kotlin.android") version "2.4.21" apply false
    id("org.jetbrains.kotlin.jvm") version "2.3.21" apply false
}

val probeOutputPath = providers.environmentVariable("PROBE_OUTPUT_DIR").get()
allprojects {
    layout.buildDirectory.set(file("$probeOutputPath/gradle/$name"))
}
