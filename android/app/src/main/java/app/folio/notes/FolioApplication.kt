package app.folio.notes

import android.app.Application
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.ProcessLifecycleOwner
import app.folio.notes.data.AndroidTokenStore
import app.folio.notes.data.exportSystemCaBundle
import app.folio.notes.sync.FolioSyncWorker
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import uniffi.folio_ffi.FolioEngine
import java.io.File

class FolioApplication : Application() {
    var engine: FolioEngine? = null
        private set

    var startupError: String? = null
        private set

    private val appScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    override fun onCreate() {
        super.onCreate()
        val dataDir = File(filesDir, "folio_data").apply { mkdirs() }
        exportSystemCaBundle(File(dataDir, "ca-certificates.pem"))
        try {
            engine = FolioEngine(dataDir.absolutePath, AndroidTokenStore(this))
        } catch (t: Throwable) {
            startupError = "${t::class.java.simpleName}: ${t.message ?: "Failed to load native Rust library (libfolio_ffi.so)"}"
        }

        ProcessLifecycleOwner.get().lifecycle.addObserver(object : DefaultLifecycleObserver {
            override fun onStop(owner: LifecycleOwner) {
                val activeEngine = engine ?: return
                appScope.launch {
                    try {
                        val flushed = activeEngine.flushPendingBeforeClose()
                        if (!flushed) {
                            FolioSyncWorker.enqueueOfflineFlush(this@FolioApplication)
                        }
                    } catch (_: Throwable) {
                        FolioSyncWorker.enqueueOfflineFlush(this@FolioApplication)
                    }
                }
            }
        })
    }
}
