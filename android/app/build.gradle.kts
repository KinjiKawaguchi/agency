import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.kotlin.plugin.serialization")
}

val releaseVersion = rootProject.file("version.txt").readText().trim()
require(releaseVersion.matches(Regex("(0|[1-9][0-9]*)\\.(0|[1-9][0-9]*)\\.(0|[1-9][0-9]*)"))) {
    "android/version.txt must contain major.minor.patch"
}
val versionParts = releaseVersion.split('.').map { it.toLong() }
require(versionParts[0] <= 2100 && versionParts[1] < 1000 && versionParts[2] < 1000)
val releaseCode = versionParts[0] * 1_000_000 + versionParts[1] * 1_000 + versionParts[2]
require(releaseCode in 1..2_100_000_000) { "Android versionCode must be positive and fit the upload limit" }

val localSettings = Properties().apply {
    val source = rootProject.file("local.properties")
    if (source.isFile) source.inputStream().use { load(it) }
}
val appLinkHost = providers.environmentVariable("AGENCY_ANDROID_APP_LINK_HOST")
    .orElse(localSettings.getProperty("AGENCY_ANDROID_APP_LINK_HOST", "")).get()
val hostLabel = Regex("[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?")
require(appLinkHost.isEmpty() || (appLinkHost.length <= 253 &&
    appLinkHost.split('.').size >= 2 && appLinkHost.split('.').all { it.matches(hostLabel) } &&
    appLinkHost.any { it in 'a'..'z' })) {
    "AGENCY_ANDROID_APP_LINK_HOST must be an exact lowercase DNS host without scheme, port, path or wildcard"
}

val robolectricSdk by configurations.creating { isTransitive = false; isCanBeConsumed = false }
android {
    namespace = "agency.android.app"
    compileSdk { version = release(37) { minorApiLevel = 1 } }
    buildToolsVersion = "36.0.0"
    ndkVersion = "28.2.13676358"
    defaultConfig {
        applicationId = "io.github.kinjikawaguchi.agency"
        buildConfigField("String", "APP_LINK_HOST", "\"$appLinkHost\"")
        manifestPlaceholders["appLinkHost"] = appLinkHost.ifEmpty { "example.invalid" }
        manifestPlaceholders["appLinkEnabled"] = appLinkHost.isNotEmpty().toString()
        minSdk = 31
        targetSdk = 36
        versionName = releaseVersion
        versionCode = releaseCode.toInt()
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
    }
    buildFeatures { compose = true; buildConfig = true }
    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            signingConfig = signingConfigs.getByName("debug")
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    packaging { jniLibs.useLegacyPackaging = false }
    sourceSets {
        // The reading of the written patterns is shared by the unit tests and the test on a device, whose APK carries the main sources it reads.
        named("test") { kotlin.directories.add("src/sharedTest/kotlin") }
        named("androidTest") {
            kotlin.directories.add("src/sharedTest/kotlin")
            assets.directories.addAll(listOf("src/main/kotlin", "../inbox/src/main/kotlin", "../client/src/main/kotlin"))
        }
    }
    testOptions.unitTests.isIncludeAndroidResources = true
    testOptions.unitTests.all { test ->
        test.systemProperty("agency.fixtures", rootProject.file("../testdata").absolutePath)
        test.systemProperty("agency.captures", layout.buildDirectory.dir("captures").get().asFile.absolutePath)
        test.systemProperty("jna.library.path", rootProject.layout.buildDirectory.dir("../protocol-native/host-libs").get().asFile.absolutePath)
        // The pinned runtime comes from -ProbolectricSdkDir (CI keeps it in a cache keyed by its version, so a run makes no request to Maven Central
        // for it), or is resolved through Gradle when the property is not given.
        test.systemProperty("robolectric.offline", "true")
        val sdkDirectory = providers.gradleProperty("robolectricSdkDir")
        if (sdkDirectory.isPresent) {
            test.systemProperty("robolectric.dependency.dir", sdkDirectory.get())
        } else {
            test.inputs.files(robolectricSdk)
            test.doFirst { test.systemProperty("robolectric.dependency.dir", robolectricSdk.singleFile.parent) }
        }
        test.testLogging { events("passed", "failed") }
        // Gradle gives a class to one JVM, so two forks only help while no class holds most of the time: the screens' Robolectric classes are split for that (each about ten tests).
        test.maxParallelForks = 2
        // A job of CI that runs a part of the tests names what it leaves out: -PappTestExclude=<ant pattern>,<ant pattern> (class files, e.g. agency/android/app/talk/host/**).
        providers.gradleProperty("appTestExclude").orNull?.split(",")?.filter { it.isNotBlank() }?.let { test.exclude(it) }
    }
}
kotlin { jvmToolchain(25) }
// The plugin builds the unit tests of the tested build type only; the release build's own (what a release build admits) run too.
androidComponents {
    beforeVariants(selector().withBuildType("release")) { builder ->
        (builder as com.android.build.api.variant.HasHostTestsBuilder).hostTests[com.android.build.api.variant.HostTestBuilder.UNIT_TEST_TYPE]?.enable = true
    }
}
dependencies {
    implementation(project(":inbox"))
    implementation(project(":protocol"))
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.activity:activity-compose:1.13.0")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.11.1")
    implementation("androidx.work:work-runtime:2.11.2")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.13.0")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.robolectric:robolectric:4.18.1")
    testImplementation("androidx.compose.ui:ui-test-junit4")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.11.0")
    // The Android AAR contains only Android dispatch libraries; JVM tests need the host JNA runtime.
    testRuntimeOnly("net.java.dev.jna:jna:5.19.1@jar")
    robolectricSdk("org.robolectric:android-all-instrumented:15-robolectric-14663667-2-i7")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
}
