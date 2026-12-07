plugins {
    id("org.jetbrains.kotlin.jvm")
    id("org.jetbrains.kotlin.plugin.serialization")
}
kotlin { jvmToolchain(17) }
dependencies {
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.13.0")
    testImplementation("junit:junit:4.13.2")
}
tasks.test {
    systemProperty("agency.fixtures", rootProject.file("../testdata/client").absolutePath)
    systemProperty("agency.releases", rootProject.file("../testdata/releases").absolutePath)
    testLogging { events("passed", "failed") }
}
