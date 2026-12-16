pub mod activity;
mod dispatch;
pub mod lifecycle;
mod local;
pub use local::LocalDispatcher;
pub mod policy;
pub mod server;
pub use server::McpListener;
mod inspect;
pub mod query;
pub mod token;
mod tools;
pub use tools::ToolState;
#[cfg(target_os = "macos")]
pub mod stdio;
pub mod transport;

pub(crate) const POLICY_FILE: &str = "mcp_policy.json";
pub(crate) const ACTIVITY_FILE: &str = "mcp_activity.json";

use sqlparser::ast::{Expr, Query, SetExpr, Statement, TableFactor, Visit, Visitor};
use sqlparser::dialect::{Dialect, MySqlDialect, PostgreSqlDialect};
use sqlparser::parser::Parser;
use std::ops::ControlFlow;
use std::time::Duration;

pub const ENDPOINT: &str = "http://127.0.0.1:19482/mcp";
pub const HISTORY_RETENTION: usize = 20;
pub const MAX_RESULT_ROWS: usize = 1_000;
pub const MAX_RESULT_PAYLOAD_BYTES: usize = 1_000_000;
pub const QUERY_TIMEOUT: Duration = Duration::from_secs(30);
pub const MAX_CONCURRENT_QUERIES: usize = 2;

fn json_len(value: &serde_json::Value) -> usize {
    struct ByteCount(usize);

    impl std::io::Write for ByteCount {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0 += bytes.len();
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    let mut count = ByteCount(0);
    serde_json::to_writer(&mut count, value).expect("counting JSON bytes cannot fail");
    count.0
}

#[cfg(test)]
static CANCELLATION_TESTS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

static DATABASE_TOOLS: tokio::sync::Semaphore =
    tokio::sync::Semaphore::const_new(MAX_CONCURRENT_QUERIES);

pub(crate) async fn database_request<T>(
    deadline: tokio::time::Instant,
    work: impl AsyncFnOnce(tokio::time::Instant) -> Result<T, crate::AppError>,
) -> Result<T, crate::AppError> {
    let _permit = DATABASE_TOOLS.try_acquire().map_err(|_| {
        crate::AppError::Connection(
            "busy: retryable; two database tools are already running".into(),
        )
    })?;
    let result = tokio::time::timeout_at(deadline, work(deadline))
        .await
        .map_err(|_| crate::AppError::Connection("Database tool timed out".into()))?;
    if tokio::time::Instant::now() >= deadline {
        return Err(crate::AppError::Connection(
            "Database tool timed out".into(),
        ));
    }
    result
}
pub const MAX_HTTP_BODY_BYTES: usize = 128 * 1024;
pub const MAX_SQL_BYTES: usize = 64 * 1024;

pub enum SqlDialect {
    Postgres,
    Mysql,
}

pub fn validate_sql(sql: &str, dialect: SqlDialect) -> Result<(), String> {
    if sql.contains("/*!") || sql.contains("/*M!") {
        return Err("Executable comments are not allowed".into());
    }
    if sql.len() > MAX_SQL_BYTES {
        return Err("SQL exceeds 64 KiB".into());
    }
    let dialect: &dyn Dialect = match dialect {
        SqlDialect::Postgres => &PostgreSqlDialect {},
        SqlDialect::Mysql => &MySqlDialect {},
    };
    let statements = Parser::parse_sql(dialect, sql)
        .map_err(|_| "syntax: use valid SQL for the connection dialect".to_string())?;
    if statements.len() != 1 {
        return Err(if statements.is_empty() {
            "statement: provide one SELECT"
        } else {
            "multiple statements: submit exactly one SELECT"
        }
        .into());
    }
    match statements.visit(&mut ReadOnly) {
        ControlFlow::Continue(()) => Ok(()),
        ControlFlow::Break(reason) => Err(reason.into()),
    }
}

struct ReadOnly;

fn check(ok: bool) -> ControlFlow<&'static str> {
    if ok {
        ControlFlow::Continue(())
    } else {
        ControlFlow::Break("unsupported expression: simplify to the documented SELECT subset")
    }
}

