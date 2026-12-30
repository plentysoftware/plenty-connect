import java.util.Properties

plugins { id("com.android.application") }

// the version name is the app's Cargo version (app/crates/app/Cargo.toml), which is the server's (one version for both,
// raised in server/Cargo.toml and held to it by tools/version-check.sh --app); the version code is a counter in
// app/android/gradle.properties (38 for 0.35.0), raised with each release
val props = Properties().apply { file("../gradle.properties").inputStream().use { load(it) } }
val cargoVersion: String = file("../../crates/app/Cargo.toml").readLines()
    .first { it.startsWith("version = ") }
    .substringAfter('"').substringBefore('"')

android {
    namespace = "org.plentysoftware.connect.app"
    compileSdk = 36
    defaultConfig {
        // the same app ID as 0.22.0, so the update keeps everything and stays joined (Plenty Core guide §17)
        applicationId = "org.plentysoftware.connect"
        minSdk = 26
        targetSdk = 36
        versionCode = props.getProperty("VERSION_CODE").toInt()
        versionName = cargoVersion
    }
    sourceSets["main"].jniLibs.directories.add("../../crates/app/jniLibs")
    signingConfigs {
        // debug builds (GitHub's and any computer's) signed with the family's one debug key kept here (the same file
        // as every family app's), so a debug Connect and debug family apps trust each other's door, and each new
        // debug build installs over the last. A debug key is no secret: it signs only the .debug apps, never a release
        getByName("debug") {
            storeFile = file("debug.keystore")
            storePassword = "android"
            keyAlias = "androiddebugkey"
            keyPassword = "android"
        }
        // releases are signed with the Plenty Apps key in android-release.yml's sign job only (apksigner); this stays
        // for a build signed by hand
        create("release") {
            System.getenv("SIGNING_STORE_FILE")?.let { storeFile = file(it) }
            storePassword = System.getenv("SIGNING_STORE_PASSWORD")
            keyAlias = System.getenv("SIGNING_KEY_ALIAS")
            keyPassword = System.getenv("SIGNING_KEY_PASSWORD")
        }
    }
    packaging { jniLibs { useLegacyPackaging = false } }
    // Android Lint as a failing check (Plenty Core 0.35.2, outside review ENG-04, as Core's Check runs it on the
    // shell's libraries): App's apk job runs lintRelease, and any error or warning fails it. Off only: the checks that
    // ask what's newest upstream (Maven, Google, and the newest Android for the target), which change by themselves
    // and not with this code; the family raises its target together.
    lint {
        abortOnError = true
        warningsAsErrors = true
        checkReleaseBuilds = true
        textReport = true
        textOutput = file("stdout")
        disable += setOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion", "OldTargetApi")
    }
    // one APK per phone processor (Declan, 14 December 2026): about a third the size of one APK carrying all three
    splits {
        abi {
            isEnable = true
            reset()
            include("armeabi-v7a", "x86_64", "arm64-v8a")
            isUniversalApk = false
        }
    }
    buildTypes {
        // built to check on a phone: its own ID beside the real app, signed with the family's debug key
        debug {
            applicationIdSuffix = ".debug"
        }
        // releases are built and signed with the Plenty Apps key in GitHub Actions only
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            if (System.getenv("SIGNING_STORE_FILE") != null) signingConfig = signingConfigs.getByName("release")
        }
    }
}

dependencies { implementation(project(":shell")) }

// Each processor's APK gets its own version code: VERSION_CODE × 10, plus 1 (armeabi-v7a, old 32-bit phones),
// 2 (x86_64, emulators and a few tablets) or 3 (arm64-v8a, nearly every phone). arm64 is highest, so F-Droid gives an
// arm64 phone the arm64 APK; every code is above 0.22.0's 30, so phones that have it update.
val abiCodes = mapOf("armeabi-v7a" to 1, "x86_64" to 2, "arm64-v8a" to 3)
androidComponents {
    onVariants { variant ->
        variant.outputs.forEach { output ->
            val abi = output.filters
                .find { it.filterType == com.android.build.api.variant.FilterConfiguration.FilterType.ABI }
                ?.identifier
            val extra = abiCodes[abi] ?: return@forEach
            output.versionCode.set(props.getProperty("VERSION_CODE").toInt() * 10 + extra)
        }
    }
}
