package org.intralink.android

import android.app.Activity
import android.app.Instrumentation
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.EditText
import android.widget.TextView
import com.google.zxing.BarcodeFormat
import com.google.zxing.qrcode.QRCodeWriter
import java.io.File
import java.nio.file.Files
import java.security.SecureRandom
import org.json.JSONObject

/** Real role-specific pairing widgets and bounded QR decoding, no user vault,
 * clipboard changes, network, camera or pairing approval. */
internal object ConnectionUxFixture {
    fun run(instrumentation: Instrumentation) {
        val result = Bundle()
        val context = instrumentation.targetContext
        var activity: Activity? = null
        var directory: File? = null
        var code = Activity.RESULT_CANCELED
        val secret = ByteArray(32).also(SecureRandom()::nextBytes)
        try {
            val temp = Files.createTempDirectory(context.cacheDir.toPath(), "connection-ux-").toFile()
            directory = temp
            val basePath = File(temp, "base.vault").absolutePath
            val clientPath = File(temp, "client.vault").absolutePath
            fun profile(path: String, role: Int, name: String): String {
                val response = JSONObject(NativeBridge.createProfile(path, role, name, secret.copyOf()))
                check(response.optBoolean("ok"))
                return response.getString("public_id")
            }
            val baseId = profile(basePath, 0, "QR BASE")
            val clientId = profile(clientPath, 1, "QR CLIENT")
            val originalBase = File(basePath).readBytes()
            val originalClient = File(clientPath).readBytes()
            fun <T> main(block: () -> T): T {
                var outcome: Result<T>? = null
                instrumentation.runOnMainSync { outcome = runCatching(block) }
                return checkNotNull(outcome).getOrThrow()
            }
            fun views(view: View): Sequence<View> = sequence {
                yield(view)
                if (view is ViewGroup) for (i in 0 until view.childCount)
                    yieldAll(views(view.getChildAt(i)))
            }
            fun shown(): List<View> = views(checkNotNull(activity).window.decorView)
                .filter { it.isShown }.toList()
            fun find(id: Int): View? = shown().firstOrNull {
                it is TextView && (it.text.toString() == context.getString(id) ||
                    (it is EditText && it.hint?.toString() == context.getString(id)))
            }
            fun click(id: Int) {
                main { check(requireNotNull(find(id)).performClick()) }
                instrumentation.waitForIdleSync()
            }
            fun launch(role: String, id: String): Activity =
                instrumentation.startActivitySync(Intent(context, SignedPairingActivity::class.java)
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                    .putExtra(SignedPairingActivity.ROLE, role)
                    .putExtra(SignedPairingActivity.IDENTITY, id))
            fun qrBitmap(value: String): Bitmap {
                val matrix = QRCodeWriter().encode(value, BarcodeFormat.QR_CODE, 400, 400)
                val pixels = IntArray(400 * 400) { index ->
                    if (matrix.get(index % 400, index / 400)) Color.BLACK else Color.WHITE
                }
                return Bitmap.createBitmap(pixels, 400, 400, Bitmap.Config.ARGB_8888)
            }

            activity = launch("BASE", baseId)
            main {
                check(find(R.string.show_base_qr) != null && find(R.string.signed_accept) != null)
                check(find(R.string.signed_create_native) == null)
                check((checkNotNull(activity).window.attributes.flags and
                    WindowManager.LayoutParams.FLAG_SECURE) != 0)
            }
            click(R.string.show_base_qr)
            val imported = main {
                val qr = shown().filterIsInstance<SignedQrView>().single()
                check(qr.contentDescription == context.getString(R.string.base_qr_accessibility))
                check(find(R.string.copy_base_card) != null && find(R.string.signed_accept) != null)
                val image = Bitmap.createBitmap(512, 512, Bitmap.Config.ARGB_8888)
                try {
                    qr.layout(0, 0, 512, 512)
                    qr.draw(Canvas(image))
                    check(image.getPixel(0, 0) == Color.WHITE)
                    check(runCatching { SignedQrImport.decode(image) }.isFailure)
                    val identity = SignedQrImport.decode(image, SignedQrImport.Kind.BASE_CARD)
                    val encoded = java.io.ByteArrayOutputStream()
                    check(image.compress(Bitmap.CompressFormat.PNG, 100, encoded))
                    check(SignedQrImport.decodeBytes(encoded.toByteArray(),
                        kind = SignedQrImport.Kind.BASE_CARD) == identity)
                    identity
                } finally { image.recycle() }
            }
            check(imported == baseId)
            main { checkNotNull(activity).finish() }
            instrumentation.waitForIdleSync()

            for (payload in listOf(
                ConnectionCard(clientId, "192.168.10.2", 45100).encode(),
                "ILC1:BASE:invalid",
                "IL2I.test"
            )) {
                val image = qrBitmap(payload)
                try {
                    check(runCatching {
                        SignedQrImport.decode(image, SignedQrImport.Kind.BASE_CARD)
                    }.isFailure)
                } finally { image.recycle() }
            }
            activity = launch("CLIENT", clientId)
            main {
                check(find(R.string.show_base_qr) == null && find(R.string.signed_accept) == null)
                check(find(R.string.signed_create_native) != null && find(R.string.signed_create) != null)
            }
            click(R.string.signed_create_native)
            main {
                check(find(R.string.import_base_qr) != null && find(R.string.paste_card) != null)
                check(find(R.string.local_ip) == null && find(R.string.port) == null)
                (requireNotNull(find(R.string.peer_identity)) as EditText).setText(imported)
            }
            click(R.string.review_pair)
            main {
                check(find(R.string.signed_verify) != null)
                check(!requireNotNull(find(R.string.apply)).isEnabled)
                val visible = shown().filterIsInstance<TextView>().map { it.text.toString() }
                check(baseId in visible && clientId in visible)
            }
            click(R.string.cancel)
            click(R.string.signed_create)
            main {
                check(find(R.string.local_ip) != null && find(R.string.port) != null)
                check(find(R.string.import_base_qr) != null)
            }
            check(File(basePath).readBytes().contentEquals(originalBase))
            check(File(clientPath).readBytes().contentEquals(originalClient))
            // Complete the exact signed v2 exchange using the imported ID
            // and two isolated real Rust vaults, never the Activity's vault.
            fun ok(value: String): JSONObject = JSONObject(value).also { check(it.optBoolean("ok")) }
            fun qrCode(enrollment: JSONObject): String = main {
                val qr = SignedQrView(context)
                qr.setCode(enrollment.getInt("qr_width"), enrollment.getString("qr_modules"))
                qr.layout(0, 0, 512, 512)
                val image = Bitmap.createBitmap(512, 512, Bitmap.Config.ARGB_8888)
                try {
                    qr.draw(Canvas(image))
                    SignedQrImport.decode(image)
                } finally { image.recycle() }
            }
            val issue = JSONObject().put("stage", "issue_native").put("local_id", clientId)
                .put("controller_id", imported).toString()
            val issued = ok(NativeBridge.commitEnrollment(clientPath, issue, secret.copyOf()))
            check(issued.getInt("peer_count") == 0)
            val offer = qrCode(issued.getJSONObject("enrollment"))
            check(offer.startsWith("IL2I.") && offer == issued.getJSONObject("enrollment").getString("code"))
            val accept = JSONObject().put("stage", "accept").put("local_id", baseId)
                .put("name", "client").put("code", offer).toString()
            val accepted = ok(NativeBridge.commitEnrollment(basePath, accept, secret.copyOf()))
            val outbound = accepted.getJSONArray("peers").getJSONObject(0)
            check(outbound.getString("identity") == clientId)
            val route = outbound.getJSONObject("route")
            check(route.length() == 1 && route.getString("kind") == "native_peer")
            val reply = qrCode(accepted.getJSONObject("enrollment"))
            check(reply.startsWith("IL2A.") && reply == accepted.getJSONObject("enrollment").getString("code"))
            val confirm = JSONObject().put("stage", "confirm").put("local_id", clientId)
                .put("name", "base").put("code", reply).toString()
            val confirmed = ok(NativeBridge.commitEnrollment(clientPath, confirm, secret.copyOf()))
            check(confirmed.getInt("peer_count") == 1)
            check(confirmed.getJSONArray("peers").getJSONObject(0).getString("identity") == baseId)
            check(!JSONObject(NativeBridge.commitEnrollment(basePath, accept, secret.copyOf())).optBoolean("ok"))
            check(!JSONObject(NativeBridge.commitEnrollment(clientPath, confirm, secret.copyOf())).optBoolean("ok"))

            result.putString("stream", "\nCONNECTION_UX_PASSED base_qr_roundtrip=true role_specific=true wrong_kind_rejected=true native_no_address=true lan_available=true review_read_only=true signed_v2_exchange=true replay_rejected=true\n")
            code = Activity.RESULT_OK
        } catch (error: Exception) {
            result.putString("stream", "\nCONNECTION_UX_FAILED: " + error.javaClass.simpleName + ": " + error.message + "\n")
        } finally {
            secret.fill(0)
            activity?.let { screen -> instrumentation.runOnMainSync { screen.finish() } }
            instrumentation.waitForIdleSync()
            directory?.deleteRecursively()
        }
        instrumentation.finish(code, result)
    }
}
