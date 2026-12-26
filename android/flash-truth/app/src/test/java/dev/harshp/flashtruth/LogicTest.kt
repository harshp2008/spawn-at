package dev.harshp.flashtruth

import java.io.File
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CommandsTest {
    @Test fun recordWithValidExtras() {
        assertEquals(
            Parsed.Ok(Command.Record("calc-001-1798243918519", 3800)),
            Commands.parse(Commands.ACTION_RECORD, "calc-001-1798243918519", 3800),
        )
    }

    @Test fun probeNeedsNoExtras() {
        assertEquals(Parsed.Ok(Command.Probe), Commands.parse(Commands.ACTION_PROBE, null, null))
    }

    @Test fun launcherIntentIsNotACommand() {
        assertEquals(Parsed.NotACommand, Commands.parse("android.intent.action.MAIN", null, null))
        assertEquals(Parsed.NotACommand, Commands.parse(null, null, null))
    }

    @Test fun pathInRunIdIsRefusedWithoutAFileName() {
        // "../x" must never become a status file name outside runs/.
        val p = Commands.parse(Commands.ACTION_RECORD, "../x", 1000) as Parsed.Bad
        assertNull(p.runId)
        assertFalse(Commands.isValidRunId(""))
        assertFalse(Commands.isValidRunId("a".repeat(121)))
        assertTrue(Commands.isValidRunId("a".repeat(120)))
    }

    @Test fun missingOrWildDurationNamesTheRun() {
        // `--ei` instead of `--el` arrives as a missing long extra.
        assertEquals("calc-1", (Commands.parse(Commands.ACTION_RECORD, "calc-1", null) as Parsed.Bad).runId)
        assertTrue(Commands.parse(Commands.ACTION_RECORD, "calc-1", 199) is Parsed.Bad)
        assertTrue(Commands.parse(Commands.ACTION_RECORD, "calc-1", 60_001) is Parsed.Bad)
        assertTrue(Commands.parse(Commands.ACTION_RECORD, "calc-1", 60_000) is Parsed.Ok)
    }
}

class StatusTest {
    @Test fun errorTextStaysOnOneLine() {
        assertEquals("error camera in use by another app", StatusLines.error("camera in use\nby another app"))
        assertEquals(306, StatusLines.error("x".repeat(500)).length)
    }

    @Test fun lastLineWinsLikeTheLaptop() {
        assertEquals(RunSummary("r", "done", 1234), RunLog.summarize("r", "recording 5\ndone 1234\n"))
        assertEquals(RunSummary("r", "recording", null), RunLog.summarize("r", "recording 5\n\n"))
        assertEquals(RunSummary("r", "error: busy", null), RunLog.summarize("r", "recording 5\nerror busy"))
        assertEquals(RunSummary("r", "unknown", null), RunLog.summarize("r", ""))
    }

    @Test fun statusFileAppendsAndRecentListsNewestFirst() {
        val dir: File = Files.createTempDirectory("runs").toFile()
        try {
            StatusFile(dir, "a").write(StatusLines.recording(1))
            StatusFile(dir, "a").write(StatusLines.done(99))
            File(dir, "a.status").setLastModified(1_000_000)
            StatusFile(dir, "b").write(StatusLines.recording(2))
            File(dir, "b.status").setLastModified(2_000_000)
            assertEquals("recording 1\ndone 99\n", File(dir, "a.status").readText())
            assertEquals(listOf("b", "a"), RunLog.recent(dir).map { it.runId })
            assertEquals(99L, RunLog.recent(dir)[1].bytes)
        } finally {
            dir.deleteRecursively()
        }
    }
}

class ModePlannerTest {
    private fun cam(
        id: String,
        back: Boolean = true,
        hs: List<HighSpeedConfig> = emptyList(),
        ae: List<Pair<Int, Int>> = listOf(15 to 30, 30 to 30),
        sizes: List<Pair<Int, Int>> = listOf(1920 to 1080, 1280 to 720, 3840 to 2160),
    ) = CameraCaps(id, back, "FULL", hs, ae, sizes)

    @Test fun picksFixed240AtHdOverRanged() {
        // What the A55's back camera reportedly declares: 720p, 120 and 240 fps (unverified).
        val c = cam(
            "0",
            hs = listOf(
                HighSpeedConfig(1280, 720, 30, 240),
                HighSpeedConfig(1280, 720, 120, 120),
                HighSpeedConfig(1280, 720, 240, 240),
            ),
        )
        assertEquals(CaptureMode("0", 1280, 720, 240, true), ModePlanner.choose(listOf(c)))
    }

    @Test fun tooSmallHighSpeedFallsBackToNormal() {
        val c = cam("0", hs = listOf(HighSpeedConfig(640, 480, 240, 240)), ae = listOf(30 to 30, 60 to 60, 7 to 60))
        val m = ModePlanner.choose(listOf(c))!!
        assertEquals(CaptureMode("0", 1920, 1080, 60, false), m)
        assertTrue(m.lowConfidence)
    }

    @Test fun backCameraWinsOverAFasterFrontOne() {
        val front = cam("1", back = false, hs = listOf(HighSpeedConfig(1920, 1080, 240, 240)))
        val back = cam("0", hs = listOf(HighSpeedConfig(1280, 720, 120, 120)))
        assertEquals("0", ModePlanner.choose(listOf(front, back))!!.cameraId)
    }

    @Test fun noFixedAeRangeMeans30AndNoUsableSizeMeansNothing() {
        assertEquals(30, ModePlanner.choose(listOf(cam("0", ae = listOf(15 to 30))))!!.fps)
        assertNull(ModePlanner.choose(listOf(cam("0", sizes = listOf(640 to 480)))))
        assertNull(ModePlanner.choose(emptyList()))
    }

    @Test fun bitRateIsClamped() {
        assertEquals(44_236_800, CaptureMode("0", 1280, 720, 240, true).bitRate)
        assertEquals(8_000_000, CaptureMode("0", 1280, 720, 30, false).bitRate)
        assertEquals(100_000_000, CaptureMode("0", 3840, 2160, 240, true).bitRate)
    }

    @Test fun probeJsonEscapesAndNamesTheChoice() {
        val c = cam("0", hs = listOf(HighSpeedConfig(1280, 720, 240, 240)))
        val json = ProbeJson.build("SM-A556E \"test\"", 35, listOf(c), ModePlanner.choose(listOf(c)))
        assertTrue(json, json.contains("\"model\": \"SM-A556E \\\"test\\\"\""))
        assertTrue(json, json.contains("\"high_speed\": [[1280, 720, 240, 240]]"))
        assertTrue(json, json.contains("\"fps\": 240, \"high_speed\": true, \"low_confidence\": false"))
        assertTrue(ProbeJson.build("x", 35, emptyList(), null).contains("\"chosen\": null"))
    }
}
