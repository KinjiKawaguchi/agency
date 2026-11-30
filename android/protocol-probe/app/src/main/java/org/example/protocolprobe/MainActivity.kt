package org.example.protocolprobe

import android.app.Activity
import android.os.Bundle
import android.util.Log
import android.widget.TextView

class MainActivity : Activity() {
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        val result = runProbe()
        Log.i("ProtocolProbe", result)
        setContentView(TextView(this).apply { text = result })
    }
}
