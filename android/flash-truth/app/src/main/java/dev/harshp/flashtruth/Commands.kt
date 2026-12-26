package dev.harshp.flashtruth

/**
 * What the laptop asks for. It arrives as an activity intent from
 * `adb shell am start -n dev.harshp.flashtruth/.MainActivity -a <action> --es run_id <id> --el duration_ms <ms>`
 * (see `crates/spawn-at-verify/src/truth/session.rs`, which sends it).
 */
sealed interface Command {
    /** Film one run: [durationMs] milliseconds into `runs/<runId>.mp4`. */
    data class Record(val runId: String, val durationMs: Long) : Command

    /** Write the cameras' video capabilities into `probe.json`. Changes no setting. */
    data object Probe : Command
}

/** The outcome of reading an intent. */
sealed interface Parsed {
    /** A command to run. */
    data class Ok(val command: Command) : Parsed

    /**
     * A command that cannot run. [runId] is set only when it is a valid run id, so that the reason
     * can be written to that run's status file without letting a bad id pick a file name.
     */
    data class Bad(val runId: String?, val reason: String) : Parsed

    /** A plain launch from the home screen. */
    data object NotACommand : Parsed
}

object Commands {
    const val ACTION_RECORD = "dev.harshp.flashtruth.RECORD"
    const val ACTION_PROBE = "dev.harshp.flashtruth.PROBE"

    /** The laptop's run ids are `<app>-<rep>-<unix ms>`; the same characters as its app names. */
    private val RUN_ID = Regex("^[A-Za-z0-9_-]{1,120}$")

    /** Clips longer than a minute are refused: a run films about 4 s, and storage is finite. */
    const val MAX_DURATION_MS = 60_000L
    const val MIN_DURATION_MS = 200L

    fun isValidRunId(id: String): Boolean = RUN_ID.matches(id)

    /** Reads the action and extras of an intent. [durationMs] is null when the extra is missing. */
    fun parse(action: String?, runId: String?, durationMs: Long?): Parsed = when (action) {
        ACTION_PROBE -> Parsed.Ok(Command.Probe)
        ACTION_RECORD -> {
            val id = runId?.takeIf { isValidRunId(it) }
            when {
                id == null -> Parsed.Bad(null, "run_id missing or not [A-Za-z0-9_-]{1,120}: ${runId ?: "(none)"}")
                durationMs == null -> Parsed.Bad(id, "duration_ms missing (send it with --el)")
                durationMs < MIN_DURATION_MS || durationMs > MAX_DURATION_MS ->
                    Parsed.Bad(id, "duration_ms $durationMs outside $MIN_DURATION_MS..$MAX_DURATION_MS")
                else -> Parsed.Ok(Command.Record(id, durationMs))
            }
        }
        else -> Parsed.NotACommand
    }
}
