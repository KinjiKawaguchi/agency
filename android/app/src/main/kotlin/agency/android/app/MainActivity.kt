package agency.android.app

import agency.android.app.desk.HostScreen
import agency.android.inbox.InboxTheme
import android.Manifest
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
        lifecycleScope.launch { model.state.map { it.address != null }.distinctUntilChanged().collect { if (it) askOnce() } }
        setContent { InboxTheme { HostScreen(model) } }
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
