import org.gradle.api.GradleException

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

fun semverToVersionCode(version: String): Int {
    val core = version.trim().removePrefix("v").substringBefore('-').substringBefore('+')
    val parts = core.split('.')
    require(parts.size == 3) { "Expected semver major.minor.patch for versionCode, got '$version'" }
    val major = parts[0].toInt()
    val minor = parts[1].toInt()
    val patch = parts[2].toInt()
    require(major >= 0 && minor in 0..999 && patch in 0..999) {
        "Semver components out of range for deterministic versionCode: '$version'"
    }
    return major * 1_000_000 + minor * 1_000 + patch
}

android {
    namespace = "app.folio.notes"
    compileSdk = 36

    defaultConfig {
        applicationId = "app.folio.notes"
        minSdk = 26
        targetSdk = 35
        val cargoVersion = file("../../Cargo.toml")
            .takeIf { it.isFile }
            ?.readText()
            ?.let { Regex("""\[package\][\s\S]*?\nversion\s*=\s*"([^"]+)"""").find(it)?.groupValues?.get(1) }
        val resolvedVersionName = project.findProperty("folioVersionName")
            ?.toString()
            ?.takeIf { it.isNotBlank() }
            ?: cargoVersion
            ?: "2.0.0"
        versionCode = project.findProperty("folioVersionCode")?.toString()?.toIntOrNull()
            ?: semverToVersionCode(resolvedVersionName)
        versionName = resolvedVersionName

        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        vectorDrawables.useSupportLibrary = true
    }

    val keystorePath = System.getenv("ANDROID_KEYSTORE_PATH")
    val keystorePassword = System.getenv("ANDROID_KEYSTORE_PASSWORD")
    val keyAliasEnv = System.getenv("ANDROID_KEY_ALIAS")
    val keyPasswordEnv = System.getenv("ANDROID_KEY_PASSWORD")
    val hasReleaseSigning = !keystorePath.isNullOrBlank()
        && file(keystorePath).isFile
        && !keystorePassword.isNullOrBlank()
        && !keyAliasEnv.isNullOrBlank()
        && !keyPasswordEnv.isNullOrBlank()

    signingConfigs {
        if (hasReleaseSigning) {
            create("release") {
                storeFile = file(keystorePath!!)
                storePassword = keystorePassword
                keyAlias = keyAliasEnv
                keyPassword = keyPasswordEnv
            }
        }
    }

    buildTypes {
        debug {
            applicationIdSuffix = ".debug"
            versionNameSuffix = "-debug"
        }
        release {
            isMinifyEnabled = false
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
            signingConfig = signingConfigs.findByName("release")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    packaging {
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
    }
}

gradle.taskGraph.whenReady {
    val needsReleaseSigning = allTasks.any { task ->
        task.project == project && (
            task.name == "assembleRelease" ||
                task.name == "bundleRelease" ||
                task.name == "packageRelease" ||
                task.name == "packageReleaseUniversalApk"
            )
    }
    if (needsReleaseSigning && android.signingConfigs.findByName("release") == null) {
        throw GradleException(
            "Android release signing is not configured. Set ANDROID_KEYSTORE_PATH, " +
                "ANDROID_KEYSTORE_PASSWORD, ANDROID_KEY_ALIAS, and ANDROID_KEY_PASSWORD."
        )
    }
}

dependencies {
    val composeBom = platform("androidx.compose:compose-bom:2024.12.01")
    implementation(composeBom)
    androidTestImplementation(composeBom)

    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.8.7")
    implementation("androidx.lifecycle:lifecycle-process:2.8.7")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.8.7")

    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-graphics")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")

    implementation("androidx.security:security-crypto:1.1.0-alpha06")
    implementation("androidx.work:work-runtime-ktx:2.10.0")
    implementation("net.java.dev.jna:jna:5.15.0@aar")

    testImplementation("junit:junit:4.13.2")
}
