use super::{json_len, validate_sql, SqlDialect, MAX_RESULT_PAYLOAD_BYTES, MAX_RESULT_ROWS};
use crate::{AppError, DriverSession};
use futures_util::{pin_mut, TryStreamExt};
use mysql_async::prelude::Queryable;
use serde_json::{json, Value};

struct Output {
    value: Value,
    bytes: usize,
}

impl Output {
    fn new() -> Self {
        let value = json!({"columns":[],"rows":[],"truncated":false,"truncationReasons":[],"omittedValues":0});
        Self {
            bytes: json_len(&value),
            value,
        }
    }

    fn truncate(&mut self, reason: &str) {
        self.value["truncated"] = json!(true);
        let reasons = self.value["truncationReasons"].as_array_mut().unwrap();
        if !reasons.contains(&json!(reason)) {
            reasons.push(json!(reason));
            self.bytes = json_len(&self.value);
        }
    }

    fn columns(&mut self, names: impl Iterator<Item = String>) -> bool {
        let mut bytes = 256;
        for name in names {
            let name = Value::String(name);
            bytes += json_len(&name) + 1;
            if bytes > MAX_RESULT_PAYLOAD_BYTES {
                self.value["columns"] = json!([]);
                self.truncate("payloadLimit");
                return false;
            }
            self.value["columns"].as_array_mut().unwrap().push(name);
        }
        self.bytes = json_len(&self.value);
        true
    }

    fn row(&mut self, cells: impl Iterator<Item = Value>) -> bool {
        let row_count = self.value["rows"].as_array().unwrap().len();
        if row_count == MAX_RESULT_ROWS {
            self.truncate("rowLimit");
            return false;
        }
        let mut row = Vec::new();
        let mut omitted = 0;
        let available = MAX_RESULT_PAYLOAD_BYTES - 256;
        let initial_bytes = self.bytes;
        let mut cell_bytes = 0;
        for mut cell in cells {
            let mut size = json_len(&cell);
            if cell.get("omitted") == Some(&Value::Bool(true))
                || size > MAX_RESULT_PAYLOAD_BYTES - 1024
            {
                cell = json!({"omitted":true,"reason":"valueTooLarge"});
                size = json_len(&cell);
                omitted += 1;
                self.truncate("oversizedValue");
            }
            cell_bytes += size + 1;
            if initial_bytes + cell_bytes > available {
                self.truncate("payloadLimit");
                return false;
            }
            row.push(cell);
        }
        let row_bytes = 2 + cell_bytes - usize::from(!row.is_empty()) + usize::from(row_count > 0);
        if self.bytes + row_bytes > available {
            self.truncate("payloadLimit");
            return false;
        }
        self.value["rows"]
            .as_array_mut()
            .unwrap()
            .push(Value::Array(row));
        self.bytes += row_bytes;
        if omitted > 0 {
            let count = &mut self.value["omittedValues"];
            let next = json!(count.as_u64().unwrap() + omitted);
            self.bytes += json_len(&next) - json_len(count);
            *count = next;
        }
        true
    }
}

fn remaining_millis(deadline: tokio::time::Instant) -> Result<u64, AppError> {
    let milliseconds = deadline
        .saturating_duration_since(tokio::time::Instant::now())
        .as_millis();
    if milliseconds == 0 {
        return Err(AppError::Connection("Query timed out".into()));
    }
    Ok(milliseconds.min(i32::MAX as u128) as u64)
}

pub async fn execute(driver: &DriverSession, sql: &str) -> Result<Value, AppError> {
    super::database_request(
        tokio::time::Instant::now() + super::QUERY_TIMEOUT,
        async |deadline| execute_until(driver, sql, deadline).await,
    )
    .await
}

pub(crate) struct PgCancellation(pub tokio_postgres::CancelToken);

impl Drop for PgCancellation {
    fn drop(&mut self) {
        let token = self.0.clone();
        crate::db::spawn_cleanup(async move {
            let _ = tokio::time::timeout(
                crate::db::RECYCLE_TIMEOUT,
                token.cancel_query(tokio_postgres::NoTls),
            )
            .await;
        });
    }
}

pub(crate) struct MysqlCancellation(pub std::sync::Arc<mysql_async::Pool>, pub u32);

impl Drop for MysqlCancellation {
    fn drop(&mut self) {
        let pool = self.0.clone();
        let id = self.1;
        crate::db::spawn_cleanup(async move {
            let _ = tokio::time::timeout(crate::db::RECYCLE_TIMEOUT, async {
                if let Ok(mut conn) = pool.get_conn().await {
                    let _ = conn.query_drop(format!("KILL CONNECTION {id}")).await;
                }
            })
            .await;
        });
    }
}

