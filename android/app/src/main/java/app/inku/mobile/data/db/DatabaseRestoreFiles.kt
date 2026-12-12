package app.inku.mobile.data.db

import java.io.File
import java.nio.file.Files
import java.nio.file.StandardCopyOption.ATOMIC_MOVE
import java.nio.file.StandardCopyOption.REPLACE_EXISTING

internal fun withStagedDatabaseForRestore(source: File, destination: File, restore: (File) -> Unit) {
    val parent = destination.toPath().toAbsolutePath().parent
    Files.createDirectories(parent)
    val staging = Files.createTempDirectory(parent, "inku-restore-").toFile()
    try {
        val candidate = source.copyTo(staging.resolve(destination.name))
        restore(candidate)
    } finally {
        staging.deleteRecursively()
    }
}

/** Both databases must be closed. A remaining journal with data belongs to its original database. */
internal fun replaceClosedDatabaseForRestore(candidate: File, destination: File) {
    for (database in listOf(candidate, destination)) {
        for (suffix in listOf("-wal", "-shm")) {
            val sidecar = File(database.path + suffix).toPath()
            check(Files.notExists(sidecar)) { "Database still has a $suffix file" }
        }
        val journal = File(database.path + "-journal").toPath()
        // SQLite's TRUNCATE journal mode can leave an empty rollback journal.
        if (!Files.notExists(journal)) {
            check(Files.isRegularFile(journal) && Files.size(journal) == 0L) {
                "Database still has a rollback journal"
            }
            Files.delete(journal)
        }
    }
    // Keep the live path intact until the completed replacement can take its place.
    Files.move(candidate.toPath(), destination.toPath(), ATOMIC_MOVE, REPLACE_EXISTING)
}
