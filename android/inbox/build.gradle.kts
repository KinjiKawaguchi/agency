plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
    id("com.android.compose.screenshot") version "0.0.1-alpha16"
}

val robolectricSdk by configurations.creating { isTransitive = false; isCanBeConsumed = false }

android {
    namespace = "agency.android.inbox"
    compileSdk = 36
    buildToolsVersion = "36.0.0"
    defaultConfig { minSdk = 26 }
    buildFeatures { compose = true }
    experimentalProperties["android.experimental.enableScreenshotTest"] = true
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    sourceSets.configureEach {
        if (name.contains("screenshot", ignoreCase = true)) resources.srcDir(rootProject.file("../testdata/client"))
    }
    testOptions.unitTests.isIncludeAndroidResources = true
    testOptions.unitTests.all {
        it.systemProperty("agency.fixtures", rootProject.file("../testdata").absolutePath)
        // Resolve the pinned runtime through Gradle so CI caches it with the other dependencies.
        val test = it
        test.inputs.files(robolectricSdk)
        test.systemProperty("robolectric.offline", "true")
        test.doFirst { test.systemProperty("robolectric.dependency.dir", robolectricSdk.singleFile.parent) }
        it.testLogging { events("passed", "failed") }
    }
}
kotlin { jvmToolchain(17) }
dependencies {
    api(project(":client"))
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.9.0")
    implementation(platform("androidx.compose:compose-bom:2026.03.00"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.ui:ui-tooling-preview")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.robolectric:robolectric:4.16")
    // Robolectric 4.16's Android 35 runtime; keep in step with the interaction test's @Config.
    robolectricSdk("org.robolectric:android-all-instrumented:15-robolectric-13954326-i7")
    testImplementation("androidx.compose.ui:ui-test-junit4")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
    screenshotTestImplementation("com.android.tools.screenshot:screenshot-validation-api:0.0.1-alpha16")
    screenshotTestImplementation("androidx.compose.ui:ui-tooling")
}
