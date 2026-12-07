use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::Value;

use crate::error::AccountError;

static PREFS_LOCKS: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = OnceLock::new();

fn prefs_mutex(path: &Path) -> Arc<Mutex<()>> {
    let map = PREFS_LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = map.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    guard
        .entry(path.to_path_buf())
        .or_insert_with(|| Arc::new(Mutex::new(())))
        .clone()
}

/// Per-account JSON preferences store located at `<data_dir>/accounts/<id>/prefs.json`.
#[derive(Debug, Clone)]
pub struct AccountPrefsStore {
    path: PathBuf,
}

impl AccountPrefsStore {
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load_all(&self) -> Result<BTreeMap<String, Value>, AccountError> {
        let lock = prefs_mutex(&self.path);
        let _guard = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        self.load_all_unlocked()
    }

    pub fn get(&self, key: &str) -> Result<Option<Value>, AccountError> {
        let map = self.load_all()?;
        Ok(map.get(key).cloned())
    }

    pub fn set(&self, key: &str, value: Value) -> Result<(), AccountError> {
        let lock = prefs_mutex(&self.path);
        let _guard = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut map = self.load_all_unlocked()?;
        map.insert(key.to_string(), value);
        self.write_all_unlocked(&map)
    }

    pub fn remove(&self, key: &str) -> Result<bool, AccountError> {
        let lock = prefs_mutex(&self.path);
        let _guard = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut map = self.load_all_unlocked()?;
        let removed = map.remove(key).is_some();
        if removed {
            self.write_all_unlocked(&map)?;
        }
        Ok(removed)
    }

    fn load_all_unlocked(&self) -> Result<BTreeMap<String, Value>, AccountError> {
        match std::fs::read_to_string(&self.path) {
            Ok(raw) => {
                if raw.trim().is_empty() {
                    return Ok(BTreeMap::new());
                }
                serde_json::from_str(&raw)
                    .map_err(|e| AccountError::Serialize(format!("decode prefs: {e}")))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(e) => Err(AccountError::Io(e)),
        }
    }

    fn write_all_unlocked(&self, map: &BTreeMap<String, Value>) -> Result<(), AccountError> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let body = serde_json::to_string_pretty(map)
            .map_err(|e| AccountError::Serialize(format!("encode prefs: {e}")))?;
        let tmp = self
            .path
            .with_extension(format!("json.tmp.{}", uuid::Uuid::new_v4()));
        std::fs::write(&tmp, body)?;
        std::fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}
