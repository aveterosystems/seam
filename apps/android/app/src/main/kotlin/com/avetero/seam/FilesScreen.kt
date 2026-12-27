// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.avetero.seam.feature.files.FilesFeature
import com.avetero.seam.feature.files.FilesSwitch

/** Only the full build has Android's permission for Files. For now it's in nightly and debug builds, not in a release. */
internal val filesInThisBuild get() = filesIn(BuildConfig.FLAVOR, BuildConfig.VERSION_NAME, BuildConfig.DEBUG)

internal fun filesIn(flavor: String, version: String, debug: Boolean) = flavor == "full" && (debug || "-nightly." in version)

/** The computer's ask, worded the same on its card and its notification. */
internal const val filesAskLine = "It can look through this phone's folders and save copies. It can't change or delete anything."

/** What TalkBack says for Files' Allow, wherever it shows: what it allows. */
internal const val ALLOW_FILES = "Allow your files on your computer"

/**
 * Files' one line, on Home, in Settings and on its own card. [permitted]: Android's All files access.
 * [supported]: the computer's Seam has Files. [pause]: the status chip's words while paused here.
 */
internal fun filesLine(
    on: Boolean, permitted: Boolean, computer: String?, waiting: Boolean = false, supported: Boolean = true, pause: String? = null,
): String = when {
    waiting -> "Your computer is asking to see your files"
    !on -> "Off"
    !permitted -> "Android has to allow it too"
    !supported -> "Needs a newer Seam on your computer"
    pause != null -> pause
    else -> if (computer != null) "On · $computer" else "On"
}

/** What sums Files up outside its page. [sending]: the computer can look now. */
data class FilesSummary(val line: String, val waiting: Boolean = false, val sending: Boolean = false)

/** The row that opens Files, on Home and in Settings: its line, and while the computer waits, Allow at its end. */
@Composable
internal fun FilesItem(summary: FilesSummary, onOpen: () -> Unit, onAllow: () -> Unit = {}) {
    Item("Files", summary.line, lead = painterResource(R.drawable.ic_folder), onClick = onOpen) {
        if (summary.waiting) Pill("Allow", onAllow, PillKind.Tonal, modifier = Modifier.semantics { contentDescription = ALLOW_FILES }) else Chevron()
    }
}

/** Android's All files access, looked at again on coming back from its settings. */
@Composable
private fun rememberFilesPermission(feature: FilesFeature): Boolean {
    var permitted by remember { mutableStateOf(feature.hasPermission()) }
    LifecycleResumeEffect(Unit) {
        permitted = feature.hasPermission()
        onPauseOrDispose {}
    }
    return permitted
}

/** [FilesItem]'s summary, from the feature. */
@Composable
internal fun rememberFiles(feature: FilesFeature, computer: String?, supported: Boolean, pause: String?): FilesSummary {
    val switch by feature.switch.collectAsStateWithLifecycle()
    val waiting by feature.waiting.collectAsStateWithLifecycle()
    val on = switch == FilesSwitch.On
    val permitted = rememberFilesPermission(feature)
    return FilesSummary(filesLine(on, permitted, computer, waiting, supported, pause), waiting, on && permitted)
}

/** Settings › Files, bound to the feature. */
@Composable
fun FilesPage(feature: FilesFeature, computer: String?, supported: Boolean, pause: String?, onResume: () -> Unit, onBack: () -> Unit) {
    val switch by feature.switch.collectAsStateWithLifecycle()
    val waiting by feature.waiting.collectAsStateWithLifecycle()
    val context = LocalContext.current
    FilesScreen(
        switch == FilesSwitch.On, rememberFilesPermission(feature), computer,
        onSwitch = {
            feature.setOn(it)
            FilesAsk.cancel(context) // answered here
        },
        onOpenAndroid = { FilesAsk.openPermission(context) },
        waiting = waiting, supported = supported, pause = pause, onResume = onResume, onBack = onBack,
    )
}

/**
 * Settings › Files: its switch, Android's own permission when that's still needed, and what the
 * computer can and can't do with it.
 */
@Composable
fun FilesScreen(
    on: Boolean, permitted: Boolean, computer: String?, onSwitch: (Boolean) -> Unit, onOpenAndroid: () -> Unit,
    /** The computer asked: the card is the question, with Allow in place of its switch. */
    waiting: Boolean = false,
    supported: Boolean = true,
    pause: String? = null,
    onResume: () -> Unit = {},
    onBack: () -> Unit,
) {
    SubScreen("Files", onBack) {
        MasterCard(
            on, if (waiting) filesAskLine else filesLine(on, permitted, computer, supported = supported, pause = pause),
            enabled = true, locked = { 1f }, onChange = onSwitch, paused = pause != null,
            // On, but nothing can come yet: not the healthy teal
            quiet = !permitted || !supported,
            onAllow = if (waiting) ({ onSwitch(true) }) else null,
            title = if (waiting) "Show your files on ${computer ?: "your computer"}?" else "Show on your computer",
            allowLabel = ALLOW_FILES,
        )
        Unfold(on && !permitted) { OneMoreStep(onOpenAndroid) }
        // As Messages' paused row: what it means, and the way out
        Unfold(on && permitted && pause != null) {
            Section(null) { Item("Nothing is read or sent while paused") { Pill("Resume", onResume, PillKind.Filled) } }
        }
        Section("What your computer can do") {
            Item("Look through your folders", "Photos, downloads and documents, not other apps' private files", lead = painterResource(R.drawable.ic_folder))
            Item("Open a file or save a copy", "It travels end-to-end encrypted, straight to your computer", lead = painterResource(R.drawable.ic_download))
            Item("Never change anything", "It can't edit, move or delete what's on this phone", lead = painterResource(R.drawable.ic_lock))
        }
        // Android keeps its permission when Seam's switch goes off, so the row stays while it's there
        Unfold(permitted) {
            Section(null) {
                Item(
                    "All files access", if (on) "Allowed. Change it in Android settings" else "Still allowed. Turn it off in Android settings",
                    lead = painterResource(R.drawable.ic_open_in_new), onClick = onOpenAndroid,
                )
            }
        }
    }
}

/** Android has no pop-up for All files access, only a page of its settings: what to do there, before going. */
@Composable
private fun OneMoreStep(onOpen: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth().background(scheme.secondaryContainer, RoundedCornerShape(28.dp)).padding(start = 16.dp, end = 16.dp, top = 20.dp, bottom = 16.dp)) {
        Text("One more step", style = MaterialTheme.typography.titleLarge, color = scheme.onSecondaryContainer, modifier = Modifier.semantics { heading() })
        Text(
            "On the next screen, turn on “Allow access to manage all files” for Seam.",
            style = MaterialTheme.typography.bodyMedium.copy(lineBreak = LineBreak.Heading), color = scheme.onSecondaryContainer.copy(alpha = 0.8f), modifier = Modifier.padding(top = 4.dp),
        )
        Spacer(Modifier.height(12.dp))
        Pill("Open Android settings", onOpen, PillKind.Filled)
    }
}
