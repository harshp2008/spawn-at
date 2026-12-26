package dev.harshp.flashtruth

import java.io.File

/**
 * The status file the laptop polls, `runs/<runId>.status`: one line per state, the last line wins.
 * `recording <phone unix ms>`, then `done <clip bytes>` or `error <one line of text>`. The laptop
 * parses it in `parse_status` (`crates/spawn-at-verify/src/truth/session.rs`).
 */
object StatusLines {
    fun recording(phoneUnixMs: Long) = "recording $phoneUnixMs"
    fun done(bytes: Long) = "done $bytes"

    /** Newlines would start a new status line, so they become spaces; at most 300 characters. */
    fun error(message: String) = "error " + message.replace(Regex("[\\r\\n]+"), " ").trim().take(300)
}

/** One run as the screen lists it. */
data class RunSummary(val runId: String, val state: String, val bytes: Long?)

object RunLog {
    /** The state of one status file's text, as the laptop would read it. */
    fun summarize(runId: String, text: String): RunSummary {
        val last = text.lineSequence().map { it.trim() }.lastOrNull { it.isNotEmpty() } ?: ""
        val word = last.substringBefore(' ')
        val rest = last.substringAfter(' ', "")
        return when (word) {
            "done" -> RunSummary(runId, "done", rest.toLongOrNull())
            "recording" -> RunSummary(runId, "recording", null)
            "error" -> RunSummary(runId, "error: $rest", null)
            else -> RunSummary(runId, "unknown", null)
        }
    }

    /** The newest [limit] runs in [dir], newest first. */
    fun recent(dir: File, limit: Int = 8): List<RunSummary> =
        (dir.listFiles { f -> f.name.endsWith(".status") } ?: emptyArray())
            .sortedByDescending { it.lastModified() }
            .take(limit)
            .map { summarize(it.name.removeSuffix(".status"), it.readText()) }
}

/** Appends status lines to `runs/<runId>.status` in [dir]. */
class StatusFile(dir: File, runId: String) {
    private val file = File(dir, "$runId.status")

    fun write(line: String) {
        file.parentFile?.mkdirs()
        file.appendText(line + "\n")
    }
}
