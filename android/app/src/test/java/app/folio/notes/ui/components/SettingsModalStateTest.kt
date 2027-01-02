package app.folio.notes.ui.components

import org.junit.Assert.assertEquals
import org.junit.Test

class SettingsModalStateTest {
    @Test
    fun settingsModalExposesFiveCategoriesAndFormatsReminderTime() {
        assertEquals(
            listOf("APPEARANCE", "REMINDERS", "SECURITY", "SYNC_BACKUP", "UPDATES"),
            SettingsCategory.entries.map { it.name },
        )
        assertEquals("Appearance", settingsCategoryLabel(SettingsCategory.APPEARANCE))
        assertEquals("Journal & Reminders", settingsCategoryLabel(SettingsCategory.REMINDERS))
        assertEquals("Security", settingsCategoryLabel(SettingsCategory.SECURITY))
        assertEquals("Sync & Backup", settingsCategoryLabel(SettingsCategory.SYNC_BACKUP))
        assertEquals("Updates", settingsCategoryLabel(SettingsCategory.UPDATES))
        assertEquals("20:05", formatReminderTime(20, 5))
        assertEquals("01:15", formatReminderTime(25, 75))
    }
}
