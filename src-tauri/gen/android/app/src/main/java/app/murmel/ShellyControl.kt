package app.murmel

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import java.net.Inet4Address
import java.net.NetworkInterface
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.Socket
import java.security.MessageDigest
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.ConcurrentLinkedQueue
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/**
 * Schaltet Shellys der neuen Generation (Gen2 und neuer) im Heimnetz über deren lokale
 * HTTP-Schnittstelle: `GET /rpc/Switch.Set?id=0&on=true`. Die IP wird über mDNS
 * (Dienst `_http._tcp`, Name = Gerätekennung) gefunden und zwischengespeichert. Ohne
 * Cloud, ohne Google. HTTP läuft über einen einfachen Socket, nur im lokalen Netz.
 */
object ShellyControl {
  private val ips = ConcurrentHashMap<String, String>()

  /** Eingestelltes Suchnetz als `a.b.c.d/länge` (von Rust geprüft), leer = nur die Netze des Geräts. */
  @Volatile
  var searchNet: String = ""

  /** Zusatz für Rechnernamen (`<Kennung>.<Zusatz>`), leer = `local`. */
  @Volatile
  var hostSuffix: String = "local"

  /** Rechnername zu einer Kennung: erst mit dem eingestellten Zusatz, dann mit `local`. */
  private fun hostNames(id: String): List<String> {
    val suffix = hostSuffix.trim().trim('.').ifEmpty { "local" }
    return listOf("$id.$suffix", "$id.local").distinct()
  }

  /** Schaltet alle `devices` (Kennung, Passwort) parallel. Liefert die nicht erreichten Kennungen. */
  fun set(context: Context, devices: List<Pair<String, String>>, on: Boolean): List<String> {
    val missing = devices.map { it.first.lowercase() }.filter { !ips.containsKey(it) }.toSet()
    if (missing.isNotEmpty()) discover(context, missing)
    val failed = ConcurrentLinkedQueue<String>()
    val threads = devices.map { (id, password) ->
      Thread {
        if (!switchOne(context, id, password, on)) failed.add(id)
      }.also { it.start() }
    }
    threads.forEach { it.join() }
    return failed.toList()
  }

  private fun switchOne(context: Context, id: String, password: String, on: Boolean): Boolean {
    val key = id.lowercase()
    val cached = ips[key]
    if (cached != null && request(cached, key, password, on)) return true
    // Unbekannt oder IP hat sich geändert: neu suchen und noch einmal versuchen.
    ips.remove(key)
    discover(context, setOf(key))
    val ip = ips[key] ?: return false
    return request(ip, key, password, on)
  }

  // ---- Suche im Netz ----

