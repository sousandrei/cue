use sqlx::migrate::{MigrateError, Migration, Migrator};
use sqlx::sqlite::SqlitePool;
use sqlx::{AssertSqlSafe, SqlSafeStr};
use std::sync::LazyLock;

static MIGRATOR: LazyLock<Migrator> = LazyLock::new(|| {
    let embedded = sqlx::migrate!("./migrations");
    let migrations = embedded
        .iter()
        .map(|migration| {
            let sql = migration.sql.as_str();
            if sql.contains("\r\n") {
                with_sql(migration, sql.replace("\r\n", "\n"))
            } else {
                migration.clone()
            }
        })
        .collect();
    Migrator::with_migrations(migrations)
});

fn with_sql(migration: &Migration, sql: String) -> Migration {
    // This SQL comes from embedded migrations and differs only in line endings.
    Migration::new(
        migration.version,
        migration.description.clone(),
        migration.migration_type,
        AssertSqlSafe(sql).into_sql_str(),
        migration.no_tx,
    )
}

fn windows_checksum(migration: &Migration) -> Vec<u8> {
    with_sql(migration, migration.sql.as_str().replace('\n', "\r\n"))
        .checksum
        .into_owned()
}

pub(super) async fn run(pool: &SqlitePool) -> Result<(), MigrateError> {
    match MIGRATOR.run(pool).await {
        Err(MigrateError::VersionMismatch(_)) => {
            repair_windows_checksums(pool).await?;
            MIGRATOR.run(pool).await
        }
        result => result,
    }
}

async fn repair_windows_checksums(pool: &SqlitePool) -> Result<(), MigrateError> {
    let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
    let applied = sqlx::query_as::<_, (i64, Vec<u8>)>(
        "SELECT version, checksum FROM _sqlx_migrations WHERE success ORDER BY version",
    )
    .fetch_all(&mut *transaction)
    .await?;

    for (version, checksum) in applied {
        let migration = MIGRATOR
            .iter()
            .find(|migration| migration.version == version)
            .ok_or(MigrateError::VersionMissing(version))?;
        if checksum == migration.checksum.as_ref() {
            continue;
        }

        // These shipped migrations may have been embedded from a CRLF checkout.
        // Only accept the exact alternate checksum, never arbitrary SQL changes.
        if !(1..=5).contains(&version) || checksum != windows_checksum(migration) {
            return Err(MigrateError::VersionMismatch(version));
        }

        sqlx::query("UPDATE _sqlx_migrations SET checksum = ? WHERE version = ?")
            .bind(migration.checksum.as_ref())
            .bind(version)
            .execute(&mut *transaction)
            .await?;
    }

    transaction.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn opens_a_windows_library_and_keeps_its_tracks_and_tags() {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        let legacy = Migrator::with_migrations(
            MIGRATOR
                .iter()
                .filter(|migration| migration.version <= 4)
                .map(|migration| with_sql(migration, migration.sql.as_str().replace('\n', "\r\n")))
                .collect(),
        );
        legacy.run(&pool).await.unwrap();
        sqlx::query(
            "INSERT INTO songs (id, title, artist, filename, tags)
             VALUES ('saved', 'Track', 'Artist', 'track.mp3', 'Drum and Bass')",
        )
        .execute(&pool)
        .await
        .unwrap();

        assert!(matches!(
            MIGRATOR.run(&pool).await,
            Err(MigrateError::VersionMismatch(1))
        ));
        run(&pool).await.unwrap();
        // SQLx can now validate every checksum without the compatibility repair.
        MIGRATOR.run(&pool).await.unwrap();
        let tag: String = sqlx::query_scalar("SELECT tags FROM songs WHERE id = 'saved'")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(tag, "Drum and Bass");
    }

    #[tokio::test]
    async fn rolls_back_checksum_repair_if_a_migration_really_changed() {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        MIGRATOR.run(&pool).await.unwrap();
        let first = windows_checksum(MIGRATOR.iter().next().unwrap());
        sqlx::query("UPDATE _sqlx_migrations SET checksum = ? WHERE version = 1")
            .bind(&first)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("UPDATE _sqlx_migrations SET checksum = X'00' WHERE version = 2")
            .execute(&pool)
            .await
            .unwrap();
        assert!(matches!(
            run(&pool).await,
            Err(MigrateError::VersionMismatch(2))
        ));
        let checksum: Vec<u8> =
            sqlx::query_scalar("SELECT checksum FROM _sqlx_migrations WHERE version = 1")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(checksum, first);
    }
}
