// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam

import android.app.ActivityManager
import android.app.ApplicationExitInfo
import android.content.Context
import com.avetero.seam.crypto.diagnosticsRecord
import java.io.File
import java.time.Instant

/**
 * The last run's crash, in this run's diagnostics: they live in memory, so a crash takes them
 * with it. Only exception types and code locations are written down, never a message, which could
 * hold content (rule 6); Android adds how earlier runs ended (a native crash, not responding).
 */
internal object Crashes {
    fun install(context: Context) {
        val file = File(context.noBackupFilesDir, FILE)
        runCatching {
            if (file.exists()) file.readLines().forEach { diagnosticsRecord("crash", it) }
            file.delete()
        }
        runCatching { recordExits(context) }
        val previous = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, e ->
            runCatching { file.writeText(describe(e, System.currentTimeMillis())) }
            previous?.uncaughtException(thread, e)
        }
    }

    /** "crashed at …: IllegalStateException", its top frames, then each cause the same way. */
    fun describe(e: Throwable, at: Long): String = buildString {
        append("previous run crashed at ${Instant.ofEpochMilli(at)}")
        var t: Throwable? = e
        var depth = 0
        while (t != null && depth++ < MAX_CAUSES) {
            append(if (depth == 1) ": " else "\ncaused by ").append(t.javaClass.name)
            t.stackTrace.take(MAX_FRAMES).forEach { append("\n  at ").append(it) }
            t = t.cause?.takeIf { it !== t }
        }
        append('\n')
    }

    /** How runs since the last one recorded ended, if not by Android's usual tidying. */
    private fun recordExits(context: Context) {
        val prefs = context.getSharedPreferences("diagnostics", Context.MODE_PRIVATE)
        val seen = prefs.getLong(LAST_EXIT, 0)
        val exits = context.getSystemService(ActivityManager::class.java).getHistoricalProcessExitReasons(context.packageName, 0, 5)
            .filter { it.timestamp > seen }
        exits.sortedBy { it.timestamp }.forEach { exit ->
            val why = when (exit.reason) {
                ApplicationExitInfo.REASON_CRASH -> "crashed"
                ApplicationExitInfo.REASON_CRASH_NATIVE -> "crashed in native code"
                ApplicationExitInfo.REASON_ANR -> "stopped responding"
                else -> return@forEach
            }
            diagnosticsRecord("crash", "a run $why at ${Instant.ofEpochMilli(exit.timestamp)}")
        }
        exits.maxOfOrNull { it.timestamp }?.let { prefs.edit().putLong(LAST_EXIT, it).apply() }
    }

    private const val FILE = "last-crash.txt"
    private const val LAST_EXIT = "last_exit"
    private const val MAX_FRAMES = 12
    private const val MAX_CAUSES = 4
}
