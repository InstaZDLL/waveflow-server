//! The rows a name makes: an artist and a genre, each written under the name as
//! given and under the key it is matched on.

use sqlx::{Sqlite, Transaction};
use uuid::Uuid;

use super::parse_uuid;

/// Upserts one artist row, whose id is the identity of its name.
///
/// The name reaches the row twice: as written, which is what a client renders,
/// and folded through `canonical_name`, which is what search matches on. The
/// id is neither — it is the identity hash, so two spellings that differ by a
/// real character are two artists, as they are in the reference.
pub(super) async fn upsert_artist(
    tx: &mut Transaction<'_, Sqlite>,
    pid: &crate::library::pid::PidSpecs,
    library: Uuid,
    name: &str,
    now: i64,
) -> Result<Uuid, sqlx::Error> {
    let name = name.trim();
    let id = pid.artist_id(library, name);
    let canonical = crate::library::canonical_key::canonical_key(name);
    sqlx::query(
        "INSERT INTO artist (id, library_id, name, canonical_name, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?) \
         ON CONFLICT (id) DO UPDATE SET name=excluded.name, \
         canonical_name=excluded.canonical_name, updated_at=excluded.updated_at",
    )
    .bind(id.to_string())
    .bind(library.to_string())
    .bind(name)
    .bind(canonical)
    .bind(now)
    .bind(now)
    .execute(&mut **tx)
    .await?;
    Ok(id)
}

pub(super) async fn upsert_genre(
    tx: &mut Transaction<'_, Sqlite>,
    library: Uuid,
    name: &str,
    now: i64,
) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::new_v4();
    let canonical = crate::library::canonical_key::canonical_key(name);
    let value: String = sqlx::query_scalar("INSERT INTO genre (id, library_id, name, canonical_name, created_at) VALUES (?, ?, ?, ?, ?) \
        ON CONFLICT (library_id, canonical_name) DO UPDATE SET name=excluded.name RETURNING id")
        .bind(id.to_string()).bind(library.to_string()).bind(name.trim()).bind(canonical).bind(now)
        .fetch_one(&mut **tx).await?;
    parse_uuid(value)
}
