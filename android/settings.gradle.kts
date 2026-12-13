// Each group is asked of one repository: the Android groups of Google's, everything else of Central (and the plugin portal for plugins). Central answers a rate limit for a group it does not
// hold, and Gradle then stops using it for the rest of the build, so a build that asked Central for androidx failed on the limit and not on a missing artifact. The pattern is written in each
// block because a block of the settings file does not see what the file declares outside of it.
pluginManagement {
    repositories {
        val googleGroups = "androidx(\\..*)?|com\\.android(\\..*)?|com\\.google\\.android\\..*"
        google { content { includeGroupByRegex(googleGroups) } }
        mavenCentral { content { excludeGroupByRegex(googleGroups) } }
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        val googleGroups = "androidx(\\..*)?|com\\.android(\\..*)?|com\\.google\\.android\\..*"
        google { content { includeGroupByRegex(googleGroups) } }
        mavenCentral { content { excludeGroupByRegex(googleGroups) } }
    }
}
rootProject.name = "agency-android"
include(":client", ":inbox", ":protocol", ":app")
