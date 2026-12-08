// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect

/** Texts on the computer need the SMS store and sending: only the full (GitHub) build can ask. */
internal val textsInThisBuild get() = BuildConfig.FLAVOR == "full"

/** What Messages carries in this build, in words: "texts and chats", or in the Play build (no texts) "chats". */
internal val messagesWhat get() = if (textsInThisBuild) "texts and chats" else "chats"

/** The computer's ask, worded the same on its card and its notification. */
internal val messagesAskLine get() = "Nothing from your ${if (textsInThisBuild) "texts or chats" else "chats"} leaves this phone until you allow it"

private val textPermissions = arrayOf(Manifest.permission.READ_SMS, Manifest.permission.SEND_SMS, Manifest.permission.READ_CONTACTS)

internal fun textsAllowed(context: Context) =
    listOf(Manifest.permission.READ_SMS, Manifest.permission.SEND_SMS).all { context.checkSelfPermission(it) == PackageManager.PERMISSION_GRANTED }

/** Whether texts are allowed, re-checked on coming back from Android's settings. */
@Composable
internal fun rememberTextsAllowed(): Boolean {
    val context = LocalContext.current
    var allowed by remember { mutableStateOf(textsAllowed(context)) }
    LifecycleResumeEffect(Unit) {
        allowed = textsAllowed(context)
        onPauseOrDispose {}
    }
    return allowed
}

/**
 * Board A03 / A06 "Texts on your computer" (full build only): asks for SMS (and contacts, for
 * names) in one go. Once Android stops asking, Allow opens Seam's app info instead.
 */
@Composable
internal fun TextsItem(allowed: Boolean, inSettings: Boolean = false, onChanged: (Boolean) -> Unit = {}) {
    val context = LocalContext.current
    var denied by rememberSaveable { mutableStateOf(false) }
    var explain by remember { mutableStateOf(false) }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) {
        val ok = textsAllowed(context)
        denied = !ok
        onChanged(ok)
    }
    val allow: () -> Unit = {
        val activity = context as? Activity
        if (denied && activity != null && !activity.shouldShowRequestPermissionRationale(Manifest.permission.READ_SMS)) {
            runCatching { context.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", context.packageName, null))) }
        } else {
            ask.launch(textPermissions)
        }
    }
    Item(
        // Short, so it stays one line beside Allow; the section or checklist around it says where they go
        title = "Texts",
        // Settings' rows lead with their state, as "On · sends your copies" does; the checklist's say Allowed
        subtitle = when {
            inSettings -> if (allowed) "On · read and reply on your computer" else "Off · read and reply on your computer"
            allowed -> "Allowed"
            else -> "Read and reply on your computer"
        },
        lead = painterResource(R.drawable.ic_message),
        onClick = if (!allowed) allow else if (inSettings) ({ explain = true }) else null,
    ) {
        when {
            // Optional, as Automatic clipboard is: tonal, so it never competes with the checklist's filled Allow
            !allowed -> Pill("Allow", allow, PillKind.Tonal, modifier = Modifier.semantics { contentDescription = "Allow texts" })
            // Turned off only in Android's settings: an info glyph that says so, as Automatic clipboard's does
            inSettings -> Icon(painterResource(R.drawable.ic_info), contentDescription = null, tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(20.dp))
            else -> Done()
        }
    }
    if (explain) {
        SeamDialog(
            "Texts on your computer",
            "Your computer shows this phone's texts, and texts you write there are sent from this phone's number. To stop, turn off SMS for Seam in App info › Permissions.",
            onDismiss = { explain = false },
        ) { close ->
            Pill("Close", close, PillKind.Text)
            Pill("App info", {
                close()
                runCatching { context.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", context.packageName, null))) }
            }, PillKind.Text)
        }
    }
}
