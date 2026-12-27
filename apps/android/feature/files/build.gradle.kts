// SPDX-License-Identifier: AGPL-3.0-only
plugins {
    alias(libs.plugins.seam.android.library)
}

android {
    namespace = "com.avetero.seam.feature.files"
}

// The tests call the Rust core (its rules and its sealing), built for this machine by core:crypto
val coreDir = rootDir.resolve("../../core")
tasks.withType<Test>().configureEach {
    dependsOn(":core:crypto:cargoHost")
    systemProperty("jna.library.path", coreDir.resolve("target/debug").path)
}

dependencies {
    implementation(project(":core:session"))
    implementation(libs.coroutines.android)
    testImplementation(libs.junit)
    testImplementation(libs.jna)
    testImplementation(libs.coroutines.test)
    testImplementation(libs.robolectric)
}
