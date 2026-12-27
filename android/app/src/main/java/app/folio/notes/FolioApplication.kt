package app.folio.notes

import android.app.Application
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.ProcessLifecycleOwner
import app.folio.notes.data.AndroidTokenStore
import app.folio.notes.sync.FolioSyncWorker
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import uniffi.folio_ffi.FolioEngine
import java.io.File

class FolioApplication : Application() {
    lateinit var engine: FolioEngine
        private set

    private val appScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    override fun onCreate() {
        super.onCreate()
        val dataDir = File(filesDir, "folio_data").apply { mkdirs() }
        engine = FolioEngine(dataDir.absolutePath, AndroidTokenStore(this))

        ProcessLifecycleOwner.get().lifecycle.addObserver(object : DefaultLifecycleObserver {
            override fun onStop(owner: LifecycleOwner) {
                appScope.launch {
                    try {
                        val flushed = engine.flushPendingBeforeClose()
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
