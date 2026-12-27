// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam

import android.app.Application
import android.os.Build
import android.provider.Settings
import com.avetero.seam.feature.StatusFeature
import com.avetero.seam.feature.clipboard.ClipboardFeature
import com.avetero.seam.feature.files.FilesFeature
import com.avetero.seam.feature.messages.MessagesFeature
import com.avetero.seam.feature.messages.PauseWatch
import com.avetero.seam.feature.notifications.NotificationsFeature
import com.avetero.seam.session.SessionState
import com.avetero.seam.session.PairingOutcome
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import com.avetero.seam.session.FilePendingStore
import com.avetero.seam.session.KeystoreStateStore
import com.avetero.seam.session.NsdLan
import com.avetero.seam.session.PrefsSettingsStore
import com.avetero.seam.crypto.Tor
import com.avetero.seam.crypto.filesCapability
import com.avetero.seam.session.TorLan
import com.avetero.seam.session.Session
import java.io.File
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.SupervisorJob

/** Owns the one Session for the process; the UI and ConnectionService just watch it. */
class SeamApplication : Application() {
    lateinit var session: Session
        private set
    lateinit var updater: Updater
        private set
    /** When pairing with this Mac finished (unix ms), for Settings; null when unknown or unpaired. */
    val pairedAt: StateFlow<Long?> get() = _pairedAt
    private val _pairedAt = MutableStateFlow<Long?>(null)

    /** Tor, one per process: started on first use, dormant while there's nothing to send. */
    lateinit var tor: TorLan
        private set

    @OptIn(ExperimentalCoroutinesApi::class)
    override fun onCreate() {
        super.onCreate()
        Crashes.install(this) // first: the last run's crash leads this run's diagnostics
        SystemTime.is24Hour = { android.text.format.DateFormat.is24HourFormat(this) }
        val name = Settings.Global.getString(contentResolver, Settings.Global.DEVICE_NAME) ?: Build.MODEL
        val dir = File(filesDir, "seam")
        // Only times Tor's start retries: TorLan's own state is guarded by its lock
        tor = TorLan(Tor(dir.path), CoroutineScope(SupervisorJob() + Dispatchers.Default))
        session = Session(
            store = KeystoreStateStore(dir),
            tor = tor,
            myName = name,
            myModel = Build.MODEL,
            // One thread for all session state: no locks, no races. Nothing that escapes a handler
            // may crash the process; the session shows it instead.
            debugLog = if (BuildConfig.DEBUG) { line -> android.util.Log.d("SeamSession", line) } else null,
            lan = NsdLan(this),
            settingsStore = PrefsSettingsStore(this),
            pendingStore = FilePendingStore(File(noBackupFilesDir, "seam")),
            appVersion = BuildConfig.VERSION_NAME,
            capabilities = if (filesInThisBuild) listOf(filesCapability()) else emptyList(),
            scope = CoroutineScope(
                SupervisorJob() + Dispatchers.Default.limitedParallelism(1) +
                    CoroutineExceptionHandler { _, _ -> if (::session.isInitialized) session.internalError() },
            ),
        )
        // Screens find each one by type (session.feature<T>()): a new feature is one line here
        val notifications = NotificationsFeature(this, session)
        val messages = MessagesFeature(this, session, smsAvailable = BuildConfig.FLAVOR == "full", notifications = notifications)
        val files = FilesFeature.create(this, session, enabled = filesInThisBuild)
        listOf(StatusFeature(this), ClipboardFeature(this, session), notifications, messages, files).forEach(session::register)
        // The computer asked for conversations before the user allowed it: ask once, by its name
        messages.onAsk = { ask -> MessagesAsk.post(this, computerName(), ask) }
        files.onAsk = { ask -> FilesAsk.post(this, computerName(), ask) }
        session.start()
        // Checks only once paired and the user has answered the updates question (SR-17-04)
        updater = Updater(this) { session.paired }.also { it.start() }
        val ui = getSharedPreferences("ui", MODE_PRIVATE)
        _pairedAt.value = ui.getLong(PAIRED_AT, 0).takeIf { it > 0 }
        CoroutineScope(Dispatchers.Main).launch {
            session.pairingOutcome.collect {
                if (it != PairingOutcome.NewMac) return@collect
                // Straight from one computer to another: the old one's asks go, whose Allow does nothing now
                MessagesAsk.cancel(this@SeamApplication)
                FilesAsk.cancel(this@SeamApplication)
                _pairedAt.value = System.currentTimeMillis()
                ui.edit().putLong(PAIRED_AT, _pairedAt.value!!).apply()
            }
        }
        // Pausing drops every picture Messages kept, at the moment it starts. A pause seen only after
        // it ran out still counts: no resume came to settle it (a quick resume settles its own)
        CoroutineScope(Dispatchers.Main).launch {
            val pauses = PauseWatch(ui.getLong(PAUSE_SETTLED, 0L)) { ui.edit().putLong(PAUSE_SETTLED, it).apply() }
            session.settings.collect { settings ->
                val until = settings.pausedUntil
                if (pauses.isNew(until)) messages.paused { pauses.settled(until) }
            }
        }
        // Forgetting the Mac forgets its last copy too (SR-11-09), and when it was paired
        CoroutineScope(Dispatchers.Main).launch {
            session.state.collect {
                if (it != SessionState.Unpaired) return@collect
                session.feature<ClipboardFeature>().clearFromMac()
                MessagesAsk.cancel(this@SeamApplication) // its Allow was for the computer forgotten
                FilesAsk.cancel(this@SeamApplication)
                _pairedAt.value = null
                ui.edit().remove(PAIRED_AT).apply()
            }
        }
    }

    private fun computerName(): String = when (val st = session.state.value) {
        is SessionState.Connected -> st.macName
        is SessionState.Idle -> st.macName
        is SessionState.Connecting -> st.macName
        else -> "your computer"
    }

    private companion object {
        const val PAIRED_AT = "paired_at"
        const val PAUSE_SETTLED = "pause_settled"
    }
}
