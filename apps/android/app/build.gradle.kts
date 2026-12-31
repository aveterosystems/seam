// SPDX-License-Identifier: AGPL-3.0-only
plugins {
    alias(libs.plugins.seam.android.application)
    alias(libs.plugins.seam.android.compose)
}

android {
    namespace = "com.avetero.seam"
    defaultConfig {
        applicationId = "com.avetero.seam"
        versionCode = 524991
        versionName = "0.7.0"
        // The updater installs only APKs signed by this certificate (release/android-certificate.sha256)
        val pin = rootProject.file("../../release/android-certificate.sha256").readText().trim()
        require(Regex("[0-9a-f]{64}").matches(pin)) { "release/android-certificate.sha256 must be one SHA-256" }
        buildConfigField("String", "RELEASE_CERT_SHA256", "\"$pin\"")
    }
    buildFeatures { buildConfig = true }
    // The screen renders (ScreensTest) need the app's resources on the JVM
    testOptions.unitTests.isIncludeAndroidResources = true
}

// Unit tests call the Rust core (the shared looks), built for this machine by core:crypto
val coreDir = rootDir.resolve("../../core")
tasks.withType<Test>().configureEach {
    dependsOn(":core:crypto:cargoHost")
    systemProperty("jna.library.path", coreDir.resolve("target/debug").path)
    // The core is loaded once per JVM and keeps one set of Kotlin callbacks (TimeWords): a Robolectric
    // class loads its own copy of the bindings, so each test class gets its own JVM or they swap callbacks
    forkEvery = 1
    // ScreensTest renders every screen state to app/build/screens/ for comparing with the approved
    // prototype; only with -Pscreens, so ordinary test runs stay quick
    if (project.hasProperty("screens")) {
        systemProperty("seam.screens", rootDir.resolve("app/build/screens").path)
        systemProperty("roborazzi.test.record", "true")
        outputs.upToDateWhen { false }
    }
}

dependencies {
    implementation(project(":core:session"))
    implementation(project(":feature:pairing"))
    implementation(project(":feature:status"))
    implementation(project(":feature:clipboard"))
    implementation(project(":feature:notifications"))
    implementation(project(":feature:messages"))
    implementation(project(":feature:files"))
    implementation(libs.activity.compose)
    // material3 used to bring these in; 1.5 no longer does
    implementation(libs.compose.material.icons)
    implementation(libs.lifecycle.runtime.compose)
    implementation(libs.okhttp)
    implementation(libs.coroutines.android)
    testImplementation(libs.junit)
    testImplementation(libs.jna)
    testImplementation(platform(libs.compose.bom))
    testImplementation(libs.compose.ui.test.junit4)
    testImplementation(libs.robolectric)
    testImplementation(libs.roborazzi)
    testImplementation(libs.roborazzi.compose)
    debugImplementation(libs.compose.ui.test.manifest)
    // The real org.json for UpdateFeedTest (Android's is a stub on the JVM)
    testImplementation(libs.json)
}
