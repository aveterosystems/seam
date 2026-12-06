// SPDX-License-Identifier: AGPL-3.0-only
plugins {
    alias(libs.plugins.seam.android.library)
}

android {
    namespace = "com.avetero.seam.feature.messages"
}

// The picture tests call the Rust core (its limits), built for this machine by core:crypto
val coreDir = rootDir.resolve("../../core")
tasks.withType<Test>().configureEach {
    dependsOn(":core:crypto:cargoHost")
    systemProperty("jna.library.path", coreDir.resolve("target/debug").path)
}

dependencies {
    implementation(project(":core:session"))
    implementation(project(":feature:notifications"))
    testImplementation(libs.junit)
    testImplementation(libs.jna)
    // Real Bitmaps, notifications and content for the picture tests
    testImplementation(libs.robolectric)
}
