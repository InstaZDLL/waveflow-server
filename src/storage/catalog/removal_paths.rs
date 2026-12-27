//! The paths a scan leaves alone because a file there is to be removed
//! (RFC-036 decision 8).

use sqlx::SqliteConnection;
use uuid::Uuid;

/// The paths of `library_id`, relative to its root, where a file stands
/// that a record says is to go and that no track of this library holds: a
/// received file whose track was deleted, or one a session let go of, that
/// the disk has not let go of yet. A scan would make a track of it.
///
/// **Any library's record**, by the place its file stands at, and not only
/// this library's own by their relative paths. A library can be rooted
/// inside another's folder, and then reads the other's received files as
/// its own under paths of its own; and since the unlink runs outside the
/// writer gate, with no scan lock held, the record is what keeps a scan
/// that starts meanwhile off the file.
///
/// Only a record made under the root its library is on now: a library moved
/// since holds a file of its own under that name. And a track of this
/// library at the path, available or not, is this library's: the same bytes
/// received again. The scan must go on seeing that file, or it would call
/// the track missing.
pub(crate) async fn removal_paths(
    connection: &mut SqliteConnection,
    library_id: Uuid,
) -> Result<Vec<String>, sqlx::Error> {
    let library = library_id.to_string();
    let Some(root): Option<String> =
        sqlx::query_scalar("SELECT root_path FROM library WHERE id = ?")
            .bind(&library)
            .fetch_optional(&mut *connection)
            .await?
    else {
        return Ok(Vec::new());
    };
    // Only the records that can name a file under this root: this
    // library's own, and those of a library rooted inside this one or
    // around it. Told by the roots' text, which lets through a sibling
    // whose name begins the same; the paths are compared below.
    //
    // The libraries first, there being few, then each one's records by an
    // equality on the head of the table's key. Two steps and not one
    // statement, and the key named to the engine (`INDEXED BY`, the index
    // the table's primary key makes): the server gathers no statistics,
    // but with some, gathered by hand, the engine prefers to walk the
    // table when one library holds nearly all of it. This runs in the
    // write transaction of every batch a scan applies, and must not grow
    // with what other libraries are waiting to remove.
    let libraries: Vec<(String, String)> = sqlx::query_as(
        "SELECT id, root_path FROM library \
         WHERE id = ?1 \
            OR substr(root_path, 1, length(?2)) = ?2 \
            OR substr(?2, 1, length(root_path)) = root_path",
    )
    .bind(&library)
    .bind(&root)
    .fetch_all(&mut *connection)
    .await?;
    let mut recorded: Vec<(String, String)> = Vec::new();
    for (id, standing_root) in libraries {
        // Only a record made under the root its library is on now.
        recorded.extend(
            sqlx::query_as::<_, (String, String)>(
                "SELECT root_path, relative_path FROM managed_file_removal \
                 INDEXED BY sqlite_autoindex_managed_file_removal_1 \
                 WHERE library_id = ? AND root_path = ?",
            )
            .bind(&id)
            .bind(&standing_root)
            .fetch_all(&mut *connection)
            .await?,
        );
    }
    let root = std::path::PathBuf::from(root);
    let mut here = Vec::new();
    for (recorded_root, relative) in recorded {
        let file = std::path::Path::new(&recorded_root).join(&relative);
        if let Ok(inside) = file.strip_prefix(&root) {
            here.push(
                inside
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/"),
            );
        }
    }
    if here.is_empty() {
        return Ok(here);
    }
    // One statement for all of them: this is read in the write transaction
    // of every batch a scan applies.
    let held: std::collections::HashSet<String> = sqlx::query_scalar(
        "SELECT relative_path FROM track WHERE library_id = ? \
           AND relative_path IN (SELECT value FROM json_each(?))",
    )
    .bind(&library)
    .bind(serde_json::to_string(&here).expect("a list of strings serializes"))
    .fetch_all(&mut *connection)
    .await?
    .into_iter()
    .collect();
    let paths: Vec<String> = here
        .into_iter()
        .filter(|path| !held.contains(path))
        .collect();
    Ok(paths)
}
