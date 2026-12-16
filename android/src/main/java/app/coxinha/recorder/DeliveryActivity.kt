package app.coxinha.recorder

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.SystemClock
import android.view.View
import android.view.WindowManager
import android.widget.*
import org.json.JSONObject
import java.util.UUID
import kotlin.concurrent.thread

class DeliveryActivity : Activity() {
    private val delivery by lazy { Delivery(this) }
    private lateinit var action: Button
    private lateinit var pairing: EditText
    private lateinit var message: TextView
    private lateinit var automatic: CheckBox
    private lateinit var mobile: CheckBox
    private var worker: Thread? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        setContentView(R.layout.delivery)
        action = findViewById(R.id.connect)
        pairing = findViewById(R.id.pairing)
        message = findViewById(R.id.message)
        automatic = findViewById(R.id.automatic)
        mobile = findViewById(R.id.mobile)
        automatic.isChecked = delivery.automatic
        mobile.isChecked = delivery.mobile
        if (delivery.enabled) {
            pairing.visibility = View.GONE
            findViewById<View>(R.id.instructions).visibility = View.GONE
            action.setText(R.string.disconnect)
            action.setOnClickListener {
                delivery.disconnect()
                finish()
            }
            automatic.setOnCheckedChangeListener { _, checked ->
                delivery.prefs.edit().putBoolean("automatic", checked).apply()
            }
            mobile.setOnCheckedChangeListener { _, checked ->
                delivery.prefs.edit().putBoolean("mobile", checked).apply()
                delivery.schedule(force = true)
            }
        } else ready()
        findViewById<Button>(R.id.done).setOnClickListener { finish() }
    }

    private fun ready() {
        action.isEnabled = true
        action.setText(R.string.connect)
        action.setOnClickListener {
            val code = pairing.text.toString().trim()
            action.isEnabled = false
            message.setText(R.string.connecting)
            worker = thread {
                runCatching { authorize(code) }.onFailure {
                    runOnUiThread {
                        if (!isFinishing && !isDestroyed) {
                            message.setText(R.string.auth_failed)
                            ready()
                        }
                    }
                }
            }
        }
    }

    private fun authorize(code: String) {
        val parts = code.split('.')
        require(parts.size == 4 && parts.first() == "CX1")
        val client = UUID.fromString(parts[1]).toString()
        require(decode(parts[2]).size == 32 && decode(parts[3]).size == 32)
        val drive = OneDrive { !Thread.currentThread().isInterrupted }
        val request = drive.begin(client)
        val userCode = request.getString("user_code")
        val deadline = SystemClock.elapsedRealtime() + request.getLong("expires_in") * 1000
        var interval = request.optLong("interval", 5).coerceAtLeast(5)
        runOnUiThread {
            message.text = getString(R.string.auth_code, userCode)
            action.setText(R.string.open_login)
            action.isEnabled = true
            action.setOnClickListener {
                startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("https://microsoft.com/devicelogin")))
            }
        }
        while (SystemClock.elapsedRealtime() < deadline) {
            Thread.sleep(interval * 1000)
            val result = drive.poll(client, request.getString("device_code"))
            when (result.optString("error")) {
                "authorization_pending" -> continue
                "slow_down" -> { interval += 5; continue }
            }
            drive.open(result.getString("access_token"), parts[2])
            val account = JSONObject().put("client", client).put("folder", parts[2]).put("key", parts[3])
                .put("refresh", result.getString("refresh_token"))
            runOnUiThread {
                if (!isFinishing && !isDestroyed) {
                    runCatching { delivery.connect(account, automatic.isChecked, mobile.isChecked) }
                        .onSuccess { finish() }.onFailure { message.setText(R.string.auth_failed); ready() }
                }
            }
            return
        }
        error("Authorization expired")
    }

    override fun onDestroy() {
        worker?.interrupt()
        super.onDestroy()
    }
}
