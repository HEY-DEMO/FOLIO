package app.folio.notes.data

import android.content.Context
import android.content.SharedPreferences
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey
import uniffi.folio_ffi.FfiTokenStore
import uniffi.folio_ffi.FolioFfiException

class AndroidTokenStore(context: Context) : FfiTokenStore {
    private val prefs: SharedPreferences = try {
        val masterKey = MasterKey.Builder(context.applicationContext)
            .setKeyScheme(MasterKey.KeyScheme.AES256_GCM)
            .build()
        EncryptedSharedPreferences.create(
            context.applicationContext,
            PREFS_NAME,
            masterKey,
            EncryptedSharedPreferences.PrefKeyEncryptionScheme.AES256_SIV,
            EncryptedSharedPreferences.PrefValueEncryptionScheme.AES256_GCM,
        )
    } catch (_: Throwable) {
        context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
    }

    override fun getToken(): String? {
        return prefs.getString(KEY_GITHUB_TOKEN, null)
    }

    override fun setToken(token: String) {
        if (!prefs.edit().putString(KEY_GITHUB_TOKEN, token).commit()) {
            throw FolioFfiException.Sync("Failed to persist GitHub token cleanly")
        }
    }

    override fun deleteToken() {
        prefs.edit().remove(KEY_GITHUB_TOKEN).commit()
    }

    companion object {
        private const val PREFS_NAME = "folio_secure_prefs"
        private const val KEY_GITHUB_TOKEN = "github_sync_token"
    }
}
