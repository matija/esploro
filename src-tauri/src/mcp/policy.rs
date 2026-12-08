use crate::AppError;
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpPolicy {
    pub version: u32,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub permitted_connection_ids: Vec<String>,
    #[serde(default)]
    pub local_launch_enabled: bool,
    #[serde(default)]
    pub revision: Option<String>,
}

impl Default for McpPolicy {
    fn default() -> Self {
        Self {
            version: 2,
            enabled: false,
            permitted_connection_ids: Vec::new(),
            local_launch_enabled: false,
            revision: None,
        }
    }
}

impl McpPolicy {
    pub(super) fn permits(&self, id: &str) -> bool {
        self.enabled
            && self
                .permitted_connection_ids
                .iter()
                .any(|allowed| allowed == id)
    }
}

pub(super) fn read_policy(path: &Path) -> Option<McpPolicy> {
    let bytes = std::fs::read(path).ok()?;
    let mut policy: McpPolicy = serde_json::from_slice(&bytes).ok()?;
    if policy.permitted_connection_ids.iter().any(String::is_empty) {
        return None;
    }
    match policy.version {
        1 => {
            policy.local_launch_enabled = false;
            policy.revision = None;
        }
        2 => {
            uuid::Uuid::parse_str(policy.revision.as_deref()?).ok()?;
        }
        _ => return None,
    }
    Some(policy)
}

pub struct PolicyStore {
    path: PathBuf,
    policy: Mutex<McpPolicy>,
}

impl PolicyStore {
    pub fn open(path: PathBuf) -> Self {
        Self {
            policy: Mutex::new(read_policy(&path).unwrap_or_default()),
            path,
        }
    }

    pub fn get(&self) -> McpPolicy {
        self.policy.lock().unwrap().clone()
    }

    pub fn permits(&self, connection_id: &str) -> bool {
        self.policy.lock().unwrap().permits(connection_id)
    }

    pub fn save(&self, next: McpPolicy) -> Result<(), AppError> {
        self.update(|policy| *policy = next)
    }

    pub fn update(&self, change: impl FnOnce(&mut McpPolicy)) -> Result<(), AppError> {
        let mut policy = self.policy.lock().unwrap();
        let mut next = policy.clone();
        change(&mut next);
        if !matches!(next.version, 1 | 2)
            || next.permitted_connection_ids.iter().any(String::is_empty)
        {
            return Err(AppError::Validation("Invalid MCP policy".into()));
        }
        next.version = 2;
        next.revision = Some(uuid::Uuid::new_v4().to_string());
        let parent = self.path.parent().unwrap();
        std::fs::create_dir_all(parent)?;
        let temporary = parent.join(format!(".mcp-policy-{}.tmp", uuid::Uuid::new_v4()));
        let result = (|| -> Result<(), AppError> {
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            serde_json::to_writer(&mut file, &next)?;
            file.sync_all()?;
            std::fs::rename(&temporary, &self.path)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&temporary);
            *policy = read_policy(&self.path).unwrap_or_default();
        }
        result?;
        *policy = next;
        Ok(())
    }
}
