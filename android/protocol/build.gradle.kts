plugins {
    id("com.android.library")
}

val nativeOutput = rootProject.layout.buildDirectory.dir("../protocol-native")
fun Exec.buildsProtocol(part: String) {
    inputs.files(rootProject.file("../Cargo.toml"), rootProject.file("../Cargo.lock"))
    inputs.files(rootProject.fileTree("../crates/agency-client-protocol"), rootProject.fileTree("../crates/agency-proto"))
    inputs.file(rootProject.file("tools/native_protocol.py"))
    commandLine("python3", rootProject.file("tools/native_protocol.py"), nativeOutput.get().asFile, part)
}
// What compiling and the JVM tests need: the Kotlin generated from the library, and the library for this machine that the tests load.
// A build that is told the outputs are there (the workflow restores them from a cache of the same inputs, ORG_GRADLE_PROJECT_protocolNativePrebuilt) does not build them.
val protocolNativePrebuilt = providers.gradleProperty("protocolNativePrebuilt").isPresent
val generateProtocol = tasks.register<Exec>("generateProtocol") {
    buildsProtocol("host")
    onlyIf { !protocolNativePrebuilt }
    outputs.dir(nativeOutput.map { it.dir("generated") })
    outputs.dir(nativeOutput.map { it.dir("host-libs") })
}
// The two Android libraries an APK packs, built with the NDK: a build that only compiles and tests does not wait for them.
val buildProtocolLibraries = tasks.register<Exec>("buildProtocolLibraries") {
    buildsProtocol("android")
    // A build that is told the outputs are there, and has them where the APK takes them from, does not build them.
    onlyIf { !(protocolNativePrebuilt && nativeOutput.get().dir("jniLibs").asFile.isDirectory) }
    outputs.dir(nativeOutput.map { it.dir("jniLibs") })
}

android {
    namespace = "agency.android.protocol"
    compileSdk { version = release(37) { minorApiLevel = 1 } }
    buildToolsVersion = "36.0.0"
    ndkVersion = "28.2.13676358"
    defaultConfig { minSdk = 26; consumerProguardFiles("consumer-rules.pro") }
    sourceSets.getByName("main") {
        // Directories as they are: the Android plugin takes no provider of a task's output here, and the tasks that read them wait for the tasks that write them (below).
        // The generated bindings are Kotlin, which the plugin's built-in Kotlin compiles from the directories of the Kotlin sources.
        kotlin.directories.add(nativeOutput.get().dir("generated").asFile.absolutePath)
        jniLibs.srcDir(nativeOutput.get().dir("jniLibs").asFile)
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}
tasks.named("preBuild") { dependsOn(generateProtocol) }
// The Android plugin does not take the task from a source directory of native libraries: the task that reads them waits for it by name.
tasks.matching { it.name.startsWith("merge") && it.name.endsWith("JniLibFolders") }.configureEach { dependsOn(buildProtocolLibraries) }
kotlin { jvmToolchain(25) }
dependencies { implementation("net.java.dev.jna:jna:5.19.1@aar") }
