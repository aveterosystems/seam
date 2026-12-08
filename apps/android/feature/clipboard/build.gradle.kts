// SPDX-License-Identifier: AGPL-3.0-only
plugins {
    alias(libs.plugins.seam.android.library)
}

android {
    namespace = "com.avetero.seam.feature.clipboard"
}

// The send tests call the Rust core (its clip rules), built for this machine by core:crypto
val coreDir = rootDir.resolve("../../core")
tasks.withType<Test>().configureEach {
    dependsOn(":core:crypto:cargoHost")
    systemProperty("jna.library.path", coreDir.resolve("target/debug").path)
}

dependencies {
    implementation(project(":core:session"))
    testImplementation(libs.junit)
    testImplementation(libs.jna)
    // A real clipboard for the password tests
    testImplementation(libs.robolectric)
}
