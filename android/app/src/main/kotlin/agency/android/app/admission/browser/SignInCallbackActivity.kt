package agency.android.app.admission.browser

import agency.android.app.AgencyApplication
import agency.android.app.MainActivity
import android.app.Activity
import android.content.Intent
import android.os.Bundle

/** Never persist or log the Intent: its fragment contains a short-lived sign-in code. */
class SignInCallbackActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (savedInstanceState == null && intent.action == Intent.ACTION_VIEW &&
            (application as AgencyApplication).admission.acceptCallback(intent)) {
            startActivity(Intent(this, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP))
        }
        finish()
    }
}
