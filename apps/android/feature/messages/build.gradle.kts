// SPDX-License-Identifier: AGPL-3.0-only
plugins {
    alias(libs.plugins.seam.android.library)
}

android {
    namespace = "com.avetero.seam.feature.messages"
}

dependencies {
    implementation(project(":core:session"))
    implementation(project(":feature:notifications"))
    testImplementation(libs.junit)
    testImplementation(libs.robolectric)
}
