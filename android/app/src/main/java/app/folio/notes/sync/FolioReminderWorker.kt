package app.folio.notes.sync

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import app.folio.notes.FolioApplication
import app.folio.notes.MainActivity
import app.folio.notes.R
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.util.concurrent.TimeUnit

class FolioReminderWorker(
    appContext: Context,
    params: WorkerParameters,
) : CoroutineWorker(appContext, params) {

    override suspend fun doWork(): Result = withContext(Dispatchers.IO) {
        val app = applicationContext as? FolioApplication ?: return@withContext Result.failure()
        val engine = app.engine ?: return@withContext Result.failure()
        val due = runCatching { engine.listReminders().filter { it.isDue } }.getOrDefault(emptyList())
        if (due.isEmpty()) {
            return@withContext Result.success()
        }
        ensureChannel(applicationContext)
        val hasPerm = Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
            ContextCompat.checkSelfPermission(applicationContext, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
        if (!hasPerm) {
            return@withContext Result.success()
        }
        val nm = NotificationManagerCompat.from(applicationContext)
        due.take(5).forEach { rem ->
            val launchIntent = Intent(applicationContext, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
                rem.targetPath?.let { putExtra(EXTRA_REMINDER_PATH, it) }
                rem.journalDate?.let { putExtra(EXTRA_REMINDER_JOURNAL_DATE, it) }
            }
            val pending = PendingIntent.getActivity(
                applicationContext,
                rem.id.hashCode(),
                launchIntent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            val notif = NotificationCompat.Builder(applicationContext, CHANNEL_ID)
                .setSmallIcon(R.mipmap.ic_launcher)
                .setContentTitle(rem.title)
                .setContentText("Reminder due (${rem.dueAtIso})")
                .setPriority(NotificationCompat.PRIORITY_DEFAULT)
                .setAutoCancel(true)
                .setContentIntent(pending)
                .build()
            nm.notify(rem.id.hashCode(), notif)
        }
        Result.success()
    }

    companion object {
        const val CHANNEL_ID = "folio_reminders"
        const val EXTRA_REMINDER_PATH = "folio_reminder_path"
        const val EXTRA_REMINDER_JOURNAL_DATE = "folio_reminder_journal_date"
        private const val PERIODIC_WORK_NAME = "folio_reminders_periodic"
        private const val NOW_WORK_NAME = "folio_reminders_immediate"

        fun ensureChannel(context: Context) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                val mgr = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
                val existing = mgr.getNotificationChannel(CHANNEL_ID)
                if (existing == null) {
                    val channel = NotificationChannel(
                        CHANNEL_ID,
                        "FOLIO Reminders",
                        NotificationManager.IMPORTANCE_DEFAULT,
                    ).apply {
                        description = "Daily journal habit and scheduled note reminders"
                    }
                    mgr.createNotificationChannel(channel)
                }
            }
        }

        fun scheduleChecks(context: Context) {
            val wm = WorkManager.getInstance(context.applicationContext)
            val periodic = PeriodicWorkRequestBuilder<FolioReminderWorker>(15, TimeUnit.MINUTES).build()
            wm.enqueueUniquePeriodicWork(
                PERIODIC_WORK_NAME,
                ExistingPeriodicWorkPolicy.KEEP,
                periodic,
            )
            val immediate = OneTimeWorkRequestBuilder<FolioReminderWorker>().build()
            wm.enqueueUniqueWork(NOW_WORK_NAME, ExistingWorkPolicy.REPLACE, immediate)
        }
    }
}
