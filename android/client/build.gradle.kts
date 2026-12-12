plugins {
    id("org.jetbrains.kotlin.jvm")
    id("org.jetbrains.kotlin.plugin.serialization")
    // The mutants of a pull request's changed Kotlin lines (.github/workflows/mutation-kotlin.yml, agency#3673).
    id("info.solidsoft.pitest") version "1.19.0"
}
kotlin {
    jvmToolchain(25)
    // The JDK that builds is 25; the classes stay at the level the Android modules read (and PIT's ASM reads).
    compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) }
}
java {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
}
dependencies {
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.13.0")
    testImplementation("junit:junit:4.13.2")
}
tasks.test {
    systemProperty("agency.fixtures", rootProject.file("../testdata/client").absolutePath)
    systemProperty("agency.releases", rootProject.file("../testdata/releases").absolutePath)
    testLogging { events("passed", "failed") }
}

// PIT puts each line of the classes it is given wrong, one at a time, and the tests of this module must fail. The workflow gives the classes of the
// changed files (-PpitestClasses, comma-separated); scripts/ci/mutants_kotlin.py keeps the mutants of the changed lines from the report.
pitest {
    pitestVersion.set("1.17.4")
    targetClasses.set(providers.gradleProperty("pitestClasses").map { it.split(',') }.orElse(listOf("agency.android.client.*")))
    targetTests.set(listOf("agency.android.client.*"))
    // The null checks the Kotlin compiler writes (kotlin.jvm.internal.Intrinsics) are no line of the source: no mutant takes them out.
    avoidCallsTo.set(setOf("kotlin.jvm.internal"))
    threads.set(4)
    // A changed file can hold nothing PIT mutates (an interface, constants): that is no failure of the run.
    failWhenNoMutations.set(false)
    outputFormats.set(listOf("XML"))
    timestampedReports.set(false)
    jvmArgs.set(listOf(
        "-Dagency.fixtures=" + rootProject.file("../testdata/client").absolutePath,
        "-Dagency.releases=" + rootProject.file("../testdata/releases").absolutePath,
    ))
}
