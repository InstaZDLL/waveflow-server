//! Filing a library's unfiled tracks into filed folders that mirror the
//! folders they sit in on disk (#496).
//!
//! Read from `track.relative_path`: nothing on disk is walked, created or
//! moved. Only unfiled tracks are filed, and a track filed by anyone, by hand
//! or by an earlier run, is never moved. Each filed folder made here is
//! recorded against the disk folder it mirrors, so a second run finds it
//! again rather than making another, and keeps the name it was given.

use std::collections::{BTreeSet, HashMap, HashSet};

use super::*;

/// What filing by disk folders did. The four track counts add up to the
/// unfiled tracks there were.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ToSchema)]
pub struct FiledFromDisk {
    /// Filed folders made by this run.
    pub folders_created: i64,
    /// Unfiled tracks now filed.
    pub tracks_filed: i64,
    /// Tracks directly at the library's root: no disk folder to mirror.
    pub left_at_root: i64,
    /// Tracks in a `Clips` folder, which holds music videos, or in the
    /// Received folder (`.waveflow-managed`), which has a place of its own.
    pub left_excluded: i64,
    /// Tracks whose folder would pass the library's folder cap, or sit past
    /// the depth cap under a filed folder its owner moved deeper.
    pub left_by_limit: i64,
}

/// The folder a track mirrors, as the path components below the root; `None`
/// with the reason it stays unfiled. A folder deeper than the cap is cut to
/// it: its tracks are filed in the deepest folder the cap allows.
pub(super) enum DiskFolder {
    In(Vec<String>),
    AtRoot,
    Excluded,
}

pub(super) fn disk_folder(relative_path: &str) -> DiskFolder {
    let mut components: Vec<&str> = relative_path.split('/').collect();
    components.pop();
    components.retain(|component| !component.is_empty());
    if components.is_empty() {
        return DiskFolder::AtRoot;
    }
    if components[0] == crate::services::uploads::MANAGED_DIR
        || components
            .iter()
            .any(|component| component.eq_ignore_ascii_case("clips"))
    {
        return DiskFolder::Excluded;
    }
    let depth = usize::try_from(MAX_FOLDER_DEPTH).unwrap_or(usize::MAX);
    DiskFolder::In(
        components
            .into_iter()
            .take(depth)
            .map(str::to_owned)
            .collect(),
    )
}

/// A disk folder's name as a filed folder can hold it: control characters
/// become spaces, an empty name becomes `_`, and it is cut to 120 characters.
pub(super) fn mirrored_name(component: &str) -> String {
    let cleaned: String = component
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect();
    let trimmed = cleaned.trim();
    let name = if trimmed.is_empty() { "_" } else { trimmed };
    name.chars()
        .take(MAX_NAME_CHARS)
        .collect::<String>()
        .trim_end()
        .to_owned()
}

/// What a suffix of `digits` digits leaves of `base`: cut to fit beside it
/// inside the 120 characters a name may hold, trailing spaces dropped.
fn suffix_head(base: &str, digits: usize) -> String {
    let room = MAX_NAME_CHARS - digits - " ()".len();
    base.chars()
        .take(room)
        .collect::<String>()
        .trim_end()
        .to_owned()
}

/// `base`, or `base (n)` from the second on, the suffix inside the 120
/// characters a name may hold.
pub(super) fn numbered(base: &str, n: usize) -> String {
    if n < 2 {
        return base.to_owned();
    }
    format!("{} ({n})", suffix_head(base, n.to_string().len()))
}

/// The filed tree as it stands, enough to name a new folder and to know how
/// deep it would sit.
pub(super) struct Tree {
    pub(super) parent_of: HashMap<String, Option<String>>,
    pub(super) keys_under: HashMap<Option<String>, HashSet<String>>,
    /// The first suffix not yet tried, per run of candidates: a parent, a
    /// number of digits, and what a suffix of that width leaves of the name,
    /// case folded. Two names with the same key try exactly the same
    /// candidates, `head (n)`, and every one below the mark was found taken
    /// and stays taken, so the next search starts there. Names whose heads
    /// differ share nothing, and each still gets the lowest number free for
    /// it. Without it, 5,000 sibling folders sharing their first 120
    /// characters cost some twelve million tries under the writer gate.
    pub(super) next_suffix: HashMap<(Option<String>, usize, String), usize>,
}

