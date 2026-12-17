@file:Suppress("DEPRECATION")

package app.coxinha.recorder

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.hardware.Camera
import android.os.Bundle
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.WindowManager
import android.widget.Toast
import com.google.zxing.BinaryBitmap
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.common.HybridBinarizer
import com.google.zxing.qrcode.QRCodeReader
import java.util.concurrent.Executors

// A short, local-only camera session. Never send frames or pairing text to other apps.
class ScanActivity : Activity(), SurfaceHolder.Callback {
    private lateinit var view: SurfaceView
    private val decoder = Executors.newSingleThreadExecutor()
    private var camera: Camera? = null
    private var resumed = false

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        view = SurfaceView(this)
        view.holder.addCallback(this)
        setContentView(view)
        if (!allowed()) requestPermissions(arrayOf(Manifest.permission.CAMERA), 1)
    }

    private fun allowed() = checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED

    override fun onRequestPermissionsResult(request: Int, permissions: Array<out String>, results: IntArray) {
        super.onRequestPermissionsResult(request, permissions, results)
        if (allowed()) start() else unavailable()
    }

    override fun onResume() {
        super.onResume()
        resumed = true
        start()
    }

    override fun onPause() {
        resumed = false
        release()
        super.onPause()
    }

    override fun onDestroy() {
        decoder.shutdownNow()
        super.onDestroy()
    }

    private fun release() {
        camera?.release()
        camera = null
    }

    override fun surfaceCreated(holder: SurfaceHolder) = start()
    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {}
    override fun surfaceDestroyed(holder: SurfaceHolder) = release()

    private fun unavailable() {
        Toast.makeText(this, R.string.camera_error, Toast.LENGTH_LONG).show()
        finish()
    }

    private fun start() {
        if (!resumed || !allowed() || camera != null || !view.holder.surface.isValid) return
        runCatching {
            val device = Camera.open()
            camera = device
            device.setPreviewDisplay(view.holder)
            val info = Camera.CameraInfo()
            Camera.getCameraInfo(0, info)
            device.setDisplayOrientation((info.orientation - windowManager.defaultDisplay.rotation * 90 + 360) % 360)
            val params = device.parameters
            if (Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE in params.supportedFocusModes.orEmpty()) {
                params.focusMode = Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE
                device.parameters = params
            }
            device.startPreview()
            next(device)
        }.onFailure { unavailable() }
    }

    private fun next(device: Camera) {
        val size = device.parameters.previewSize
        device.setOneShotPreviewCallback { data, _ ->
            if (camera !== device) return@setOneShotPreviewCallback
            decoder.execute {
                val text = runCatching {
                    val source = PlanarYUVLuminanceSource(data, size.width, size.height,
                        0, 0, size.width, size.height, false)
                    QRCodeReader().decode(BinaryBitmap(HybridBinarizer(source))).text.also { parsePairing(it) }
                }.getOrNull()
                runOnUiThread {
                    if (camera !== device || isFinishing) return@runOnUiThread
                    if (text != null) {
                        setResult(RESULT_OK, Intent().putExtra("code", text))
                        finish()
                    } else view.postDelayed({ if (camera === device) next(device) }, 120)
                }
            }
        }
    }
}
