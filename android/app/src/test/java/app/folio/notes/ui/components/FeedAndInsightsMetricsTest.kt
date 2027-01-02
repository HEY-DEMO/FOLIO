package app.folio.notes.ui.components

import org.junit.Assert.assertEquals
import org.junit.Test

class FeedAndInsightsMetricsTest {
    @Test
    fun swipeUndoAndInsightsBarAndLightboxMetricsWork() {
        val archived = PendingSwipeUndo.Archived(
            path = "/notes/roadmap.md",
            previousArchived = false,
            title = "Roadmap",
        )
        assertEquals("Archived \"Roadmap\"", formatSwipeUndoLabel(archived))

        val trashed = PendingSwipeUndo.Trashed(
            trashId = "t-1",
            title = "Draft",
        )
        assertEquals("Moved \"Draft\" to Trash", formatSwipeUndoLabel(trashed))

        assertEquals("Show Calendar Heatmap", resolveHeatmapToggleLabel(collapsed = true))
        assertEquals("Hide Calendar Heatmap", resolveHeatmapToggleLabel(collapsed = false))

        assertEquals(0f, computeDistributionFillFraction(0u, 10u), 0.001f)
        assertEquals(0.06f, computeDistributionFillFraction(1u, 100u), 0.001f)
        assertEquals(0.5f, computeDistributionFillFraction(5u, 10u), 0.001f)

        assertEquals(2.2f, computeZoomToggleTarget(1.0f), 0.001f)
        assertEquals(1.0f, computeZoomToggleTarget(2.2f), 0.001f)
    }
}
