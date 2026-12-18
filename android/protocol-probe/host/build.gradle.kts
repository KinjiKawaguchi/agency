plugins { id("org.jetbrains.kotlin.jvm") }

val probeOutputPath = providers.environmentVariable("PROBE_OUTPUT_DIR").get()
kotlin {
    jvmToolchain(25)
    // The JDK that builds is 25; the classes stay at the level the Android modules read (and PIT's ASM reads).
    compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) }
}
java {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
}
sourceSets.main { kotlin.srcDirs("$probeOutputPath/generated", "../checks") }
dependencies {
    implementation("net.java.dev.jna:jna:5.19.1")
    testImplementation("junit:junit:4.13.2")
}
tasks.test {
    systemProperty("jna.library.path", "$probeOutputPath/host-libs")
    testLogging { events("passed", "failed") }
}