pub(crate) async fn execute_until(
    driver: &DriverSession,
    sql: &str,
    deadline: tokio::time::Instant,
) -> Result<Value, AppError> {
    validate_sql(
        sql,
        match driver {
            DriverSession::Postgres(_) => SqlDialect::Postgres,
            DriverSession::Mysql(_) => SqlDialect::Mysql,
        },
    )
    .map_err(AppError::Connection)?;
    let mut output = Output::new();
    match driver {
        DriverSession::Postgres(pool) => {
            let client = tokio::time::timeout_at(deadline, pool.get())
                .await
                .map_err(|_| AppError::Connection("Query timed out".into()))??;
            let client = deadpool_postgres::Object::take(client);
            let _cancel = PgCancellation(client.cancel_token());
            tokio::time::timeout_at(deadline, async {
                client.batch_execute("ROLLBACK").await?;
                let version: String = client.query_one("SELECT version()", &[]).await?.get(0);
                if !version.starts_with("PostgreSQL ") {
                    return Err(AppError::Connection(
                        "Unsupported server; read-only execution refused".into(),
                    ));
                }
                client
                    .batch_execute(
                        "BEGIN READ ONLY; SET LOCAL standard_conforming_strings = on; SET LOCAL client_encoding = 'UTF8'",
                    )
                    .await?;
                let lexical = client
                    .query_one(
                        "SELECT current_setting('standard_conforming_strings'), current_setting('client_encoding')",
                        &[],
                    )
                    .await?;
                if lexical.get::<_, String>(0) != "on" || lexical.get::<_, String>(1) != "UTF8" {
                    return Err(AppError::Connection(
                        "SQL session settings do not match the validator; query refused".into(),
                    ));
                }
                let milliseconds = remaining_millis(deadline)?;
                client
                    .batch_execute(&format!(
                        "SET LOCAL statement_timeout = {milliseconds}; SET LOCAL lock_timeout = {milliseconds}"
                    ))
                    .await?;
                {
                    let stream = client.simple_query_raw(sql).await?;
                    pin_mut!(stream);
                    while let Some(message) = stream.try_next().await? {
                        if let tokio_postgres::SimpleQueryMessage::RowDescription(columns) =
                            &message
                        {
                            if !output.columns(columns.iter().map(|c| c.name().to_string())) {
                                return Ok(());
                            }
                        }
                        if let tokio_postgres::SimpleQueryMessage::Row(row) = message {
                            let cells = (0..row.len()).map(|i| {
                                if row
                                    .get(i)
                                    .is_some_and(|s| s.len() > MAX_RESULT_PAYLOAD_BYTES - 1024)
                                {
                                    json!({"omitted":true,"reason":"valueTooLarge"})
                                } else {
                                    serde_json::to_value(crate::db::pg_text_value(row.get(i)))
                                        .unwrap()
                                }
                            });
                            if !output.row(cells) {
                                return Ok(());
                            }
                        }
                    }
                }
                client.batch_execute("ROLLBACK").await?;
                Ok::<_, AppError>(())
            })
            .await
            .map_err(|_| AppError::Connection("Query timed out; connection discarded".into()))??;
        }
        DriverSession::Mysql(pool) => {
            let conn = tokio::time::timeout_at(deadline, crate::db::mysql_conn(pool))
                .await
                .map_err(|_| AppError::Connection("Query timed out".into()))??;
            let mut isolated = crate::db::IsolatedMysql(Some(conn));
            let conn = isolated.0.as_mut().unwrap();
            let _cancel = MysqlCancellation(pool.clone(), conn.id());
            let result = tokio::time::timeout_at(deadline, async {
                conn.query_drop("ROLLBACK").await?;
                let (version, comment): (String, String) = conn.query_first("SELECT VERSION(), @@version_comment").await?.ok_or_else(|| AppError::Connection("Cannot identify server".into()))?;
                let mariadb = version.contains("MariaDB");
                let numbers: Vec<u32> = version.split(['.', '-']).take(3).filter_map(|s| s.parse().ok()).collect();
                let supported = match numbers.as_slice() {
                    [major, minor, patch] if mariadb => (*major, *minor, *patch) >= (10, 1, 1),
                    [major, minor, patch] => comment.contains("MySQL") && (*major, *minor, *patch) >= (5, 7, 8),
                    _ => false,
                };
                if !supported {
                    return Err(AppError::Connection("Unsupported server; read-only execution refused".into()));
                }
                conn.query_drop("SET SESSION sql_mode = 'STRICT_ALL_TABLES'").await?;
                conn.query_drop("SET NAMES utf8mb4").await?;
                let lexical: Option<(String, String, String)> = conn.query_first(
                    "SELECT @@session.sql_mode, @@session.character_set_client, @@session.character_set_connection",
                ).await?;
                if lexical != Some(("STRICT_ALL_TABLES".into(), "utf8mb4".into(), "utf8mb4".into())) {
                    return Err(AppError::Connection("SQL session settings do not match the validator; query refused".into()));
                }
                conn.query_drop("START TRANSACTION READ ONLY").await?;
                let milliseconds = remaining_millis(deadline)?;
                conn.query_drop(format!("SET SESSION lock_wait_timeout = {}", (milliseconds / 1000).max(1))).await?;
                let limited_sql = if mariadb {
                    format!("SET STATEMENT max_statement_time = {} FOR {sql}", milliseconds as f64 / 1000.0)
                } else {
                    conn.query_drop(format!("SET SESSION max_execution_time = {milliseconds}")).await?;
                    sql.to_string()
                };
                let mut result = conn.query_iter(limited_sql).await?;
                if !output.columns(result.columns_ref().iter().map(|c| c.name_str().into_owned())) { return Ok(()); }
                while let Some(row) = result.next().await? {
                    let cells = (0..row.len()).map(|i| {
                        if matches!(row.as_ref(i), Some(mysql_async::Value::Bytes(bytes)) if bytes.len() > MAX_RESULT_PAYLOAD_BYTES - 1024) {
                            json!({"omitted":true,"reason":"valueTooLarge"})
                        } else {
                            serde_json::to_value(crate::commands::data::mysql_cell_value(&row, i)).unwrap()
                        }
                    });
                    if !output.row(cells) { return Ok(()); }
                }
                result.drop_result().await?;
                conn.query_drop("ROLLBACK").await?;
                Ok::<_, AppError>(())
            }).await;
            let _ = tokio::time::timeout(
                crate::db::RECYCLE_TIMEOUT,
                isolated.0.take().unwrap().disconnect(),
            )
            .await;
            result.map_err(|_| {
                AppError::Connection("Query timed out; connection discarded".into())
            })??;
        }
    }
    Ok(output.value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_count_matches_json_across_omissions_and_escaped_values() {
        let mut output = Output::new();
        assert!(output.columns(["\n界".into(), "\"".into()].into_iter()));
        for _ in 0..11 {
            assert!(output
                .row([json!({"t":"text","v":"\\\n界\""}), json!({"omitted":true})].into_iter()));
            assert_eq!(output.bytes, output.value.to_string().len());
        }
        assert_eq!(output.value["omittedValues"], 11);
        assert_eq!(output.value["truncationReasons"], json!(["oversizedValue"]));
    }

    #[test]
    fn payload_boundary_includes_row_brackets_and_commas() {
        for extra in [0, 1] {
            let mut output = Output::new();
            assert!(output.columns(["a".into(), "b".into()].into_iter()));
            assert!(output.row([json!(1), json!(2)].into_iter()));
            let mut expected = output.value.clone();
            expected["rows"]
                .as_array_mut()
                .unwrap()
                .push(json!(["", ""]));
            let size = MAX_RESULT_PAYLOAD_BYTES - 256 - expected.to_string().len() + extra;
            let fits = output.row(
                [
                    json!("a".repeat(size / 2)),
                    json!("b".repeat(size - size / 2)),
                ]
                .into_iter(),
            );
            assert_eq!(fits, extra == 0);
            assert_eq!(output.bytes, output.value.to_string().len());
            if fits {
                assert_eq!(output.bytes, MAX_RESULT_PAYLOAD_BYTES - 256);
            } else {
                assert_eq!(output.value["rows"], json!([[1, 2]]));
                assert_eq!(output.value["truncationReasons"], json!(["payloadLimit"]));
            }
        }
    }

    #[test]
    fn payload_counts_serialized_utf8_and_marks_omissions() {
        let mut output = Output::new();
        assert!(output.columns(["value".to_string()].into_iter()));
        assert!(output.row([json!({"t":"text","v":"\"".repeat(600_000)})].into_iter()));
        assert_eq!(output.value["rows"][0][0]["omitted"], true);
        assert_eq!(output.value["omittedValues"], 1);
        for _ in 0..100 {
            if !output.row([json!({"t":"text","v":"界".repeat(10_000)})].into_iter()) {
                break;
            }
        }
        assert!(output.value.to_string().len() <= MAX_RESULT_PAYLOAD_BYTES);
        assert!(output.value["truncationReasons"]
            .as_array()
            .unwrap()
            .contains(&json!("payloadLimit")));
    }
}
