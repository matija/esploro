use crate::AppError;
use serde::{Deserialize, Serialize};
use std::{
    cmp::Reverse,
    collections::HashMap,
    fs::{self, File, OpenOptions, TryLockError},
    io,
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize, specta::Type, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum ActivityStatus {
    Running,
    Succeeded,
    Failed,
    Interrupted,
}

#[derive(Clone, Debug, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ActivityError {
    pub kind: String,
    pub message: String,
    pub code: Option<String>,
    pub position: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub id: String,
    pub started_at: String,
    pub profile_id: String,
    pub profile_label: Option<String>,
    pub sql: String,
    pub status: ActivityStatus,
    pub duration_ms: Option<u64>,
    pub returned_row_count: Option<u64>,
    pub truncated: bool,
    pub error: Option<ActivityError>,
}

#[derive(Default, Deserialize, Serialize)]
struct History {
    generation: String,
    entries: Vec<Activity>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum StoredHistory {
    Shared(History),
    Legacy(Vec<Activity>),
}

struct Completion {
    duration_ms: u64,
    status: ActivityStatus,
    returned_row_count: Option<u64>,
    truncated: bool,
    error: Option<ActivityError>,
}

enum Change {
    Begin(Activity),
    Finish(String, Completion),
}

impl Change {
    fn apply(&self, entries: &mut Vec<Activity>) -> bool {
        match self {
            Self::Begin(entry) => {
                if entries.iter().any(|other| other.id == entry.id) {
                    return false;
                }
                entries.insert(0, entry.clone());
                retain_latest(entries);
            }
            Self::Finish(id, completion) => {
                let Some(entry) = entries.iter_mut().find(|entry| &entry.id == id) else {
                    return false;
                };
                entry.status = completion.status.clone();
                entry.duration_ms = Some(completion.duration_ms);
                entry.returned_row_count = completion.returned_row_count;
                entry.truncated = completion.truncated;
                entry.error = completion.error.clone();
            }
        }
        true
    }

    fn id(&self) -> &str {
        match self {
            Self::Begin(entry) => &entry.id,
            Self::Finish(id, _) => id,
        }
    }
}

fn retain_latest(entries: &mut Vec<Activity>) {
    entries.sort_by_cached_key(|entry| {
        Reverse(chrono::DateTime::parse_from_rfc3339(&entry.started_at).ok())
    });
    entries.truncate(super::HISTORY_RETENTION);
}

struct AttemptLock {
    path: PathBuf,
    _file: File,
}

impl Drop for AttemptLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[derive(Default)]
struct State {
    generation: Option<String>,
    entries: Vec<Activity>,
    pending: Vec<Change>,
    active: HashMap<String, Option<AttemptLock>>,
    degraded: bool,
}

impl State {
    fn load(&mut self, history: History) {
        if self.generation.as_ref() != Some(&history.generation) {
            self.pending.clear();
        }
        self.generation = Some(history.generation);
        self.entries = history.entries;
        retain_latest(&mut self.entries);
        for change in &self.pending {
            change.apply(&mut self.entries);
        }
        self.prune_pending();
    }

    fn record(&mut self, change: Change) {
        if change.apply(&mut self.entries) {
            if let Change::Finish(id, _) = &change {
                self.pending
                    .retain(|pending| !matches!(pending, Change::Finish(other, _) if other == id));
            }
            self.pending.push(change);
            self.prune_pending();
        }
    }

    fn prune_pending(&mut self) {
        self.pending
            .retain(|change| self.entries.iter().any(|entry| entry.id == change.id()));
    }
}

pub struct ActivityStore {
    path: PathBuf,
    state: Mutex<State>,
}

impl ActivityStore {
    pub fn open(path: PathBuf) -> Self {
        let store = Self {
            path,
            state: Mutex::default(),
        };
        let _ = store.retry();
        store
    }

    pub fn degraded(&self) -> bool {
        self.state.lock().unwrap().degraded
    }

    pub fn retry(&self) -> Result<(), AppError> {
        self.update(&mut self.state.lock().unwrap(), None)
    }

