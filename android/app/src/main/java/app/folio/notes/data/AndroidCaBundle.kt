package app.folio.notes.data

import java.io.File
import java.security.KeyStore
import java.security.MessageDigest
import java.util.Base64
import javax.net.ssl.TrustManager
import javax.net.ssl.TrustManagerFactory
import javax.net.ssl.X509TrustManager

private const val PEM_BEGIN = "-----BEGIN CERTIFICATE-----"
private const val PEM_END = "-----END CERTIFICATE-----"
private const val PEM_LINE_LEN = 64

/**
 * Encodes unique DER-encoded X.509 certificates as a concatenated OpenSSL PEM bundle.
 */
fun encodeCertificatesToPem(derCerts: Iterable<ByteArray>): String {
    val seenSha256 = HashSet<String>()
    val encoder = Base64.getEncoder()
    val md = MessageDigest.getInstance("SHA-256")
    val out = StringBuilder()

    for (der in derCerts) {
        if (der.isEmpty()) continue
        val fingerprint = md.digest(der).joinToString("") { "%02x".format(it) }
        if (!seenSha256.add(fingerprint)) continue

        val b64 = encoder.encodeToString(der)
        out.append(PEM_BEGIN).append('\n')
        var idx = 0
        while (idx < b64.length) {
            val end = minOf(idx + PEM_LINE_LEN, b64.length)
            out.append(b64, idx, end).append('\n')
            idx = end
        }
        out.append(PEM_END).append('\n')
    }
    return out.toString()
}

fun collectDerCertsFromTrustManagers(managers: Array<TrustManager>): List<ByteArray> =
    managers
        .filterIsInstance<X509TrustManager>()
        .flatMap { tm -> tm.acceptedIssuers.orEmpty().map { it.encoded } }

/**
 * Exports Android's system and user-installed X.509 trust anchors into a PEM file that
 * vendored OpenSSL (used by libgit2) can load via `set_ssl_cert_file`.
 */
fun exportSystemCaBundle(outputFile: File): File? = runCatching {
    val collected = ArrayList<ByteArray>()

    val tmf = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm())
    tmf.init(null as KeyStore?)
    collected.addAll(collectDerCertsFromTrustManagers(tmf.trustManagers))

    runCatching {
        val androidStore = KeyStore.getInstance("AndroidCAStore")
        androidStore.load(null)
        val aliases = androidStore.aliases()
        while (aliases.hasMoreElements()) {
            val alias = aliases.nextElement()
            val cert = androidStore.getCertificate(alias)
            if (cert != null) collected.add(cert.encoded)
        }
    }

    val pem = encodeCertificatesToPem(collected)
    if (pem.isBlank()) return@runCatching null

    outputFile.parentFile?.mkdirs()
    val tmp = File(outputFile.parentFile, "${outputFile.name}.tmp")
    tmp.writeText(pem, Charsets.UTF_8)
    if (!tmp.renameTo(outputFile)) {
        outputFile.writeText(pem, Charsets.UTF_8)
        tmp.delete()
    }
    outputFile
}.getOrNull()
