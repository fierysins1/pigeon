use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::models::{Collection, Environment, HistoryEntry, MAX_HISTORY_ENTRIES};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceState {
    pub active_environment_id: Option<String>,
    pub selected_collection_id: Option<String>,
    pub selected_request_id: Option<String>,
}

pub struct LoadedData {
    pub collections: Vec<Collection>,
    pub environments: Vec<Environment>,
    pub workspace: WorkspaceState,
    pub history: Vec<HistoryEntry>,
}

/// Persists collections, environments, history, and workspace state as human-readable,
/// Git-friendly `.json` files under a local `data/` directory.
pub struct Storage {
    base_dir: PathBuf,
}

impl Storage {
    pub fn new(base_dir: impl Into<PathBuf>) -> Self {
        Self {
            base_dir: base_dir.into(),
        }
    }

    pub fn default_local() -> Self {
        Self::new(PathBuf::from("data"))
    }

    fn collections_dir(&self) -> PathBuf {
        self.base_dir.join("collections")
    }

    fn environments_dir(&self) -> PathBuf {
        self.base_dir.join("environments")
    }

    fn workspace_file(&self) -> PathBuf {
        self.base_dir.join("workspace.json")
    }

    fn history_file(&self) -> PathBuf {
        self.base_dir.join("history.json")
    }

    pub fn ensure_dirs(&self) -> Result<(), String> {
        fs::create_dir_all(self.collections_dir())
            .map_err(|e| format!("Failed to create collections directory: {e}"))?;
        fs::create_dir_all(self.environments_dir())
            .map_err(|e| format!("Failed to create environments directory: {e}"))?;
        Ok(())
    }

    pub fn load_all(&self) -> LoadedData {
        let _ = self.ensure_dirs();

        let mut collections = load_json_dir::<Collection>(&self.collections_dir());
        let mut environments = load_json_dir::<Environment>(&self.environments_dir());

        let mut workspace = fs::read_to_string(self.workspace_file())
            .ok()
            .and_then(|raw| serde_json::from_str::<WorkspaceState>(&raw).ok())
            .unwrap_or_default();

        let mut history = fs::read_to_string(self.history_file())
            .ok()
            .and_then(|raw| serde_json::from_str::<Vec<HistoryEntry>>(&raw).ok())
            .unwrap_or_default();
        if history.len() > MAX_HISTORY_ENTRIES {
            history.truncate(MAX_HISTORY_ENTRIES);
        }

        let mut seeded = false;
        if collections.is_empty() {
            collections.push(Collection::sample_default());
            seeded = true;
        }
        if environments.is_empty() {
            let env = Environment::sample_default();
            if workspace.active_environment_id.is_none() {
                workspace.active_environment_id = Some(env.id.clone());
            }
            environments.push(env);
            seeded = true;
        }

        collections.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then(a.id.cmp(&b.id))
        });
        environments.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then(a.id.cmp(&b.id))
        });

        if seeded {
            let _ = self.save_all(&collections, &environments, &workspace);
        }

        LoadedData {
            collections,
            environments,
            workspace,
            history,
        }
    }

    pub fn save_all(
        &self,
        collections: &[Collection],
        environments: &[Environment],
        workspace: &WorkspaceState,
    ) -> Result<(), String> {
        self.ensure_dirs()?;

        save_json_dir(&self.collections_dir(), collections, |c| {
            sanitize_filename(&c.id)
        })?;

        save_json_dir(&self.environments_dir(), environments, |e| {
            sanitize_filename(&e.id)
        })?;

        let ws_json = serde_json::to_string_pretty(workspace)
            .map_err(|e| format!("Failed to serialize workspace state: {e}"))?;
        fs::write(self.workspace_file(), format!("{ws_json}\n"))
            .map_err(|e| format!("Failed to write workspace.json: {e}"))?;

        Ok(())
    }

    pub fn save_history(&self, history: &[HistoryEntry]) -> Result<(), String> {
        self.ensure_dirs()?;
        let capped = &history[..history.len().min(MAX_HISTORY_ENTRIES)];
        let json = serde_json::to_string_pretty(capped)
            .map_err(|e| format!("Failed to serialize history.json: {e}"))?;
        fs::write(self.history_file(), format!("{json}\n"))
            .map_err(|e| format!("Failed to write history.json: {e}"))?;
        Ok(())
    }
}

fn sanitize_filename(id: &str) -> String {
    let cleaned: String = id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "item".to_string()
    } else {
        cleaned
    }
}

fn load_json_dir<T: for<'de> Deserialize<'de>>(dir: &Path) -> Vec<T> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut items = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        if let Ok(contents) = fs::read_to_string(&path)
            && let Ok(parsed) = serde_json::from_str::<T>(&contents)
        {
            items.push(parsed);
        }
    }
    items
}

fn save_json_dir<T: Serialize>(
    dir: &Path,
    items: &[T],
    filename_fn: impl Fn(&T) -> String,
) -> Result<(), String> {
    let mut keep_files = HashSet::new();

    for item in items {
        let stem = filename_fn(item);
        let file_name = format!("{stem}.json");
        let path = dir.join(&file_name);
        let pretty = serde_json::to_string_pretty(item)
            .map_err(|e| format!("Failed to serialize {file_name}: {e}"))?;
        fs::write(&path, format!("{pretty}\n"))
            .map_err(|e| format!("Failed to write {}: {e}", path.display()))?;
        keep_files.insert(file_name);
    }

    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            if let Some(name) = path.file_name().and_then(|n| n.to_str())
                && !keep_files.contains(name)
            {
                let _ = fs::remove_file(path);
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ApiRequest, ApiResponse, HttpMethod, KeyValue, push_history_entry};

    #[test]
    fn roundtrip_save_and_load() {
        let temp_dir = std::env::temp_dir().join(format!(
            "pigeon_storage_test_{}",
            crate::models::generate_id("tmp")
        ));
        let storage = Storage::new(&temp_dir);

        let mut col = Collection::new("My API");
        let mut req = ApiRequest::new("Health Check");
        req.method = HttpMethod::POST;
        req.url = "{{BASE}}/health".into();
        req.params.push(KeyValue::new("verbose", "true"));
        req.body = "{\"ping\":true}".into();
        col.requests.push(req.clone());

        let mut env = Environment::new("Local");
        env.variables
            .push(KeyValue::new("BASE", "http://127.0.0.1:8080"));

        let ws = WorkspaceState {
            active_environment_id: Some(env.id.clone()),
            selected_collection_id: Some(col.id.clone()),
            selected_request_id: Some(req.id.clone()),
        };

        let mut history = Vec::new();
        push_history_entry(
            &mut history,
            HistoryEntry::from_execution(
                req.clone(),
                &ApiResponse {
                    status: 200,
                    duration_ms: 42,
                    size_bytes: 12,
                    headers: Vec::new(),
                    body: "{\"ok\":true}".into(),
                    error: None,
                },
            ),
        );

        storage
            .save_all(&[col.clone()], &[env.clone()], &ws)
            .expect("save should succeed");
        storage
            .save_history(&history)
            .expect("save_history should succeed");

        let loaded = storage.load_all();
        assert_eq!(loaded.collections.len(), 1);
        assert_eq!(loaded.collections[0], col);
        assert_eq!(loaded.environments.len(), 1);
        assert_eq!(loaded.environments[0], env);
        assert_eq!(loaded.workspace.active_environment_id, Some(env.id));
        assert_eq!(loaded.history.len(), 1);
        assert_eq!(loaded.history[0].status, Some(200));

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