    pub fn history(&self) -> Vec<Activity> {
        let mut state = self.state.lock().unwrap();
        let _ = self.update(&mut state, None);
        state.entries.clone()
    }

    fn lock_history(&self) -> io::Result<File> {
        fs::create_dir_all(self.path.parent().unwrap())?;
        let file = open_lock(&self.path.with_extension("lock"))?;
        file.lock()?;
        Ok(file)
    }

    fn read(&self) -> io::Result<(History, bool)> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok((History::default(), false))
            }
            Err(error) => return Err(error),
        };
        Ok(match serde_json::from_slice(&bytes) {
            Ok(StoredHistory::Shared(history)) => (history, false),
            Ok(StoredHistory::Legacy(entries)) => (
                History {
                    entries,
                    ..History::default()
                },
                false,
            ),
            Err(_) => (empty_generation(), true),
        })
    }

    fn persist(&self, history: &History, corrupt: bool) -> Result<(), AppError> {
        let temporary = self.path.with_extension(format!("tmp-{}", Uuid::new_v4()));
        let mut file = File::create_new(&temporary)?;
        let result = (|| {
            serde_json::to_writer(&mut file, history)?;
            file.sync_all()?;
            if corrupt {
                let recovery = self
                    .path
                    .with_extension(format!("recovery-{}.json", Uuid::new_v4()));
                fs::hard_link(&self.path, recovery)?;
            }
            fs::rename(&temporary, &self.path)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(temporary);
        }
        result
    }

    fn owner_directory(&self) -> PathBuf {
        self.path.with_extension("attempts")
    }

    fn owner_path(&self, id: &str) -> io::Result<PathBuf> {
        let directory = self.owner_directory();
        fs::create_dir_all(&directory)?;
        Ok(directory.join(id))
    }

    fn update(&self, state: &mut State, mut change: Option<Change>) -> Result<(), AppError> {
        let recover = change.is_none();
        let result = (|| {
            let _history_lock = self.lock_history()?;
            let (disk, corrupt) = self.read()?;
            let oversized = disk.entries.len() > super::HISTORY_RETENTION;
            if corrupt {
                self.persist(&disk, true)?;
            }
            state.load(disk);
            if let Some(change) = change.take() {
                state.record(change);
            }

            let mut entries = state.entries.clone();
            let mut recovered = false;
            let mut owner_locks = Vec::new();
            for entry in &mut entries {
                if entry.status != ActivityStatus::Running {
                    continue;
                }
                if let Some(owner) = state.active.get_mut(&entry.id) {
                    if owner.is_none() {
                        let path = self.owner_path(&entry.id)?;
                        let file = open_lock(&path)?;
                        file.lock()?;
                        *owner = Some(AttemptLock { path, _file: file });
                    }
                } else if recover {
                    if Uuid::parse_str(&entry.id).is_ok() {
                        let Some(owner) = try_owner_lock(self.owner_path(&entry.id)?)? else {
                            continue;
                        };
                        owner_locks.push(owner);
                    }
                    entry.status = ActivityStatus::Interrupted;
                    entry.error = Some(interrupted(
                        "Application stopped before execution completed",
                    ));
                    recovered = true;
                }
            }

            if recovered || oversized || state.degraded || !state.pending.is_empty() {
                let history = History {
                    generation: state.generation.clone().unwrap(),
                    entries,
                };
                self.persist(&history, false)?;
                state.entries = history.entries;
                state.pending.clear();
            }
            if recover {
                self.clean_unused_locks(&state.entries)?;
            }
            Ok(())
        })();
        if let Some(change) = change {
            state.record(change);
        }
        state.degraded = result.is_err();
        result
    }

    fn clean_unused_locks(&self, entries: &[Activity]) -> io::Result<()> {
        let files = match fs::read_dir(self.owner_directory()) {
            Ok(files) => files,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        for file in files {
            let file = file?;
            let name = file.file_name();
            let Some(id) = name.to_str() else { continue };
            if Uuid::parse_str(id).is_ok()
                && !entries
                    .iter()
                    .any(|entry| entry.id == id && entry.status == ActivityStatus::Running)
            {
                try_owner_lock(file.path())?;
            }
        }
        Ok(())
    }

    pub fn begin(
        &self,
        profile_id: &str,
        profile_label: Option<String>,
        sql: &str,
    ) -> Result<String, AppError> {
        let id = Uuid::new_v4().to_string();
        let entry = Activity {
            id: id.clone(),
            started_at: chrono::Utc::now().to_rfc3339(),
            profile_id: profile_id.into(),
            profile_label,
            sql: sql.into(),
            status: ActivityStatus::Running,
            duration_ms: None,
            returned_row_count: None,
            truncated: false,
            error: None,
        };
        let mut state = self.state.lock().unwrap();
        state.active.insert(id.clone(), None);
        let _ = self.update(&mut state, Some(Change::Begin(entry)));
        Ok(id)
    }

    pub fn finish(
        &self,
        id: &str,
        duration_ms: u64,
        result: &Result<serde_json::Value, AppError>,
    ) -> Result<(), AppError> {
        let completion = match result {
            Ok(value) => Completion {
                duration_ms,
                status: ActivityStatus::Succeeded,
                returned_row_count: Some(
                    value["rows"].as_array().map_or(0, |rows| rows.len()) as u64
                ),
                truncated: value["truncated"].as_bool().unwrap_or(false),
                error: None,
            },
            Err(error) => {
                let (code, position) = match error {
                    AppError::Sql { code, position, .. } => (code.clone(), *position),
                    _ => (None, None),
                };
                Completion {
                    duration_ms,
                    status: ActivityStatus::Failed,
                    returned_row_count: None,
                    truncated: false,
                    error: Some(ActivityError {
                        kind: error.kind().into(),
                        message: error.to_string(),
                        code,
                        position,
                    }),
                }
            }
        };
        self.complete(id, completion)
    }

    pub(crate) fn interrupt(&self, id: &str, duration_ms: u64) {
        let _ = self.complete(
            id,
            Completion {
                duration_ms,
                status: ActivityStatus::Interrupted,
                returned_row_count: None,
                truncated: false,
                error: Some(interrupted("Request cancelled")),
            },
        );
    }

    fn complete(&self, id: &str, completion: Completion) -> Result<(), AppError> {
        let mut state = self.state.lock().unwrap();
        let result = self.update(&mut state, Some(Change::Finish(id.into(), completion)));
        state.active.remove(id);
        result
    }

    pub fn clear(&self) -> Result<(), AppError> {
        let mut state = self.state.lock().unwrap();
        let result = (|| {
            let _history_lock = self.lock_history()?;
            let (_, corrupt) = self.read()?;
            let empty = empty_generation();
            self.persist(&empty, corrupt)?;
            state.load(empty);
            Ok(())
        })();
        state.degraded = result.is_err();
        result
    }
}

fn empty_generation() -> History {
    History {
        generation: Uuid::new_v4().to_string(),
        ..History::default()
    }
}

fn open_lock(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
}

fn try_owner_lock(path: PathBuf) -> io::Result<Option<AttemptLock>> {
    let file = open_lock(&path)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(AttemptLock { path, _file: file })),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

fn interrupted(message: &str) -> ActivityError {
    ActivityError {
        kind: "Interrupted".into(),
        message: message.into(),
        code: None,
        position: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            let directory = std::env::temp_dir().join(Uuid::new_v4().to_string());
            fs::create_dir(&directory).unwrap();
            Self(directory)
        }

        fn history_path(&self) -> PathBuf {
            self.0.join("mcp_activity.json")
        }

        fn open(&self) -> ActivityStore {
            ActivityStore::open(self.history_path())
        }

        fn writable(&self, writable: bool) {
            let mode = if writable { 0o700 } else { 0o500 };
            fs::set_permissions(&self.0, fs::Permissions::from_mode(mode)).unwrap();
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            self.writable(true);
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    fn result() -> Result<serde_json::Value, AppError> {
        Ok(serde_json::json!({"rows": [["private result"]], "truncated": true}))
    }

    #[test]
    fn concurrent_writers_share_history_and_retention_in_start_order() {
        let fixture = Fixture::new();
        let first = fixture.open();
        let second = fixture.open();
        let barrier = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            for (store, profile) in [(&first, "first"), (&second, "second")] {
                let barrier = &barrier;
                scope.spawn(move || {
                    for _ in 0..10 {
                        barrier.wait();
                        let id = store.begin(profile, None, "SELECT 1").unwrap();
                        barrier.wait();
                        store.finish(&id, 1, &result()).unwrap();
                    }
                });
            }
        });
        let entries = second.history();
        assert_eq!(entries.len(), 20);
        for profile in ["first", "second"] {
            assert_eq!(
                entries
                    .iter()
                    .filter(|entry| entry.profile_id == profile)
                    .count(),
                10
            );
        }
        assert!(entries
            .iter()
            .all(|entry| entry.status == ActivityStatus::Succeeded));
        assert_eq!(entries[0].returned_row_count, Some(1));
        assert!(entries[0].truncated);

        let oldest = entries[19].id.clone();
        let older = first.begin("first", None, "SELECT 2").unwrap();
        let newer = second.begin("second", None, "DELETE FROM users").unwrap();
        let rejected =
            super::super::validate_sql("DELETE FROM users", super::super::SqlDialect::Postgres)
                .map(|_| serde_json::json!({}))
                .map_err(AppError::Validation);
        second.finish(&newer, 3, &rejected).unwrap();
        first.finish(&older, 4, &result()).unwrap();
        first.finish(&oldest, 5, &result()).unwrap();
        let entries = second.history();
        assert_eq!(entries.len(), 20);
        assert_eq!(entries[0].id, newer);
        assert_eq!(entries[0].sql, "DELETE FROM users");
        assert_eq!(entries[0].status, ActivityStatus::Failed);
        assert_eq!(entries[0].error.as_ref().unwrap().kind, "Validation");
        assert_eq!(entries[1].id, older);
        assert!(!entries.iter().any(|entry| entry.id == oldest));
        assert!(!fs::read_to_string(fixture.history_path())
            .unwrap()
            .contains("private result"));
        assert_eq!(fs::read_dir(first.owner_directory()).unwrap().count(), 0);
    }

    #[test]
    fn live_owner_survives_recovery_and_an_abandoned_attempt_is_interrupted() {
        const CHILD_HISTORY: &str = "ESPLORO_ACTIVITY_TEST_CHILD_HISTORY";
        if let Some(path) = std::env::var_os(CHILD_HISTORY) {
            let owner = ActivityStore::open(path.into());
            owner.begin("profile", None, "SELECT 1").unwrap();
            io::copy(&mut io::stdin().lock(), &mut io::sink()).unwrap();
            std::process::exit(0);
        }

        let fixture = Fixture::new();
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "mcp::activity::tests::live_owner_survives_recovery_and_an_abandoned_attempt_is_interrupted",
            ])
            .env(CHILD_HISTORY, fixture.history_path())
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !fixture.history_path().exists() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let reader = fixture.open();
        let running = reader.history();
        drop(child.stdin.take());
        assert!(child.wait().unwrap().success());
        assert_eq!(running.len(), 1);
        assert_eq!(running[0].status, ActivityStatus::Running);
        let id = &running[0].id;
        let lock = reader.owner_directory().join(id);
        assert!(lock.exists());
        let history = reader.history();
        assert_eq!(&history[0].id, id);
        assert_eq!(history[0].status, ActivityStatus::Interrupted);
        assert_eq!(history[0].error.as_ref().unwrap().kind, "Interrupted");
        assert!(!lock.exists());
        assert_eq!(
            fixture.open().history()[0].status,
            ActivityStatus::Interrupted
        );
    }

    #[test]
    fn legacy_array_recovers_running_entries_without_owner_locks() {
        let fixture = Fixture::new();
        let store = fixture.open();
        store.begin("profile", None, "SELECT 1").unwrap();
        let legacy = serde_json::to_vec(&store.history()).unwrap();
        drop(store);
        fs::write(fixture.history_path(), legacy).unwrap();

        let reader = fixture.open();
        assert_eq!(reader.history()[0].status, ActivityStatus::Interrupted);
        assert_eq!(reader.read().unwrap().0.generation, "");
        assert_eq!(fs::read_dir(reader.owner_directory()).unwrap().count(), 0);
    }

    #[test]
    fn successful_clear_cannot_be_undone_by_finish_or_recovery() {
        let fixture = Fixture::new();
        let first = fixture.open();
        let second = fixture.open();
        let id = first.begin("profile", None, "SELECT 1").unwrap();
        second.begin("profile", None, "SELECT 2").unwrap();
        first.clear().unwrap();
        assert!(second.history().is_empty());
        first.finish(&id, 1, &result()).unwrap();
        drop(second);
        assert!(fixture.open().history().is_empty());
    }

    #[test]
    fn failed_clear_preserves_history_and_retry_merges_pending_changes() {
        let fixture = Fixture::new();
        let first = fixture.open();
        let second = fixture.open();
        let existing = first.begin("profile", None, "SELECT 1").unwrap();
        fixture.writable(false);
        assert!(first.clear().is_err());
        let pending = first.begin("profile", None, "SELECT 2").unwrap();
        assert!(first.finish(&existing, 1, &result()).is_err());
        assert!(first.finish(&pending, 2, &result()).is_err());
        assert!(first.degraded());
        assert_eq!(first.history().len(), 2);
        assert!(first
            .history()
            .iter()
            .all(|entry| entry.status == ActivityStatus::Succeeded));

        fixture.writable(true);
        let later = second.begin("profile", None, "SELECT 3").unwrap();
        second.finish(&later, 3, &result()).unwrap();
        first.retry().unwrap();
        assert!(!first.degraded());
        let entries = fixture.open().history();
        assert_eq!(
            entries.iter().map(|entry| &entry.id).collect::<Vec<_>>(),
            [&later, &pending, &existing]
        );
        assert!(entries
            .iter()
            .all(|entry| entry.status == ActivityStatus::Succeeded));
    }

    #[test]
    fn retry_discards_pending_changes_after_a_clear_generation_change() {
        let fixture = Fixture::new();
        let first = fixture.open();
        let second = fixture.open();
        let running = first.begin("profile", None, "SELECT 1").unwrap();
        fixture.writable(false);
        first.begin("profile", None, "SELECT 2").unwrap();
        assert!(first.finish(&running, 1, &result()).is_err());
        assert_eq!(first.history().len(), 2);

        fixture.writable(true);
        second.clear().unwrap();
        let later = second.begin("profile", None, "SELECT 3").unwrap();
        first.retry().unwrap();
        assert_eq!(first.history().len(), 1);
        assert_eq!(first.history()[0].id, later);
    }

    #[test]
    fn retry_resumes_from_disk_when_pending_generation_was_unknown() {
        let fixture = Fixture::new();
        let first = fixture.open();
        let existing = first.begin("profile", None, "SELECT 1").unwrap();
        first.finish(&existing, 1, &result()).unwrap();
        let path = fixture.history_path();
        let moved = path.with_extension("saved");
        fs::rename(&path, &moved).unwrap();
        fs::create_dir(&path).unwrap();

        let second = fixture.open();
        let pending = second.begin("profile", None, "SELECT 2").unwrap();
        assert!(second.finish(&pending, 2, &result()).is_err());
        assert!(second.degraded());
        assert_eq!(second.history()[0].id, pending);
        fs::remove_dir(&path).unwrap();
        fs::rename(moved, path).unwrap();
        second.retry().unwrap();
        assert_eq!(second.history().len(), 1);
        assert_eq!(second.history()[0].id, existing);
    }

    #[test]
    fn corrupt_history_is_preserved_under_unique_recovery_names() {
        let fixture = Fixture::new();
        let path = fixture.history_path();
        for bytes in [b"corrupt history", b"another corrupt"] {
            fs::write(&path, bytes).unwrap();
            let store = fixture.open();
            assert!(store.history().is_empty());
            assert!(!store.degraded());
        }
        let mut recoveries: Vec<_> = fs::read_dir(&fixture.0)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.to_string_lossy().contains("recovery-"))
            .map(|path| fs::read(path).unwrap())
            .collect();
        recoveries.sort();
        assert_eq!(recoveries, [b"another corrupt", b"corrupt history"]);
    }
}