impl Tree {
    /// The library's filed folders as they stand, and how many there are.
    pub(super) async fn load(
        tx: &mut Transaction<'_, Sqlite>,
        library: &str,
    ) -> Result<(Self, i64), sqlx::Error> {
        let existing: Vec<(String, Option<String>, String)> =
            sqlx::query_as("SELECT id, parent_id, name_key FROM library_folder WHERE library_id=?")
                .bind(library)
                .fetch_all(&mut **tx)
                .await?;
        let mut tree = Self {
            parent_of: HashMap::with_capacity(existing.len()),
            keys_under: HashMap::new(),
            next_suffix: HashMap::new(),
        };
        let count = existing.len() as i64;
        for (id, parent, key) in existing {
            tree.add(&id, parent, key);
        }
        Ok((tree, count))
    }

    /// 1 at the root; 0 for no folder, the root itself.
    pub(super) fn depth(&self, folder: Option<&str>) -> i64 {
        let mut depth = 0;
        let mut current = folder.map(str::to_owned);
        while let Some(id) = current {
            depth += 1;
            if depth > WALK_LIMIT {
                break;
            }
            current = self.parent_of.get(&id).cloned().flatten();
        }
        depth
    }

    /// A name for `base` under `parent` that no sibling answers to, from
    /// `base` itself on, then `base (2)`, `base (3)` and so on. Siblings are
    /// compared as the service compares them, case folded; a folder its owner
    /// made by hand is a sibling like any other, and is never taken over.
    pub(super) fn free_name(&mut self, parent: &Option<String>, base: &str) -> (String, String) {
        let taken = self.keys_under.get(parent);
        let free = |key: &String| taken.is_none_or(|taken| !taken.contains(key));
        // The name itself first, whatever the suffixes of names that share
        // its head have reached: it is not one of their candidates.
        let key = base.to_lowercase();
        if free(&key) {
            return (base.to_owned(), key);
        }
        let mut digits = 1;
        loop {
            let low = 10usize.pow(digits as u32 - 1).max(2);
            let high = 10usize.pow(digits as u32) - 1;
            let head = suffix_head(base, digits);
            let run = (parent.clone(), digits, head.to_lowercase());
            let first = self.next_suffix.get(&run).copied().unwrap_or(low).max(low);
            for n in first..=high {
                // `head (n)`: the same string for every name of this run.
                let name = numbered(base, n);
                let key = name.to_lowercase();
                if free(&key) {
                    self.next_suffix.insert(run, n + 1);
                    return (name, key);
                }
            }
            self.next_suffix.insert(run, high + 1);
            digits += 1;
        }
    }

    pub(super) fn add(&mut self, id: &str, parent: Option<String>, key: String) {
        self.keys_under
            .entry(parent.clone())
            .or_default()
            .insert(key);
        self.parent_of.insert(id.to_owned(), parent);
    }
}

impl DomainServices {
    /// File a library's unfiled tracks into filed folders that mirror their
    /// folders on disk, making the folders that are missing (#496).
    ///
    /// One transaction under the writer gate, so a second run, or a placement
    /// made meanwhile, is either wholly before it or wholly after. The disk
    /// folders are taken path by path, compared component by component, so a
    /// folder comes before its sub-folders and they before its next sibling:
    /// the
    /// folders kept when the cap is reached, and the suffix each colliding
    /// name gets, do not depend on the order the tracks were read in. Gated
    /// like any filing: owner and manager.
    pub async fn file_by_disk_folders(
        &self,
        user_id: Uuid,
        library_id: Uuid,
    ) -> Result<FiledFromDisk, ServiceError> {
        let _writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&_writer).await?;
        may_file(library_role(&mut tx, user_id, library_id).await?)?;
        let outcome =
            file_unfiled_by_disk(&mut tx, library_id, &user_id.to_string(), now_ms()).await?;
        tx.commit().await?;
        Ok(outcome)
    }
}

