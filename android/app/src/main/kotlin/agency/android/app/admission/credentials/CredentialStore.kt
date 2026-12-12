package agency.android.app.admission.credentials

import agency.android.client.node.ID_FORM
import agency.android.client.node.NodeAddress
import android.content.Context
import android.system.Os
import android.system.OsConstants
import java.io.File
import java.io.ByteArrayOutputStream
import java.io.FileOutputStream
import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.NoSuchFileException
import java.nio.file.StandardCopyOption
import java.nio.file.attribute.BasicFileAttributes
import java.security.MessageDigest
import javax.crypto.Cipher
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import kotlinx.serialization.json.*

internal class CredentialUnavailable : Exception("The app cannot use its kept sign-in.")

/** The account comes from a fresh admitted node read, not from decoding the token. */
internal class KeptCredential(val address: NodeAddress, val account: String, val token: String) {
    init {
        require(address.origin.startsWith("https://"))
        require(account.matches(ID_FORM))
        require(token.length in 1..16384 && token.all { it in '!'..'~' })
    }
    override fun toString() = "KeptCredential(redacted)"
}

internal interface CredentialStore {
    fun read(address: NodeAddress): KeptCredential?
    fun write(credential: KeptCredential)
    fun remove(address: NodeAddress)
}

internal interface CredentialKeys {
    fun existing(alias: String): SecretKey?
    fun create(alias: String): SecretKey
    fun remove(alias: String)
}

internal fun androidCredentialStore(context: Context): CredentialStore = FileCredentialStore(
    File(context.noBackupFilesDir, "admission"), AndroidCredentialKeys(),
)

/** Encrypted, authenticated, atomic files; a missing key never silently replaces an existing sign-in. */
internal class FileCredentialStore(
    private val directory: File,
    private val keys: CredentialKeys,
    private val syncFile: (FileOutputStream) -> Unit = { it.fd.sync() },
    private val syncDirectory: (File) -> Unit = ::syncCredentialDirectory,
) : CredentialStore {
    override fun read(address: NodeAddress): KeptCredential? = synchronized(lock) { credentialGuard {
        val file = file(address)
        val attributes = attributes(file) ?: return@credentialGuard null
        require(attributes.isRegularFile && attributes.size() in 30..MAX_BYTES)
        val bytes = readBounded(file)
        require(bytes.size <= MAX_BYTES && bytes[0] == VERSION)
        val key = checkNotNull(keys.existing(alias(address)))
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, bytes.copyOfRange(1, 13)))
        cipher.updateAAD(aad(address))
        val plain = cipher.doFinal(bytes.copyOfRange(13, bytes.size))
        val fields = Json.parseToJsonElement(plain.decodeToString(throwOnInvalidSequence = true)).jsonObject
        require(fields.keys == setOf("origin", "account", "token"))
        val values = fields.mapValues { (_, value) -> value.jsonPrimitive.also { require(it.isString) }.content }
        require(values.getValue("origin") == address.origin)
        KeptCredential(address, values.getValue("account"), values.getValue("token"))
    } }

    override fun write(credential: KeptCredential) = synchronized(lock) { credentialGuard {
        val address = credential.address
        val target = file(address)
        val existing = keys.existing(alias(address))
        require(attributes(target) == null || existing != null)
        val key = existing ?: keys.create(alias(address))
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, key)
        cipher.updateAAD(aad(address))
        require(cipher.iv.size == 12)
        val plain = buildJsonObject {
            put("origin", address.origin); put("account", credential.account); put("token", credential.token)
        }.toString().toByteArray(Charsets.UTF_8)
        val encrypted = byteArrayOf(VERSION) + cipher.iv + cipher.doFinal(plain)
        require(encrypted.size <= MAX_BYTES)
        if (!directory.exists()) { require(directory.mkdirs()); syncDirectory(checkNotNull(directory.parentFile)) }
        val temporary = File.createTempFile("admission-", ".tmp", directory)
        try {
            FileOutputStream(temporary).use { stream -> stream.write(encrypted); syncFile(stream) }
            Files.move(temporary.toPath(), target.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING)
            syncDirectory(directory)
        } finally { temporary.delete() }
    } }

    override fun remove(address: NodeAddress) = synchronized(lock) { credentialGuard {
        // Removing the key prevents a retained ciphertext from becoming usable again.
        val removedKey = runCatching { keys.remove(alias(address)) }.isSuccess
        val removedFile = runCatching {
            Files.deleteIfExists(file(address).toPath())
            if (directory.exists()) syncDirectory(directory)
        }.isSuccess
        require(removedKey && removedFile)
    } }

    private fun readBounded(file: File): ByteArray = file.inputStream().use { input ->
        val output = ByteArrayOutputStream()
        val buffer = ByteArray(8192)
        while (true) {
            val count = input.read(buffer)
            if (count < 0) break
            require(output.size() + count <= MAX_BYTES)
            output.write(buffer, 0, count)
        }
        output.toByteArray()
    }

    private fun file(address: NodeAddress) = File(directory, alias(address) + ".bin")
    private fun aad(address: NodeAddress) = "agency-admission-v1\n${address.origin}".toByteArray(Charsets.UTF_8)

    private fun attributes(file: File): BasicFileAttributes? = try {
        Files.readAttributes(file.toPath(), BasicFileAttributes::class.java, LinkOption.NOFOLLOW_LINKS)
    } catch (_: NoSuchFileException) { null }

    private fun alias(address: NodeAddress): String {
        require(address.origin.startsWith("https://"))
        return "agency.admission." + MessageDigest.getInstance("SHA-256")
            .digest(address.origin.toByteArray(Charsets.UTF_8)).joinToString("") { "%02x".format(it) }
    }

    private companion object {
        val lock = Any()
        const val VERSION: Byte = 1
        const val MAX_BYTES = 64 * 1024L
    }
}

internal inline fun <T> credentialGuard(block: () -> T): T = try { block() }
catch (_: Exception) { throw CredentialUnavailable() }

private fun syncCredentialDirectory(directory: File) {
    val descriptor = Os.open(directory.path, OsConstants.O_RDONLY, 0)
    try { Os.fsync(descriptor) } finally { Os.close(descriptor) }
}
