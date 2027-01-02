package app.folio.notes.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class AndroidCaBundleTest {
    @Test
    fun encodeCertificatesToPemDeduplicatesAndWrapsAt64Chars() {
        val sampleA = ByteArray(90) { (it + 1).toByte() }
        val sampleB = ByteArray(48) { (it * 3).toByte() }

        val pem = encodeCertificatesToPem(listOf(sampleA, sampleA, sampleB, ByteArray(0)))
        val beginCount = Regex("-----BEGIN CERTIFICATE-----").findAll(pem).count()
        val endCount = Regex("-----END CERTIFICATE-----").findAll(pem).count()

        assertEquals(2, beginCount)
        assertEquals(2, endCount)
        val lines = pem.lines().filter { it.isNotEmpty() && !it.startsWith("-----") }
        assertTrue(lines.all { it.length <= 64 })
        assertTrue(encodeCertificatesToPem(emptyList()).isEmpty())
    }
}