  private fun discover(context: Context, ids: Set<String>) {
    val nsd = context.getSystemService(Context.NSD_SERVICE) as NsdManager
    val remaining = ConcurrentHashMap.newKeySet<String>().apply { addAll(ids) }
    val latch = CountDownLatch(ids.size)
    val callbacks = ConcurrentLinkedQueue<NsdManager.ServiceInfoCallback>()

    val listener = object : NsdManager.DiscoveryListener {
      override fun onServiceFound(info: NsdServiceInfo) {
        val name = info.serviceName.lowercase()
        if (name !in remaining) return
        val callback = object : NsdManager.ServiceInfoCallback {
          override fun onServiceInfoCallbackRegistrationFailed(errorCode: Int) {}
          override fun onServiceUpdated(serviceInfo: NsdServiceInfo) {
            val address = serviceInfo.hostAddresses.firstOrNull { it is Inet4Address }
              ?: serviceInfo.hostAddresses.firstOrNull()
            if (address?.hostAddress != null && remaining.remove(name)) {
              ips[name] = address.hostAddress!!
              latch.countDown()
            }
          }
          override fun onServiceLost() {}
          override fun onServiceInfoCallbackUnregistered() {}
        }
        callbacks.add(callback)
        runCatching { nsd.registerServiceInfoCallback(info, context.mainExecutor, callback) }
      }
      override fun onServiceLost(info: NsdServiceInfo) {}
      override fun onDiscoveryStarted(serviceType: String) {}
      override fun onDiscoveryStopped(serviceType: String) {}
      override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) {
        while (latch.count > 0) latch.countDown()
      }
      override fun onStopDiscoveryFailed(serviceType: String, errorCode: Int) {}
    }
    val started = runCatching {
      nsd.discoverServices("_http._tcp", NsdManager.PROTOCOL_DNS_SD, listener)
    }.isSuccess
    if (started) {
      latch.await(5, TimeUnit.SECONDS)
      runCatching { nsd.stopServiceDiscovery(listener) }
    }
    callbacks.forEach { runCatching { nsd.unregisterServiceInfoCallback(it) } }
    // Zweiter Weg für alles, was mDNS nicht geliefert hat: der Hostname im Netz.
    for (id in remaining.toList()) {
      val address = hostNames(id).firstNotNullOfOrNull { name ->
        runCatching { InetAddress.getByName(name) }.getOrNull()
      }
      address?.hostAddress?.let { ips[id] = it; remaining.remove(id) }
    }
    // Dritter Weg: jede Adresse der Suchnetze einzeln fragen. mDNS und Namen gehen nicht über
    // Netzgrenzen und nicht durch ein VPN, eine direkte Verbindung schon.
    if (remaining.isNotEmpty()) sweep()
  }

  // ---- Einzelabfrage aller Adressen ----

  /** Die Netze, die abgesucht werden: das eingestellte Suchnetz und das /24-Netz je Schnittstelle. */
  fun searchNetworks(): List<String> {
    val nets = LinkedHashSet<String>()
    if (searchNet.isNotBlank()) nets.add(searchNet.trim())
    runCatching {
      for (iface in NetworkInterface.getNetworkInterfaces()) {
        if (!iface.isUp || iface.isLoopback) continue
        for (address in iface.interfaceAddresses) {
          val ip = address.address as? Inet4Address ?: continue
          if (!ip.isSiteLocalAddress) continue
          val b = ip.address
          nets.add("${b[0].toInt() and 255}.${b[1].toInt() and 255}.${b[2].toInt() and 255}.0/24")
        }
      }
    }
    return nets.take(4)
  }

  /** Alle Geräteadressen eines Netzes `a.b.c.d/länge` (ohne Netz- und Broadcast-Adresse, höchstens /22). */
  private fun hostsOf(net: String): List<String> {
    val (addr, len) = net.split("/").let { it[0] to (it.getOrNull(1)?.toIntOrNull() ?: 24) }
    val parts = addr.split(".").mapNotNull { it.toIntOrNull() }
    if (parts.size != 4) return emptyList()
    val prefix = len.coerceIn(22, 30)
    val ip = (parts[0].toLong() shl 24) or (parts[1].toLong() shl 16) or (parts[2].toLong() shl 8) or parts[3].toLong()
    val mask = (0xFFFFFFFFL shl (32 - prefix)) and 0xFFFFFFFFL
    val base = ip and mask
    val last = base or (mask.inv() and 0xFFFFFFFFL)
    return ((base + 1) until last).map { "${(it shr 24) and 255}.${(it shr 16) and 255}.${(it shr 8) and 255}.${it and 255}" }
  }

  /** Fragt `GET /shelly` an einer Adresse und liefert die Kennung, falls dort ein Shelly antwortet. */
  private fun probe(ip: String): String? = runCatching {
    Socket().use { socket ->
      socket.connect(InetSocketAddress(ip, 80), 500)
      socket.soTimeout = 900
      socket.getOutputStream().write("GET /shelly HTTP/1.1\r\nHost: $ip\r\nConnection: close\r\n\r\n".toByteArray())
      val raw = socket.getInputStream().readBytes().take(16384).toByteArray().toString(Charsets.ISO_8859_1)
      Regex("\"id\"\\s*:\\s*\"([^\"]+)\"").find(raw)?.groupValues?.get(1)?.trim()?.lowercase()?.takeIf { it.isNotEmpty() }
    }
  }.getOrNull()

  /** Sucht alle Shellys in den Suchnetzen und merkt sich ihre Adressen. Liefert Kennung -> IP. */
  private fun sweep(): Map<String, String> {
    val hosts = searchNetworks().flatMap { hostsOf(it) }
    val found = ConcurrentHashMap<String, String>()
    val pool = Executors.newFixedThreadPool(48)
    try {
      hosts.map { ip -> pool.submit { probe(ip)?.let { id -> found[id] = ip } } }.forEach { runCatching { it.get() } }
    } finally {
      pool.shutdownNow()
    }
    found.forEach { (id, ip) -> ips[id] = ip }
    return found
  }

  /** Prüfbericht für den Knopf „Geräte suchen und prüfen“ (Kennung, Name je Gerät). */
  fun check(devices: List<Pair<String, String>>): List<String> {
    val lines = mutableListOf<String>()
    if (devices.isEmpty()) return lines
    val nets = searchNetworks()
    lines.add("Shelly: Einzelabfrage in ${if (nets.isEmpty()) "keinem Netz" else nets.joinToString(", ")}")
    val started = System.currentTimeMillis()
    val found = sweep()
    lines.add("Shelly: Suche in ${System.currentTimeMillis() - started} ms, ${found.size} Gerät(e) gefunden")
    for ((id, name) in devices) {
      val key = id.lowercase()
      val ip = found[key]
      if (ip == null) {
        lines.add("$name: nicht gefunden (Einzelabfrage ohne Antwort)")
        continue
      }
      val t = System.currentTimeMillis()
      val status = runCatching { get(ip, "/shelly", null).first }
      lines.add(
        status.fold(
          { "$name: erreichbar unter $ip (Antwort $it, ${System.currentTimeMillis() - t} ms)" },
          { "$name: $ip nicht erreichbar: ${it.message}" }
        )
      )
    }
    return lines
  }

  // ---- Schalten ----

  private fun request(ip: String, id: String, password: String, on: Boolean): Boolean {
    val path = "/rpc/Switch.Set?id=0&on=$on"
    return runCatching {
      val first = get(ip, path, null)
      when {
        first.first == 200 -> true
        first.first == 401 && password.isNotEmpty() -> {
          val auth = digest(first.second, path, password) ?: return false
          get(ip, path, auth).first == 200
        }
        else -> false
      }
    }.getOrDefault(false)
  }

  /** Eine HTTP-Anfrage per Socket. Liefert Statuscode und den Kopf (Header) der Antwort. */
  private fun get(ip: String, path: String, authorization: String?): Pair<Int, String> {
    Socket().use { socket ->
      socket.connect(InetSocketAddress(ip, 80), 2500)
      socket.soTimeout = 3500
      val request = buildString {
        append("GET $path HTTP/1.1\r\nHost: $ip\r\n")
        if (authorization != null) append("Authorization: $authorization\r\n")
        append("Connection: close\r\n\r\n")
      }
      socket.getOutputStream().write(request.toByteArray())
      val raw = socket.getInputStream().readBytes().toString(Charsets.ISO_8859_1)
      val head = raw.substringBefore("\r\n\r\n")
      val status = head.lineSequence().first().split(" ").getOrNull(1)?.toIntOrNull() ?: 0
      return Pair(status, head)
    }
  }

  private fun sha256(text: String): String =
    MessageDigest.getInstance("SHA-256").digest(text.toByteArray())
      .joinToString("") { "%02x".format(it) }

  /** Digest-Anmeldung (Benutzer `admin`, SHA-256) aus der 401-Antwort des Shelly. */
  private fun digest(head: String, path: String, password: String): String? {
    val line = head.lineSequence().firstOrNull { it.startsWith("WWW-Authenticate", true) } ?: return null
    fun field(name: String) =
      Regex("""$name="?([^",]+)"?""", RegexOption.IGNORE_CASE).find(line)?.groupValues?.get(1)
    val realm = field("realm") ?: return null
    val nonce = field("nonce") ?: return null
    val cnonce = sha256(System.nanoTime().toString()).take(16)
    val nc = "00000001"
    val ha1 = sha256("admin:$realm:$password")
    val ha2 = sha256("GET:$path")
    val response = sha256("$ha1:$nonce:$nc:$cnonce:auth:$ha2")
    return "Digest username=\"admin\", realm=\"$realm\", nonce=\"$nonce\", uri=\"$path\", " +
      "cnonce=\"$cnonce\", nc=$nc, qop=auth, response=\"$response\", algorithm=SHA-256"
  }
}
