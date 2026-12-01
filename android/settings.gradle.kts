pluginManagement {
    repositories { mavenCentral(); gradlePluginPortal(); google() }
}
dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories { mavenCentral(); google() }
}
rootProject.name = "agency-android"
include(":client")
// API-only checks do not need the Android SDK or the preview renderer.
if (providers.gradleProperty("compose").orNull == "true") include(":inbox")
