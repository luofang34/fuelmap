pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "FuelMap"
include(":app")
include(":fuelmap-kit")
include(":maplibre-kit")
project(":maplibre-kit").projectDir = file(
    providers.gradleProperty("maplibreKitDir")
        .orElse("../../maplibre-rs-experimental/android/maplibre-kit")
        .get()
)
