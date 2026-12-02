package agency.android.app

import agency.android.app.admission.buildAdmission
import agency.android.app.desk.HostModel
import agency.android.app.desk.HostScreen
import agency.android.app.enrollment.Enrollment
import agency.android.app.enrollment.androidDeviceKeys
import agency.android.app.decisions.*
import agency.android.app.signing.*
import agency.android.client.node.AppRelease
import agency.android.inbox.InboxTheme
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val factory = viewModelFactory {
            initializer {
                val context = applicationContext
                val keys = androidDeviceKeys(context)
                val preferences = context.getSharedPreferences("decision-preferences", MODE_PRIVATE)
                val decisions = HostDecisionFactory(androidDecisionStore(context), keys, androidSigningKeys(context),
                    AndroidDecisionAuthentication(context), { preferences.getBoolean("confirm-before", true) },
                    { preferences.edit().putBoolean("confirm-before", it).apply() })
                HostModel(buildAdmission(AppRelease(BuildConfig.VERSION_NAME, BuildConfig.VERSION_CODE.toString())),
                    Enrollment(keys), decisions = decisions)
            }
        }
        val model = ViewModelProvider(this, factory)[HostModel::class.java]
        setContent { InboxTheme { HostScreen(model) } }
    }
}
