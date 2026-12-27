use std::path::{Path, PathBuf};

use crate::timestamp::now_rfc3339;
use crate::AppError;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SavedQuery {
    pub id: String,
    pub name: String,
    pub folder: Option<String>,
    pub sql: String,
    pub created_at: String,
    pub updated_at: String,
}

fn queries_path(directory: &Path) -> PathBuf {
    directory.join("saved_queries.json")
}

async fn load(directory: &Path) -> Vec<SavedQuery> {
    let path = queries_path(directory);
    let data = tokio::fs::read_to_string(&path).await.unwrap_or_default();
    serde_json::from_str(&data).unwrap_or_default()
}

async fn persist(directory: &Path, queries: &[SavedQuery]) -> Result<(), AppError> {
    let path = queries_path(directory);
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let data = serde_json::to_string_pretty(queries)?;
    tokio::fs::write(&path, data).await?;
    Ok(())
}
pub async fn save_query(
    directory: &Path,
    id: Option<String>,
    name: String,
    folder: Option<String>,
    sql: String,
) -> Result<String, AppError> {
    let mut queries = load(directory).await;
    let now = now_rfc3339();

    if let Some(existing_id) = id {
        if let Some(q) = queries.iter_mut().find(|q| q.id == existing_id) {
            q.name = name;
            q.folder = folder;
            q.sql = sql;
            q.updated_at = now;
            let ret_id = q.id.clone();
            persist(directory, &queries).await?;
            return Ok(ret_id);
        }
    }

    let new_id = Uuid::new_v4().to_string();
    queries.push(SavedQuery {
        id: new_id.clone(),
        name,
        folder,
        sql,
        created_at: now.clone(),
        updated_at: now,
    });
    persist(directory, &queries).await?;
    Ok(new_id)
}
pub async fn list_saved_queries(directory: &Path) -> Result<Vec<SavedQuery>, AppError> {
    Ok(load(directory).await)
}
pub async fn get_saved_query(directory: &Path, id: String) -> Result<SavedQuery, AppError> {
    load(directory)
        .await
        .into_iter()
        .find(|q| q.id == id)
        .ok_or_else(|| AppError::Internal(format!("Query not found: {id}")))
}
pub async fn delete_saved_query(directory: &Path, id: String) -> Result<(), AppError> {
    let mut queries = load(directory).await;
    let before = queries.len();
    queries.retain(|q| q.id != id);
    if queries.len() == before {
        return Err(AppError::Internal(format!("Query not found: {id}")));
    }
    persist(directory, &queries).await?;
    Ok(())
}