/// The pass itself, inside the caller's transaction: the route above runs
/// it for a member who asked, and a completed scan for the server
/// (`super::after_scan`), which is why who files is a string and not an
/// account. Under the writer gate either way.
pub(super) async fn file_unfiled_by_disk(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
    filed_by: &str,
    now: i64,
) -> Result<FiledFromDisk, ServiceError> {
    let library = library_id.to_string();

    let unfiled: Vec<(String, String)> = sqlx::query_as(
        "SELECT t.id, t.relative_path FROM track t \
             WHERE t.library_id=? AND t.is_available=1 \
               AND NOT EXISTS (SELECT 1 FROM track_placement p WHERE p.track_id=t.id)",
    )
    .bind(&library)
    .fetch_all(&mut **tx)
    .await?;
    let (mut tree, mut folder_count) = Tree::load(tx, &library).await?;
    let mut mirrored: HashMap<String, String> = sqlx::query_as::<_, (String, String)>(
        "SELECT disk_path, folder_id FROM library_folder_disk_source WHERE library_id=?",
    )
    .bind(&library)
    .fetch_all(&mut **tx)
    .await?
    .into_iter()
    .collect();

    let mut outcome = FiledFromDisk::default();
    let mut wanted: Vec<(String, Vec<String>)> = Vec::with_capacity(unfiled.len());
    let mut folders: BTreeSet<Vec<String>> = BTreeSet::new();
    for (track, path) in unfiled {
        match disk_folder(&path) {
            DiskFolder::AtRoot => outcome.left_at_root += 1,
            DiskFolder::Excluded => outcome.left_excluded += 1,
            DiskFolder::In(components) => {
                for end in 1..=components.len() {
                    folders.insert(components[..end].to_vec());
                }
                wanted.push((track, components));
            }
        }
    }

    let mut created: Vec<(String, Option<String>, String, String)> = Vec::new();
    let mut sources: Vec<(String, String)> = Vec::new();
    for components in &folders {
        let path = components.join("/");
        if mirrored.contains_key(&path) {
            continue;
        }
        let parent = match components.len() {
            1 => None,
            _ => match mirrored.get(&components[..components.len() - 1].join("/")) {
                Some(parent) => Some(parent.clone()),
                // Its parent could not be made: nor can it.
                None => continue,
            },
        };
        if folder_count >= MAX_FOLDERS_PER_LIBRARY
            || tree.depth(parent.as_deref()) >= MAX_FOLDER_DEPTH
        {
            continue;
        }
        let base = mirrored_name(components.last().expect("a path has a last component"));
        let (name, key) = tree.free_name(&parent, &base);
        let id = Uuid::new_v4().to_string();
        tree.add(&id, parent.clone(), key.clone());
        folder_count += 1;
        mirrored.insert(path.clone(), id.clone());
        sources.push((id.clone(), path));
        created.push((id, parent, name, key));
    }

    let mut placements: Vec<(String, String)> = Vec::with_capacity(wanted.len());
    for (track, components) in wanted {
        match mirrored.get(&components.join("/")) {
            Some(folder) => placements.push((track, folder.clone())),
            None => outcome.left_by_limit += 1,
        }
    }

    // Three statements, whatever the size of the tree: the folders in the
    // order made, parents first, then what each mirrors, then the tracks.
    if !created.is_empty() {
        sqlx::query(
            "INSERT INTO library_folder \
                   (id, library_id, parent_id, name, name_key, created_by, created_at, updated_at) \
                 SELECT json_extract(value, '$[0]'), ?, json_extract(value, '$[1]'), \
                        json_extract(value, '$[2]'), json_extract(value, '$[3]'), ?, ?, ? \
                 FROM json_each(?) ORDER BY key",
        )
        .bind(&library)
        .bind(filed_by)
        .bind(now)
        .bind(now)
        .bind(serde_json::to_string(&created).map_err(|_| ServiceError::Invalid)?)
        .execute(&mut **tx)
        .await?;
        sqlx::query(
            "INSERT INTO library_folder_disk_source (folder_id, library_id, disk_path) \
                 SELECT json_extract(value, '$[0]'), ?, json_extract(value, '$[1]') \
                 FROM json_each(?)",
        )
        .bind(&library)
        .bind(serde_json::to_string(&sources).map_err(|_| ServiceError::Invalid)?)
        .execute(&mut **tx)
        .await?;
    }
    if !placements.is_empty() {
        outcome.tracks_filed = sqlx::query(
            "INSERT INTO track_placement \
                   (track_id, library_id, folder_id, placed_by, placed_at) \
                 SELECT json_extract(value, '$[0]'), ?, json_extract(value, '$[1]'), ?, ? \
                 FROM json_each(?) WHERE true \
                 ON CONFLICT(track_id) DO NOTHING",
        )
        .bind(&library)
        .bind(filed_by)
        .bind(now)
        .bind(serde_json::to_string(&placements).map_err(|_| ServiceError::Invalid)?)
        .execute(&mut **tx)
        .await?
        .rows_affected() as i64;
    }
    outcome.folders_created = created.len() as i64;
    Ok(outcome)
}