fn safe_body(body: &SetExpr) -> bool {
    match body {
        SetExpr::Select(s) => {
            s.into.is_none() && s.lateral_views.is_empty() && s.connect_by.is_none()
        }
        SetExpr::Query(_) => true,
        SetExpr::SetOperation { left, right, .. } => safe_body(left) && safe_body(right),
        _ => false,
    }
}

impl Visitor for ReadOnly {
    type Break = &'static str;

    fn pre_visit_statement(&mut self, statement: &Statement) -> ControlFlow<&'static str> {
        if !matches!(statement, Statement::Query(_)) {
            return ControlFlow::Break("statement: only read-only SELECT queries are supported");
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<&'static str> {
        if !query.locks.is_empty() {
            return ControlFlow::Break("locks: remove FOR UPDATE, FOR SHARE or LOCK IN SHARE MODE");
        }
        check(
            safe_body(&query.body)
                && query.locks.is_empty()
                && query.for_clause.is_none()
                && query.settings.is_none()
                && query.format_clause.is_none()
                && query.pipe_operators.is_empty(),
        )
    }

    fn pre_visit_table_factor(&mut self, table: &TableFactor) -> ControlFlow<&'static str> {
        if matches!(
            table,
            TableFactor::Table { args: Some(_), .. }
                | TableFactor::TableFunction { .. }
                | TableFactor::Function { .. }
        ) {
            return ControlFlow::Break("functions: use only documented unqualified scalar or aggregate functions, not table functions");
        }
        check(match table {
            TableFactor::Table {
                args,
                with_hints,
                version,
                json_path,
                sample,
                ..
            } => {
                args.is_none()
                    && with_hints.is_empty()
                    && version.is_none()
                    && json_path.is_none()
                    && sample.is_none()
            }
            TableFactor::Derived { .. } | TableFactor::NestedJoin { .. } => true,
            _ => false,
        })
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<&'static str> {
        check(match expr {
            Expr::Function(f) => {
                let allowed = f.name.0.len() == 1
                    && matches!(
                        f.name.to_string().to_ascii_lowercase().as_str(),
                        "count"
                            | "sum"
                            | "avg"
                            | "min"
                            | "max"
                            | "abs"
                            | "round"
                            | "lower"
                            | "upper"
                            | "length"
                            | "coalesce"
                            | "nullif"
                    );
                if !allowed {
                    return ControlFlow::Break("functions: use only count, sum, avg, min, max, abs, round, lower, upper, length, coalesce or nullif without qualification");
                }
                allowed
            }
            Expr::Identifier(i) => !i.value.starts_with('@'),
            Expr::CompoundIdentifier(ids) => ids.iter().all(|i| !i.value.starts_with('@')),
            Expr::BinaryOp { op, .. } => !matches!(
                op,
                sqlparser::ast::BinaryOperator::Assignment
                    | sqlparser::ast::BinaryOperator::Custom(_)
                    | sqlparser::ast::BinaryOperator::PGCustomBinaryOperator(_)
            ),
            Expr::Value(_)
            | Expr::Nested(_)
            | Expr::UnaryOp { .. }
            | Expr::IsNull(_)
            | Expr::IsNotNull(_)
            | Expr::IsTrue(_)
            | Expr::IsNotTrue(_)
            | Expr::IsFalse(_)
            | Expr::IsNotFalse(_)
            | Expr::IsUnknown(_)
            | Expr::IsNotUnknown(_)
            | Expr::IsDistinctFrom(..)
            | Expr::IsNotDistinctFrom(..)
            | Expr::InList { .. }
            | Expr::InSubquery { .. }
            | Expr::Between { .. }
            | Expr::Like { .. }
            | Expr::ILike { .. }
            | Expr::Case { .. }
            | Expr::Exists { .. }
            | Expr::Subquery(_)
            | Expr::Tuple(_)
            | Expr::Wildcard(_)
            | Expr::QualifiedWildcard(..) => true,
            _ => false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_defaults_persistence_and_fail_closed_errors() {
        use policy::{McpPolicy, PolicyStore};

        let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("connections.json"), "[]").unwrap();
        let path = directory.join("mcp_policy.json");
        let store = PolicyStore::open(path.clone());
        assert_eq!(store.get(), McpPolicy::default());
        assert!(!store.permits("saved"));
        let allowed = McpPolicy {
            enabled: true,
            permitted_connection_ids: vec!["saved".into()],
            ..McpPolicy::default()
        };
        store.save(allowed.clone()).unwrap();
        let reopened = PolicyStore::open(path.clone());
        assert_eq!(reopened.get(), store.get());
        assert!(reopened.permits("saved"));
        assert!(!reopened.permits("other"));
        let persisted: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(persisted["version"], 2);
        assert_eq!(
            persisted["permittedConnectionIds"],
            serde_json::json!(["saved"])
        );
        store.save(McpPolicy::default()).unwrap();
        assert!(!PolicyStore::open(path.clone()).permits("saved"));
        for invalid in [
            "{",
            "{}",
            r#"{"version":2,"enabled":true,"permittedConnectionIds":["saved"]}"#,
            r#"{"version":2,"enabled":true,"localLaunchEnabled":true,"revision":"invalid"}"#,
            r#"{"version":3,"enabled":true,"localLaunchEnabled":true,"revision":"2cad52a2-398f-44f8-b1b6-6b32a5adff0d"}"#,
            r#"{"version":1,"enabled":"true","permittedConnectionIds":["saved"]}"#,
            r#"{"version":1,"enabled":true,"permittedConnectionIds":[""]}"#,
        ] {
            std::fs::write(&path, invalid).unwrap();
            let failed = PolicyStore::open(path.clone());
            assert_eq!(failed.get(), McpPolicy::default());
            assert!(!failed.permits("saved"));
        }
        std::fs::write(
            &path,
            r#"{"version":1,"enabled":true,"permittedConnectionIds":["saved"]}"#,
        )
        .unwrap();
        let legacy = PolicyStore::open(path.clone());
        assert!(legacy.permits("saved"));
        assert!(!legacy.get().local_launch_enabled);
        assert!(legacy.get().revision.is_none());
        legacy
            .update(|policy| policy.local_launch_enabled = true)
            .unwrap();
        assert!(legacy.permits("saved"));
        assert!(legacy.get().local_launch_enabled);
        assert_eq!(legacy.get().version, 2);
        let revision = legacy.get().revision.unwrap();
        legacy.update(|_| {}).unwrap();
        assert_ne!(legacy.get().revision.unwrap(), revision);
        store.save(allowed.clone()).unwrap();
        let mut invalid = allowed.clone();
        invalid.version = 3;
        assert!(store.save(invalid).is_err());
        assert!(store.permits("saved"));
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        assert!(!PolicyStore::open(path.clone()).permits("saved"));
        assert!(store.save(allowed.clone()).is_err());
        assert_eq!(store.get(), McpPolicy::default());
        assert!(!store.permits("saved"));
        assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 2);
        std::fs::remove_dir(&path).unwrap();
        std::fs::remove_file(directory.join("connections.json")).unwrap();
        std::fs::remove_dir(&directory).unwrap();
        std::fs::write(&directory, "blocked parent").unwrap();
        let blocked = PolicyStore::open(path);
        assert!(blocked.save(allowed).is_err());
        assert!(!blocked.permits("saved"));
        std::fs::remove_file(directory).unwrap();
    }

