plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.plugin.compose")
    id("com.android.compose.screenshot") version "0.0.1-alpha16"
}

abstract class EmbedInboxJson : DefaultTask() {
    @get:InputFiles abstract val jsonFiles: ConfigurableFileCollection
    @get:Input abstract val className: Property<String>
    @get:OutputDirectory abstract val outputDirectory: DirectoryProperty

    @TaskAction fun generate() {
        val fields = jsonFiles.files.sortedBy { it.name }.joinToString("\n") { file ->
            val name = file.nameWithoutExtension.replace(Regex("[^A-Za-z0-9_]"), "_")
            "    public static final String $name = ${groovy.json.JsonOutput.toJson(file.readText())};"
        }
        val output = outputDirectory.file("agency/android/inbox/${className.get()}.java").get().asFile
        output.parentFile.mkdirs()
        output.writeText("package agency.android.inbox;\npublic final class ${className.get()} {\n$fields\n}\n")
    }
}

val embeddedWords = tasks.register<EmbedInboxJson>("embedInboxWords") {
    jsonFiles.from(fileTree("src/main/resources/agency/inbox") { include("*.json") })
    className.set("EmbeddedInboxWords")
    outputDirectory.set(layout.buildDirectory.dir("generated/inboxWords"))
}
val embeddedFixtures = tasks.register<EmbedInboxJson>("embedInboxFixtures") {
    jsonFiles.from(listOf("me", "me-root-changes", "team-snapshot-local", "team-snapshot-replica")
        .map { rootProject.file("../testdata/client/$it.json") })
    jsonFiles.from(rootProject.file("../testdata/request-explanation.sample.json"))
    className.set("EmbeddedInboxFixtures")
    outputDirectory.set(layout.buildDirectory.dir("generated/inboxFixtures"))
}
// The attempts a request's page may make are one list for every client (`testdata/page-attempts.json`); the measurement of what a page can reach reads it as an asset of the test APK.
// The relay that draws a request's page is the web's own (`web/public/frame/page.html` and `page.js`): the app serves the same two files, so what is taken out of a page, what its guard does and
// the words the relay says are written in one place. A test compares the copies with the web's bytes.
abstract class CopyAssets : DefaultTask() {
    @get:InputFiles abstract val files: ConfigurableFileCollection
    @get:Input abstract val subdirectory: Property<String>
    @get:OutputDirectory abstract val outputDirectory: DirectoryProperty

    @TaskAction fun copy() {
        val target = outputDirectory.get().asFile.resolve(subdirectory.get())
        outputDirectory.get().asFile.deleteRecursively()
        target.mkdirs()
        files.files.forEach { it.copyTo(target.resolve(it.name)) }
    }
}
val pageRelay = tasks.register<CopyAssets>("copyPageRelay") {
    files.from(rootProject.file("../web/public/frame/page.html"), rootProject.file("../web/public/frame/page.js"))
    subdirectory.set("frame")
    outputDirectory.set(layout.buildDirectory.dir("generated/pageRelay"))
}
val pageAttempts = tasks.register<CopyAssets>("copyPageAttempts") {
    files.from(rootProject.file("../testdata/page-attempts.json"))
    subdirectory.set("")
    outputDirectory.set(layout.buildDirectory.dir("generated/pageAttempts"))
}
tasks.matching { it.name.startsWith("compile") }.configureEach {
    dependsOn(embeddedWords)
    if (name.contains("ScreenshotTest")) dependsOn(embeddedFixtures)
}

val robolectricSdk by configurations.creating { isTransitive = false; isCanBeConsumed = false }

android {
    namespace = "agency.android.inbox"
    compileSdk { version = release(37) { minorApiLevel = 1 } }
    buildToolsVersion = "36.0.0"
    defaultConfig {
        minSdk = 26
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }
    buildFeatures { compose = true }
    experimentalProperties["android.experimental.enableScreenshotTest"] = true
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    // The screenshot tests' fixtures are a directory the source set takes as it is; the compile tasks that read it depend on the task that writes it (above).
    val fixturesDirectory = layout.buildDirectory.dir("generated/inboxFixtures").get().asFile
    sourceSets.configureEach {
        if (name.contains("screenshot", ignoreCase = true)) java.srcDir(fixturesDirectory)
    }
    // A library has no target of its own; this is the one its test APK is built for.
    testOptions.targetSdk = 36
    testOptions.unitTests.isIncludeAndroidResources = true
    testOptions.unitTests.all {
        it.systemProperty("agency.captures", layout.buildDirectory.dir("captures").get().asFile.absolutePath)
        it.systemProperty("agency.fixtures", rootProject.file("../testdata").absolutePath)
        // The pinned runtime comes from -ProbolectricSdkDir (CI keeps it in a cache keyed by its version, so a run makes no request to Maven Central
        // for it), or is resolved through Gradle when the property is not given.
        val test = it
        test.systemProperty("robolectric.offline", "true")
        val sdkDirectory = providers.gradleProperty("robolectricSdkDir")
        if (sdkDirectory.isPresent) {
            test.systemProperty("robolectric.dependency.dir", sdkDirectory.get())
        } else {
            test.inputs.files(robolectricSdk)
            test.doFirst { test.systemProperty("robolectric.dependency.dir", robolectricSdk.singleFile.parent) }
        }
        it.testLogging { events("passed", "failed") }
    }
}
kotlin { jvmToolchain(25) }
// The generated words and the relay's two files are a source directory of every variant, through the variant API (the source set API takes no provider of a task's output).
androidComponents {
    onVariants { variant ->
        variant.sources.java?.addGeneratedSourceDirectory(embeddedWords, EmbedInboxJson::outputDirectory)
        variant.sources.assets?.addGeneratedSourceDirectory(pageRelay, CopyAssets::outputDirectory)
        variant.androidTest?.sources?.assets?.addGeneratedSourceDirectory(pageAttempts, CopyAssets::outputDirectory)
    }
}
dependencies {
    api(project(":client"))
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.13.0")
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.11.1")
    implementation("androidx.activity:activity-compose:1.13.0")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("org.jsoup:jsoup:1.24.1")
    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
    androidTestImplementation("androidx.activity:activity-compose:1.13.0")
    // The page host: the asset loader, the document-start script, the web message listener and the proxy override.
    implementation("androidx.webkit:webkit:1.14.0")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.robolectric:robolectric:4.18.1")
    // Robolectric 4.16's Android 35 runtime; keep in step with the interaction test's @Config.
    robolectricSdk("org.robolectric:android-all-instrumented:15-robolectric-14663667-2-i7")
    testImplementation("androidx.compose.ui:ui-test-junit4")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
    screenshotTestImplementation("com.android.tools.screenshot:screenshot-validation-api:0.0.1-alpha17")
    screenshotTestImplementation("androidx.compose.ui:ui-tooling")
}
