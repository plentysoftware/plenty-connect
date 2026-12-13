import java.util.Properties

plugins { id("com.android.application") }

// the version: the same file as the Kotlin app (raised together with the server, the working notes)
val props = Properties().apply { file("../../../android/gradle.properties").inputStream().use { load(it) } }

android {
    namespace = "org.plentysoftware.connect.app"
    compileSdk = 36
    defaultConfig {
        // the same app ID as 0.22.0, so the update keeps everything and stays joined (Plenty Core guide §17)
        applicationId = "org.plentysoftware.connect"
        minSdk = 26
        targetSdk = 36
        versionCode = props.getProperty("VERSION_CODE").toInt()
        versionName = props.getProperty("VERSION_NAME")
    }
    sourceSets["main"].jniLibs.directories.add("../../crates/app/jniLibs")
    // releases are signed with the Plenty Apps key, in GitHub Actions only (its secrets)
    signingConfigs {
        create("release") {
            System.getenv("SIGNING_STORE_FILE")?.let { storeFile = file(it) }
            storePassword = System.getenv("SIGNING_STORE_PASSWORD")
            keyAlias = System.getenv("SIGNING_KEY_ALIAS")
            keyPassword = System.getenv("SIGNING_KEY_PASSWORD")
        }
    }
    packaging { jniLibs { useLegacyPackaging = false } }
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
        // built here to check on the phone: its own ID beside the real app, signed with this computer's key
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