    #[test]
    fn policy_mutations_serialize_without_losing_fields() {
        let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let path = directory.join("mcp_policy.json");
        let store = policy::PolicyStore::open(path.clone());
        let start = std::sync::Barrier::new(3);
        std::thread::scope(|scope| {
            for change in [
                (|p| p.enabled = true) as fn(&mut policy::McpPolicy),
                |p| p.local_launch_enabled = true,
                |p| p.permitted_connection_ids.push("saved".into()),
            ] {
                let (start, store) = (&start, &store);
                scope.spawn(move || {
                    start.wait();
                    store.update(change).unwrap();
                });
            }
        });
        let reopened = policy::PolicyStore::open(path);
        assert!(reopened.permits("saved"));
        assert!(reopened.get().local_launch_enabled);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn accepts_read_queries() {
        for dialect in [SqlDialect::Postgres, SqlDialect::Mysql] {
            for sql in [
                "SELECT 1;",
                "WITH x AS (SELECT id FROM users) SELECT x.id, count(*) FROM x JOIN users u ON u.id = x.id WHERE x.id IN (SELECT id FROM users) GROUP BY x.id HAVING count(*) > 0 ORDER BY x.id LIMIT 10 OFFSET 2",
                "SELECT coalesce(lower(name), 'none'), abs(id) FROM users",
                "SELECT 1 UNION ALL SELECT 2",
            ] {
                assert!(validate_sql(sql, match dialect { SqlDialect::Postgres => SqlDialect::Postgres, SqlDialect::Mysql => SqlDialect::Mysql }).is_ok(), "{sql}");
            }
        }
    }

    #[test]
    fn rejects_unsafe_queries() {
        for sql in [
            "",
            "SELECT 1; SELECT 2",
            "DELETE FROM users",
            "INSERT INTO users VALUES (1)",
            "UPDATE users SET id = 1",
            "DROP TABLE users",
            "BEGIN",
            "COMMIT",
            "SET x = 1",
            "EXPLAIN SELECT 1",
            "CALL foo()",
            "VACUUM",
            "SELECT * INTO copy FROM users",
            "WITH x AS (DELETE FROM users RETURNING *) SELECT * FROM x",
            "WITH x AS (UPDATE users SET id = 1 RETURNING *) SELECT * FROM x",
            "SELECT * FROM users FOR UPDATE",
            "SELECT * FROM users FOR SHARE",
            "SELECT (SELECT id FROM users FOR UPDATE)",
            "SELECT pg_sleep(1)",
            "SELECT nextval('seq')",
            "SELECT custom_function()",
            "SELECT public.count(*) FROM users",
            "SELECT * FROM custom_function()",
            "SELECT count(pg_sleep(1))",
            "SELECT @x := 1",
            "SELECT 1 INTO OUTFILE '/tmp/x'",
            "SELECT 1 INTO DUMPFILE '/tmp/x'",
            "SELECT * FROM users LOCK IN SHARE MODE",
            "SELECT get_lock('x', 1)",
            "SELECT 1 /*! INTO OUTFILE '/tmp/x' */",
            "SELECT 1 /*M! INTO OUTFILE '/tmp/x' */",
        ] {
            assert!(
                validate_sql(sql, SqlDialect::Postgres).is_err(),
                "postgres: {sql}"
            );
            assert!(
                validate_sql(sql, SqlDialect::Mysql).is_err(),
                "mysql: {sql}"
            );
        }
    }

    #[test]
    fn rejection_categories_do_not_echo_input() {
        for dialect in [SqlDialect::Postgres, SqlDialect::Mysql] {
            for (sql, category) in [
                ("SELECT 'private_secret'; SELECT 2", "multiple statements:"),
                ("SELECT private_secret()", "functions:"),
                ("SELECT * FROM private_secret FOR UPDATE", "locks:"),
                (
                    "SELECT CAST('private_secret' AS INTEGER)",
                    "unsupported expression:",
                ),
                ("SELECT 'private_secret", "syntax:"),
                ("DELETE FROM private_secret", "statement:"),
            ] {
                let error = validate_sql(
                    sql,
                    match dialect {
                        SqlDialect::Postgres => SqlDialect::Postgres,
                        SqlDialect::Mysql => SqlDialect::Mysql,
                    },
                )
                .unwrap_err();
                assert!(error.starts_with(category), "{error}");
                assert!(!error.contains("private_secret"));
            }
        }
    }

    #[test]
    fn uses_database_dialects() {
        assert!(validate_sql("SELECT `id` FROM `users` LIMIT 2, 10", SqlDialect::Mysql).is_ok());
        assert!(validate_sql("SELECT `id` FROM `users`", SqlDialect::Postgres).is_err());
        assert!(validate_sql(
            "SELECT \"id\" FROM \"users\" FETCH FIRST 10 ROWS ONLY",
            SqlDialect::Postgres
        )
        .is_ok());
        assert!(validate_sql(
            "SELECT 'pg_sleep(1); DELETE FROM users'",
            SqlDialect::Postgres
        )
        .is_ok());
        assert!(validate_sql(
            "SELECT count(*) FROM (SELECT * FROM users FOR UPDATE) x",
            SqlDialect::Postgres
        )
        .is_err());
    }

    #[test]
    fn enforces_utf8_sql_limit() {
        assert!(validate_sql(
            &format!("SELECT '{}'", "é".repeat(MAX_SQL_BYTES / 2)),
            SqlDialect::Postgres
        )
        .is_err());
    }
}
