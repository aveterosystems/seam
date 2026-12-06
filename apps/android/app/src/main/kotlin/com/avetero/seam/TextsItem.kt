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
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.lifecycle.compose.LifecycleResumeEffect

/** Texts on the computer need the SMS store and sending: only the full (GitHub) build can ask. */
internal val textsInThisBuild get() = BuildConfig.FLAVOR == "full"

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
        title = "Texts on your computer",
        // Settings' rows lead with their state, as "On · sends your copies" does; the checklist's say Allowed
        subtitle = when {
            !allowed -> "Read and reply there"
            inSettings -> "On · read and reply there"
            else -> "Allowed"
        },
        lead = painterResource(R.drawable.ic_message),
        onClick = if (allowed) null else allow,
    ) {
        if (!allowed) Pill("Allow", allow, PillKind.Filled) else if (!inSettings) Done()
    }
}
