package app.folio.notes.ui.navigation

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class FolioNavigationTest {
    @Test
    fun primaryDestinationsAndBottomChromeVisibilityFollowMaterialAdaptiveRules() {
        assertEquals(
            listOf("Journals", "Notes", "Memories", "Insights"),
            PrimaryDestination.entries.map { it.label },
        )

        assertEquals(
            PrimaryDestination.INSIGHTS,
            resolveDestination(
                journalsActive = true,
                listViewOpen = true,
                galleryOpen = true,
                insightsOpen = true,
            ),
        )
        assertEquals(
            PrimaryDestination.MEMORIES,
            resolveDestination(
                journalsActive = true,
                listViewOpen = true,
                galleryOpen = true,
                insightsOpen = false,
            ),
        )
        assertEquals(
            PrimaryDestination.NOTES,
            resolveDestination(
                journalsActive = true,
                listViewOpen = true,
                galleryOpen = false,
                insightsOpen = false,
            ),
        )
        assertEquals(
            PrimaryDestination.JOURNALS,
            resolveDestination(
                journalsActive = true,
                listViewOpen = false,
                galleryOpen = false,
                insightsOpen = false,
            ),
        )

        assertFalse(shouldShowBottomNav(isTabletRail = false, imeVisible = true, isLocked = false))
        assertFalse(shouldShowBottomNav(isTabletRail = true, imeVisible = false, isLocked = false))
        assertFalse(shouldShowBottomNav(isTabletRail = false, imeVisible = false, isLocked = true))
        assertTrue(shouldShowBottomNav(isTabletRail = false, imeVisible = false, isLocked = false))

        assertNull(openTabBadgeLabel(0))
        assertEquals("3", openTabBadgeLabel(3))
    }
}
