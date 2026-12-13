plugins {
    id("com.android.application")
}

val probeOutputPath = providers.environmentVariable("PROBE_OUTPUT_DIR").get()
android {
    namespace = "org.example.protocolprobe"
    compileSdk { version = release(37) { minorApiLevel = 1 } }
    buildToolsVersion = "36.0.0"
    ndkVersion = "28.2.13676358"

    defaultConfig {
        applicationId = "org.example.protocolprobe"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "0.1"
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
    }
    flavorDimensions += "protocol"
    productFlavors {
        create("baseline") {
            dimension = "protocol"
            applicationIdSuffix = ".baseline"
        }
        create("ffi") {
            dimension = "protocol"
            applicationIdSuffix = ".ffi"
        }
    }
    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            signingConfig = signingConfigs.getByName("debug")
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), rootProject.file("../protocol/consumer-rules.pro"))
        }
    }
    splits {
        abi {
            isEnable = true
            reset()
            include("arm64-v8a", "x86_64")
            isUniversalApk = true
        }
    }
    sourceSets.getByName("ffi") {
        // The generated bindings and the checks are Kotlin: the plugin has Kotlin built in, which compiles the directories of the Kotlin sources.
        kotlin.directories.addAll(listOf("$probeOutputPath/generated", "../checks"))
        jniLibs.srcDir("$probeOutputPath/jniLibs")
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    packaging { jniLibs.useLegacyPackaging = false }
}
kotlin { jvmToolchain(25) }
dependencies { "ffiImplementation"("net.java.dev.jna:jna:5.19.1@aar") }
