import java.io.FileOutputStream;
import java.nio.charset.StandardCharsets;
import java.security.SecureRandom;
import javax.crypto.Cipher;
import javax.crypto.SecretKeyFactory;
import javax.crypto.spec.GCMParameterSpec;
import javax.crypto.spec.PBEKeySpec;
import javax.crypto.spec.SecretKeySpec;

/**
 * Erzeugt eine Sicherungsdatei im Format der Android-App (SettingsBackup.kt), unabhängig von Rust.
 * Aufruf: java MakeSample.java PASSWORT KLARTEXT AUSGABEDATEI
 * Aufbau: "MURMEL1" + Salz (16) + IV (12) + AES-256-GCM (Daten + 16-Byte-Tag), "MURMEL1" als AAD,
 * Schlüssel per PBKDF2-HMAC-SHA256 mit 200 000 Runden.
 */
public class MakeSample {
  public static void main(String[] args) throws Exception {
    byte[] magic = "MURMEL1".getBytes(StandardCharsets.UTF_8);
    SecureRandom random = new SecureRandom();
    byte[] salt = new byte[16];
    byte[] iv = new byte[12];
    random.nextBytes(salt);
    random.nextBytes(iv);
    PBEKeySpec spec = new PBEKeySpec(args[0].toCharArray(), salt, 200_000, 256);
    byte[] key = SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256").generateSecret(spec).getEncoded();
    Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
    cipher.init(Cipher.ENCRYPT_MODE, new SecretKeySpec(key, "AES"), new GCMParameterSpec(128, iv));
    cipher.updateAAD(magic);
    byte[] data = cipher.doFinal(args[1].getBytes(StandardCharsets.UTF_8));
    try (FileOutputStream out = new FileOutputStream(args[2])) {
      out.write(magic);
      out.write(salt);
      out.write(iv);
      out.write(data);
    }
  }
}
