package dev.erosion.host;

import static dev.erosion.host.ErosionActivity.obj;

import android.app.Activity;
import android.app.KeyguardManager;
import android.content.*;
import android.hardware.biometrics.BiometricManager;
import android.hardware.biometrics.BiometricPrompt;
import android.media.AudioAttributes;
import android.os.Build;
import android.os.CancellationSignal;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.provider.Settings;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;
import android.view.HapticFeedbackConstants;
import java.nio.charset.StandardCharsets;
import java.security.*;
import javax.crypto.*;
import javax.crypto.spec.*;
import org.json.*;

final class DeviceUtilities {
  private final ErosionActivity host;
  private final Context context;
  private CancellationSignal signal;
  // Android 9 returns screen-lock confirmation through onActivityResult.
  private static final int CONFIRM_CREDENTIAL = 203;
  private boolean confirmingCredential;
  private long pending, owner;
  DeviceUtilities(ErosionActivity host) {
    this.host = host;
    context = host.getApplicationContext();
  }
  void close() {
    cancel(pending);
  }
  void cancel(long id) {
    if (confirmingCredential && pending == id) {
      host.finishActivity(CONFIRM_CREDENTIAL);
      pending = -1;
      host.capabilityResult(owner, id, obj("status", "canceled"));
      return;
    }
    if (signal != null && pending == id) {
      signal.cancel();
      signal = null;
      host.capabilityResult(owner, id, obj("status", "canceled"));
    }
  }
  static String feature(String op) {
    if (op.startsWith("secret_"))
      return "secure";
    if (op.startsWith("clipboard_"))
      return "clipboard";
    if (op.equals("authenticate") || op.equals("verify_device_owner"))
      return "biometrics";
    return op;
  }
  private static String encode(byte[] bytes) {
    return Base64.encodeToString(bytes, Base64.NO_WRAP);
  }
  private static byte[] decode(String value) {
    return Base64.decode(value, Base64.DEFAULT);
  }
  private static final OAEPParameterSpec OAEP = new OAEPParameterSpec(
      "SHA-256", "MGF1", java.security.spec.MGF1ParameterSpec.SHA1, PSource.PSpecified.DEFAULT);

  // Only the private key needs authentication. Encryption can use the public key without a prompt.
  private KeyStore keys(boolean protect, boolean create)
      throws GeneralSecurityException, java.io.IOException {
    String alias = "mrust.wrap." + protect;
    KeyStore store = KeyStore.getInstance("AndroidKeyStore");
    store.load(null);
    if (create && !store.containsAlias(alias)) {
      KeyPairGenerator generator = KeyPairGenerator.getInstance("RSA", "AndroidKeyStore");
      KeyGenParameterSpec.Builder spec =
          new KeyGenParameterSpec
              .Builder(alias, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
              .setKeySize(2048)
              .setDigests(KeyProperties.DIGEST_SHA256, KeyProperties.DIGEST_SHA1)
              .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_RSA_OAEP)
              .setUserAuthenticationRequired(protect);
      generator.initialize(spec.build());
      generator.generateKeyPair();
    }
    return store;
  }

