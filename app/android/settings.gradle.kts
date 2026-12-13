// The Plenty Connect phone app in Rust: no code of its own. Android's NativeActivity starts the Rust library (built by
// `cargo ndk` into ../crates/app/jniLibs); plenty-shell's classes do the rest. Build: android/gradlew -p app/android
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
}
rootProject.name = "plenty-connect-app"
include(":app")
include(":shell")
project(":shell").projectDir = file("../plenty-core/crates/plenty-shell/android")
