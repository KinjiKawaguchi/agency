package agency.android.app

import agency.android.app.admission.DevelopmentAdmission
import agency.android.app.desk.HostModel
import agency.android.app.desk.HostScreen
import agency.android.app.enrollment.Enrollment
import agency.android.app.enrollment.androidDeviceKeys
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
                HostModel(DevelopmentAdmission(AppRelease(BuildConfig.VERSION_NAME, BuildConfig.VERSION_CODE.toString())),
                    Enrollment(androidDeviceKeys(applicationContext)))
            }
        }
        val model = ViewModelProvider(this, factory)[HostModel::class.java]
        setContent { InboxTheme { HostScreen(model) } }
    }
}