  private JSONObject decrypt(JSONObject record, Cipher wrapper) throws Exception {
    byte[] raw = wrapper.doFinal(decode(record.getString("key")));
    try {
      Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
      cipher.init(Cipher.DECRYPT_MODE, new SecretKeySpec(raw, "AES"),
          new GCMParameterSpec(128, decode(record.getString("iv"))));
      return obj("status", "text", "value",
          new String(cipher.doFinal(decode(record.getString("data"))), StandardCharsets.UTF_8));
    } finally {
      java.util.Arrays.fill(raw, (byte) 0);
    }
  }
  void start(long route, long id, JSONObject req) {
    if (signal != null || confirmingCredential) {
      host.capabilityResult(route, id, obj("status", "busy"));
      return;
    }
    JSONObject result = obj("status", "completed");
    try {
      String op = req.getString("op");
      String key = req.optString("key");
      SharedPreferences secrets =
          context.getSharedPreferences("mrust-secrets", Context.MODE_PRIVATE);
      android.content.ClipboardManager clipboard =
          context.getSystemService(android.content.ClipboardManager.class);
      switch (op) {
        case "clipboard_read":
          ClipData clip = clipboard.getPrimaryClip();
          CharSequence value =
              clip == null || clip.getItemCount() == 0 ? null : clip.getItemAt(0).getText();
          result = obj("status", "text", "value", value == null ? "" : value.toString());
          break;
        case "clipboard_write":
          clipboard.setPrimaryClip(ClipData.newPlainText("", req.getString("text")));
          break;
        case "haptic":
          if ("firm".equals(req.optString("feedback"))) {
            Vibrator vibrator = context.getSystemService(Vibrator.class);
            if (vibrator == null || !vibrator.hasVibrator() ||
                Settings.System.getInt(context.getContentResolver(), Settings.System.HAPTIC_FEEDBACK_ENABLED, 1) == 0) {
              result = obj("status", "unavailable");
            } else {
              VibrationEffect tap = Build.VERSION.SDK_INT >= 29
                  ? VibrationEffect.createPredefined(VibrationEffect.EFFECT_HEAVY_CLICK)
                  : VibrationEffect.createOneShot(28, 175);
              vibrator.vibrate(tap, new AudioAttributes.Builder()
                  .setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
                  .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build());
            }
            break;
          }
          int kind = HapticFeedbackConstants.CLOCK_TICK;
          if (android.os.Build.VERSION.SDK_INT >= 30) {
            if ("success".equals(req.optString("feedback")))
              kind = HapticFeedbackConstants.CONFIRM;
            if ("warning".equals(req.optString("feedback")))
              kind = HapticFeedbackConstants.REJECT;
          }
          host.getWindow().getDecorView().performHapticFeedback(kind);
          break;
        case "secret_delete":
          if (!secrets.edit().remove(key).commit())
            throw new java.io.IOException();
          break;
        case "secret_set":
          boolean protect = req.getBoolean("protected");
          if (protect && android.os.Build.VERSION.SDK_INT >= 29
              && host.getSystemService(android.hardware.biometrics.BiometricManager.class).canAuthenticate()
                  != android.hardware.biometrics.BiometricManager.BIOMETRIC_SUCCESS) {
            result = obj("status", "unavailable");
            break;
          }
          KeyStore store = keys(protect, true);
          Cipher wrapper = Cipher.getInstance("RSA/ECB/OAEPWithSHA-256AndMGF1Padding");
          wrapper.init(Cipher.ENCRYPT_MODE,
              store.getCertificate("mrust.wrap." + protect).getPublicKey(), OAEP);
          KeyGenerator gen = KeyGenerator.getInstance("AES");
          gen.init(256);
          SecretKey aes = gen.generateKey();
          Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
          cipher.init(Cipher.ENCRYPT_MODE, aes);
          JSONObject record =
              obj("locked", protect, "key", encode(wrapper.doFinal(aes.getEncoded())), "data",
                  encode(cipher.doFinal(req.getString("value").getBytes(StandardCharsets.UTF_8))),
                  "iv", encode(cipher.getIV()));
          if (!secrets.edit().putString(key, record.toString()).commit())
            throw new java.io.IOException();
          break;
        case "secret_get":
          String data = secrets.getString(key, null);
          if (data == null) {
            result = obj("status", "unavailable");
            break;
          }
          JSONObject saved = new JSONObject(data);
          boolean locked = saved.getBoolean("locked");
          Cipher unwrap = Cipher.getInstance("RSA/ECB/OAEPWithSHA-256AndMGF1Padding");
          unwrap.init(
              Cipher.DECRYPT_MODE, keys(locked, false).getKey("mrust.wrap." + locked, null), OAEP);
          if (locked) {
            authenticate(route, id, unwrap, saved, false);
            return;
          }
          result = decrypt(saved, unwrap);
          break;
        case "authenticate":
          authenticate(route, id, null, null, false);
          return;
        case "verify_device_owner":
          KeyguardManager keyguard = context.getSystemService(KeyguardManager.class);
          if (keyguard == null || !keyguard.isDeviceSecure()) {
            result = obj("status", "setup_required");
            break;
          }
          if (Build.VERSION.SDK_INT >= 29) {
            authenticate(route, id, null, null, true);
          } else {
            Intent confirm = keyguard.createConfirmDeviceCredentialIntent("Verify identity", "Use your screen lock");
            if (confirm == null) { result = obj("status", "unavailable"); break; }
            host.startActivityForResult(confirm, CONFIRM_CREDENTIAL);
            owner = route;
            pending = id;
            confirmingCredential = true;
          }
          return;
        default:
          result = obj("status", "unavailable");
      }
    } catch (Exception e) {
      if (pending == id && signal != null) { signal.cancel(); signal = null; }
      android.util.Log.w(
          "DeviceUtilities", req.optString("op") + " failed: " + e.getClass().getSimpleName());
      result = obj("status", "failed");
    }
    host.capabilityResult(route, id, result);
  }
  boolean activityResult(int code, int result) {
    if (code != CONFIRM_CREDENTIAL) return false;
    boolean deliver = confirmingCredential && pending >= 0;
    confirmingCredential = false;
    if (deliver)
      host.capabilityResult(owner, pending, obj("status", result == Activity.RESULT_OK ? "completed" : "canceled"));
    return true;
  }
  private void authenticate(long route, long id, Cipher cipher, JSONObject record, boolean allowScreenLock) {
    CancellationSignal token = new CancellationSignal();
    signal = token;
    owner = route;
    pending = id;
    BiometricPrompt.Builder builder = new BiometricPrompt.Builder(host)
        .setTitle(allowScreenLock ? "Verify identity" : "Authenticate");
    if (allowScreenLock && Build.VERSION.SDK_INT >= 30) {
      builder.setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG |
          BiometricManager.Authenticators.DEVICE_CREDENTIAL);
    } else if (allowScreenLock && Build.VERSION.SDK_INT == 29) {
      builder.setDeviceCredentialAllowed(true);
    } else {
      builder.setNegativeButton("Cancel", host.getMainExecutor(), (dialog, which) -> cancel(id));
    }
    BiometricPrompt prompt = builder.build();
    BiometricPrompt.AuthenticationCallback callback = new BiometricPrompt.AuthenticationCallback() {
      public void onAuthenticationError(int code, CharSequence message) {
        if (signal != token)
          return;
        signal = null;
        String status = code == 5 || code == 10 || code == 13 ? "canceled"
            : code == 11 || code == 12 || code == 1           ? "unavailable"
                                                              : "denied";
        host.capabilityResult(route, id, obj("status", status));
      }
      public void onAuthenticationSucceeded(BiometricPrompt.AuthenticationResult auth) {
        if (signal != token)
          return;
        signal = null;
        try {
          host.capabilityResult(route, id,
              cipher == null ? obj("status", "completed")
                             : decrypt(record, auth.getCryptoObject().getCipher()));
        } catch (Exception e) {
          host.capabilityResult(route, id, obj("status", "failed"));
        }
      }
    };
    if (cipher == null)
      prompt.authenticate(token, host.getMainExecutor(), callback);
    else
      prompt.authenticate(
          new BiometricPrompt.CryptoObject(cipher), token, host.getMainExecutor(), callback);
  }
}
