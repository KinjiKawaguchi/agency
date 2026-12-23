package agency.android.app

import agency.android.app.desk.HostScreen
import agency.android.inbox.InboxTheme
import android.Manifest
import agency.android.app.notices.launchedNoticeTarget
import agency.android.app.notices.noticeTarget
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    private val askForNotifications = registerForActivityResult(ActivityResultContracts.RequestPermission()) {}

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val model = (application as AgencyApplication).hostModel
        // A tap on a notice starts the activity with its target; one that is started again by turning the screen carries the same intent, and is not a tap again.
        intent.launchedNoticeTarget(isRestored = savedInstanceState != null)?.let(model::noticeTapped)
        model.opened()
        lifecycleScope.launch { model.state.map { it.address != null }.distinctUntilChanged().collect { if (it) askOnce() } }
        setContent { InboxTheme { HostScreen(model) } }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        intent.noticeTarget()?.let((application as AgencyApplication).hostModel::noticeTapped)
    }

    /** The system's own prompt, once, after the first sign-in: the notices of a closed app need it, and a person who says no is not asked again. */
    private fun askOnce() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return
        val asked = getSharedPreferences("notices", MODE_PRIVATE)
        if (asked.getBoolean("permission-asked", false) || checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED) return
        asked.edit().putBoolean("permission-asked", true).apply()
        askForNotifications.launch(Manifest.permission.POST_NOTIFICATIONS)
    }
}
