package app.folio.notes

import app.folio.notes.ui.TabHistoryTracker
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class TabHistoryTrackerTest {
    @Test
    fun backForwardTruncatesAndPrunesClosedTabs() {
        val history = TabHistoryTracker()
        history.visit(1L)
        history.visit(2L)
        history.visit(3L)

        assertTrue(history.canGoBack())
        assertFalse(history.canGoForward())
        assertEquals(2L, history.goBack())
        assertTrue(history.canGoForward())

        history.visit(4L)
        assertFalse(history.canGoForward())
        assertEquals(2L, history.goBack())
        assertEquals(4L, history.goForward())

        history.remove(4L)
        assertFalse(history.canGoForward())
        assertEquals(1L, history.goBack())

        history.remove(1L)
        history.remove(2L)
        assertNull(history.goBack())
    }
}
