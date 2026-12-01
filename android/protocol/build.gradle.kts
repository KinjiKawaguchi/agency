plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
}

val nativeOutput = rootProject.layout.buildDirectory.dir("../protocol-native")
val buildProtocol = tasks.register<Exec>("buildProtocol") {
    inputs.files(rootProject.file("../Cargo.toml"), rootProject.file("../Cargo.lock"))
    inputs.files(rootProject.fileTree("../crates/agency-client-protocol"), rootProject.fileTree("../crates/agency-proto"))
    inputs.file(rootProject.file("tools/native_protocol.py"))
    outputs.dir(nativeOutput)
    commandLine("python3", rootProject.file("tools/native_protocol.py"), nativeOutput.get().asFile)
}

android {
    namespace = "agency.android.protocol"
    compileSdk = 36
    buildToolsVersion = "36.0.0"
    ndkVersion = "28.2.13676358"
    defaultConfig { minSdk = 26; consumerProguardFiles("consumer-rules.pro") }
    sourceSets.getByName("main") {
        java.srcDir(nativeOutput.map { it.dir("generated") })
        jniLibs.srcDir(nativeOutput.map { it.dir("jniLibs") })
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}
tasks.named("preBuild") { dependsOn(buildProtocol) }
kotlin { jvmToolchain(17) }
dependencies { implementation("net.java.dev.jna:jna:5.19.1@aar") }
