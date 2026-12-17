package app.coxinha.recorder

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.text.Editable
import android.text.TextWatcher
import android.view.WindowManager
import android.widget.*
import com.google.android.gms.auth.api.identity.Identity
import org.json.JSONObject
import kotlin.concurrent.thread

class DeliveryActivity : Activity() {
    private val delivery by lazy { Delivery(this) }
    private lateinit var action: Button
    private lateinit var scan: Button
    private lateinit var pairing: EditText
    private lateinit var message: TextView
    private lateinit var automatic: CheckBox
    private lateinit var mobile: CheckBox
    private lateinit var user: EditText
    private lateinit var password: EditText
    private var login: MicrosoftLogin? = null
    private var google: Pairing? = null
    private var worker: Thread? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        setContentView(R.layout.delivery)
        action = findViewById(R.id.connect)
        scan = findViewById(R.id.scan)
        pairing = findViewById(R.id.pairing)
        message = findViewById(R.id.message)
        user = findViewById(R.id.user)
        password = findViewById(R.id.password)
        automatic = findViewById(R.id.automatic)
        mobile = findViewById(R.id.mobile)
        automatic.isChecked = delivery.automatic
        mobile.isChecked = delivery.mobile
        scan.show(!delivery.enabled)
        if (delivery.enabled) {
            pairing.show(false)
            findViewById<TextView>(R.id.instructions).setText(delivery.provider)
            action.setText(R.string.disconnect)
            action.setOnClickListener { delivery.disconnect(); finish() }
            automatic.setOnCheckedChangeListener { _, checked ->
                delivery.prefs.edit().putBoolean("automatic", checked).apply()
            }
            mobile.setOnCheckedChangeListener { _, checked ->
                delivery.prefs.edit().putBoolean("mobile", checked).apply()
                delivery.schedule(force = true)
            }
        } else {
            scan.setOnClickListener { startActivityForResult(Intent(this, ScanActivity::class.java), SCAN) }
            pairing.addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
                override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
                override fun afterTextChanged(s: Editable?) {
                    user.text.clear()
                    password.text.clear()
                    showProvider()
                }
            })
            showProvider()
        }
        findViewById<Button>(R.id.done).setOnClickListener { finish() }
    }

    private fun showProvider() {
        login = null
        google = null
        pairing.isEnabled = true
        scan.isEnabled = true
        val pair = runCatching { parsePairing(pairing.text.toString().trim()) }.getOrNull()
        user.show(pair?.provider == DAV)
        password.show(pair?.provider == DAV)
        action.isEnabled = pair != null
        action.setText(when (pair?.provider) {
            GOOGLE -> R.string.connect_google
            DAV -> R.string.connect_dav
            MICROSOFT -> R.string.connect
            else -> R.string.connect_storage
        })
        message.text = when {
            pair == null && pairing.text.isNotBlank() -> getString(R.string.invalid_pair)
            pair?.provider == DAV -> getString(R.string.dav_warning, pair.client)
            else -> ""
        }
        action.setOnClickListener { if (pair != null) start(pair) }
    }

    private fun start(pair: Pairing) {
        pairing.isEnabled = false
        scan.isEnabled = false
        message.setText(R.string.connecting)
        action.setText(R.string.cancel)
        action.setOnClickListener { showProvider() }
        runCatching {
            when (pair.provider) {
                MICROSOFT -> {
                    val request = MicrosoftLogin(this, pair)
                    login = request
                    startActivity(Intent(Intent.ACTION_VIEW, request.url))
                }
                GOOGLE -> {
                    google = pair
                    Identity.getAuthorizationClient(this).authorize(driveAccess())
                        .addOnSuccessListener { result ->
                            if (google !== pair || isFinishing || isDestroyed) return@addOnSuccessListener
                            runCatching {
                                if (result.hasResolution()) startIntentSenderForResult(
                                    checkNotNull(result.pendingIntent).intentSender, CONSENT, null, 0, 0, 0)
                                else finishGoogle(pair, checkNotNull(result.accessToken))
                            }.onFailure { failed() }
                        }.addOnFailureListener { if (google === pair) failed() }
                }
                DAV -> {
                    val name = user.text.toString().trim()
                    val secret = password.text.toString()
                    password.text.clear()
                    check(name.isNotBlank() && ':' !in name && secret.isNotEmpty())
                    verify {
                        WebDav(pair, name, secret).verify()
                        pair.account().put("user", name).put("password", secret)
                    }
                }
            }
        }.onFailure { failed() }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        val request = login ?: return
        val uri = intent.data ?: return
        login = null
        verify { request.complete(uri) }
    }

    @Deprecated("Platform activity result")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode == SCAN) {
            if (resultCode == RESULT_OK) pairing.setText(data?.getStringExtra("code"))
            return
        }
        val pair = google ?: return
        if (requestCode == CONSENT) runCatching {
            check(resultCode == RESULT_OK)
            val result = Identity.getAuthorizationClient(this).getAuthorizationResultFromIntent(data)
            finishGoogle(pair, checkNotNull(result.accessToken))
        }.onFailure { failed() }
    }

    private fun finishGoogle(pair: Pairing, token: String) = verify {
        pair.account().put("email", GoogleDrive(token).verify(pair))
    }

    private fun verify(connect: () -> JSONObject) {
        action.isEnabled = false
        worker = thread {
            val result = runCatching(connect)
            runOnUiThread {
                if (!isFinishing && !isDestroyed) {
                    result.mapCatching { delivery.connect(it, automatic.isChecked, mobile.isChecked) }
                        .onSuccess { finish() }.onFailure { failed() }
                }
            }
        }
    }

    private fun failed() {
        if (isDestroyed || isFinishing) return
        showProvider()
        message.setText(R.string.auth_failed)
    }

    override fun onDestroy() {
        worker?.interrupt()
        super.onDestroy()
    }

    private companion object {
        const val CONSENT = 14
        const val SCAN = 15
    }
}
