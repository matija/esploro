use std::collections::HashMap;

use esploro_core::AppError;
use esploro_core::data::{
    CellValue, DeleteRowsRequest, FilterOperator, QueryError, QueryResult, ResultColumn,
    SortDirection, TableCountResult, TableQueryRequest, TableQueryResult, UpdateRowsRequest,
};
use esploro_core::roles::{
    CreateRoleRequest, RoleMembers, RolePrivileges, RoleSchemaGrant, RoleSummary, RoleTableGrant,
};
use esploro_core::schema::{ColumnDef, FunctionSummary, SchemaObjects, TableSummary};

#[derive(Clone)]
struct DemoColumn {
    name: String,
    data_type: String,
    nullable: bool,
    primary_key: bool,
    is_enum: bool,
    default: Option<String>,
}

struct DemoTable {
    schema: String,
    name: String,
    columns: Vec<DemoColumn>,
    rows: Vec<Vec<CellValue>>,
    is_view: bool,
}

pub struct DemoDb {
    tables: Vec<DemoTable>,
    schemas: Vec<String>,
    roles: Vec<RoleSummary>,
    role_members: HashMap<String, RoleMembers>,
    created_roles: Vec<String>,
}

const SCHEMA: &str = "shop";
const PUBLIC: &str = "public";

fn col(name: &str, data_type: &str, nullable: bool, pk: bool) -> DemoColumn {
    DemoColumn {
        name: name.into(),
        data_type: data_type.into(),
        nullable,
        primary_key: pk,
        is_enum: false,
        default: None,
    }
}

fn enum_col(name: &str, values: &[&str]) -> DemoColumn {
    DemoColumn {
        name: name.into(),
        data_type: "varchar".into(),
        nullable: false,
        primary_key: false,
        is_enum: true,
        default: Some(values.join(",")),
    }
}

fn uuid_at(n: u64) -> String {
    let a = 0x3f2a6d91u64.wrapping_add(n.wrapping_mul(0x9e3779b97f4a7c15));
    let b = 0x8d4f9c22u64.wrapping_add(n.wrapping_mul(0xbf58476d1ce4e5b9));
    let hi = (a >> 16) as u32;
    let mid = (a & 0xffff) as u16;
    let mid2 = (b >> 48) as u16;
    let lo = (b >> 16) & 0xffff_ffff_ffff;
    format!(
        "{:08x}-{:04x}-4{:03x}-8{:03x}-{:012x}",
        hi,
        mid,
        mid2 & 0x0fff,
        ((b >> 32) as u16) & 0x0fff,
        lo
    )
}

fn person_name(i: u64) -> &'static str {
    const NAMES: [&str; 20] = [
        "emma.white",
        "liam.baker",
        "olivia.harris",
        "noah.clark",
        "ava.walker",
        "william.young",
        "sophia.king",
        "james.wright",
        "isabella.scott",
        "benjamin.adams",
        "mia.nelson",
        "lucas.carter",
        "amelia.bell",
        "henry.cooper",
        "charlotte.reed",
        "jack.mitchell",
        "harper.patel",
        "elijah.turner",
        "luna.phillips",
        "levi.campbell",
    ];
    NAMES[(i as usize) % NAMES.len()]
}

fn note_for(i: u64) -> &'static str {
    const NOTES: [&str; 10] = [
        "Awaiting payment",
        "Dispatched with tracking",
        "Processing order",
        "Delivered to customer",
        "Payment verification",
        "Left our warehouse",
        "Customer updated address",
        "Tracking number sent",
        "Packed and ready",
        "Contact customer",
    ];
    NOTES[(i as usize) % NOTES.len()]
}

impl DemoDb {
    pub fn new() -> Self {
        let mut tables = Vec::new();

        let customer_cols = vec![
            col("customer_id", "uuid", false, true),
            col("email", "varchar", false, false),
            col("full_name", "varchar", false, false),
            col("plan", "varchar", false, false),
            col("is_active", "boolean", false, false),
            col("created_at", "timestamptz", false, false),
        ];
        let mut customers = Vec::new();
        for i in 0..48u64 {
            customers.push(vec![
                CellValue::Text(uuid_at(100 + i)),
                CellValue::Text(format!("{}@example.test", person_name(i))),
                CellValue::Text(format!(
                    "{} {}",
                    title_case(person_name(i).split('.').next().unwrap_or("")),
                    title_case(person_name(i).split('.').nth(1).unwrap_or(""))
                )),
                CellValue::Text(["free", "plus", "pro"][(i % 3) as usize].into()),
                CellValue::Bool(i % 5 != 0),
                CellValue::Text(format!(
                    "2026-0{}-{:02} 09:{:02}:00+00",
                    1 + i % 9,
                    10 + i % 45,
                    i % 60
                )),
            ]);
        }
        tables.push(DemoTable {
            schema: SCHEMA.into(),
            name: "customers".into(),
            columns: customer_cols,
            rows: customers,
            is_view: false,
        });

        let order_cols = vec![
            col("order_id", "uuid", false, true),
            col("customer_id", "uuid", false, false),
            col("contact", "varchar", false, false),
            enum_col(
                "order_status",
                &["PENDING", "SHIPPED", "DELIVERED", "CANCELLED"],
            ),
            col("note", "varchar", true, false),
            col("total", "numeric", false, false),
            col("shipped_at", "timestamptz", true, false),
            col("created_at", "timestamptz", false, false),
        ];
        let mut orders = Vec::with_capacity(120);
        for i in 0..120u64 {
            let status = if i % 3 == 0 { "PENDING" } else { "SHIPPED" };
            let customer = 100 + (i % 48);
            orders.push(vec![
                CellValue::Text(uuid_at(1000 + i)),
                CellValue::Text(uuid_at(customer)),
                CellValue::Text(format!("{}@example.test", person_name(i % 48))),
                CellValue::Text(status.into()),
                if i % 7 == 6 {
                    CellValue::Null
                } else {
                    CellValue::Text(note_for(i).into())
                },
                CellValue::Float(((i * 37 + 61) % 900) as f64 / 4.0 + 19.99),
                if status == "SHIPPED" {
                    CellValue::Text(format!("2026-03-{:02} 14:{:02}:00+00", 1 + i % 27, i % 60))
                } else {
                    CellValue::Null
                },
                CellValue::Text(format!("2026-03-{:02} 10:{:02}:00+00", 1 + i % 27, i % 60)),
            ]);
        }
        tables.push(DemoTable {
            schema: SCHEMA.into(),
            name: "orders".into(),
            columns: order_cols,
            rows: orders,
            is_view: false,
        });

        let categories_cols = vec![
            col("category_id", "integer", false, true),
            col("name", "varchar", false, false),
            col("slug", "varchar", false, false),
            col("created_at", "timestamptz", false, false),
        ];
        let category_names = [
            "Accessories",
            "Audio",
            "Bags",
            "Desk",
            "Lighting",
            "Office",
            "Outdoor",
            "Storage",
            "Stationery",
            "Travel",
            "Wearables",
            "Workspace",
        ];
        let mut categories = Vec::new();
        for (i, name) in category_names.iter().enumerate() {
            categories.push(vec![
                CellValue::Int(i as i64 + 1),
                CellValue::Text((*name).into()),
                CellValue::Text(name.to_lowercase()),
                CellValue::Text(format!("2025-11-{:02} 08:00:00+00", i + 1)),
            ]);
        }
        tables.push(DemoTable {
            schema: SCHEMA.into(),
            name: "categories".into(),
            columns: categories_cols,
            rows: categories,
            is_view: false,
        });

        let product_cols = vec![
            col("product_id", "integer", false, true),
            col("category_id", "integer", false, false),
            col("sku", "varchar", false, false),
            col("name", "varchar", false, false),
            col("price", "numeric", false, false),
            col("in_stock", "boolean", false, false),
            col("created_at", "timestamptz", false, false),
        ];
        let product_names = [
            "Merino Wool Throw",
            "Ceramic Pour-Over",
            "Walnut Desk Tray",
            "Linen Notebook",
            "Brass Task Lamp",
            "Canvas Tote",
            "Stoneware Mug",
            "Leather Card Case",
            "Oak Monitor Stand",
            "Cotton Apron",
            "Glass Carafe",
            "Steel Pen",
        ];
        let mut products = Vec::new();
        for (i, name) in product_names.iter().enumerate() {
            products.push(vec![
                CellValue::Int(i as i64 + 1),
                CellValue::Int((i % category_names.len()) as i64 + 1),
                CellValue::Text(format!("SKU-{:04}", 1200 + i * 7)),
                CellValue::Text((*name).into()),
                CellValue::Float(12.5 + (i as f64) * 7.25),
                CellValue::Bool(i % 4 != 3),
                CellValue::Text(format!("2025-12-{:02} 09:00:00+00", i + 1)),
            ]);
        }
        tables.push(DemoTable {
            schema: SCHEMA.into(),
            name: "products".into(),
            columns: product_cols,
            rows: products,
            is_view: false,
        });

        let item_cols = vec![
            col("order_item_id", "integer", false, true),
            col("order_id", "uuid", false, false),
            col("product_id", "integer", false, false),
            col("quantity", "integer", false, false),
            col("unit_price", "numeric", false, false),
        ];
        let mut items = Vec::new();
        for i in 0..240u64 {
            items.push(vec![
                CellValue::Int(i as i64 + 1),
                CellValue::Text(uuid_at(1000 + (i % 120))),
                CellValue::Int((i % 12) as i64 + 1),
                CellValue::Int((i % 4) as i64 + 1),
                CellValue::Float(12.5 + (i % 12) as f64 * 7.25),
            ]);
        }
        tables.push(DemoTable {
            schema: SCHEMA.into(),
            name: "order_items".into(),
            columns: item_cols,
            rows: items,
            is_view: false,
        });

        tables.push(DemoTable {
            schema: SCHEMA.into(),
            name: "recent_orders".into(),
            columns: vec![
                col("order_id", "uuid", false, true),
                col("contact", "varchar", false, false),
                enum_col("order_status", &["PENDING", "SHIPPED"]),
                col("total", "numeric", false, false),
                col("created_at", "timestamptz", false, false),
            ],
            rows: (0..12u64)
                .map(|i| {
                    vec![
                        CellValue::Text(uuid_at(1000 + i)),
                        CellValue::Text(format!("{}@example.test", person_name(i % 48))),
                        CellValue::Text(if i % 3 == 0 { "PENDING" } else { "SHIPPED" }.into()),
                        CellValue::Float(((i * 37 + 61) % 900) as f64 / 4.0 + 19.99),
                        CellValue::Text(format!("2026-03-{:02} 10:00:00+00", 1 + i)),
                    ]
                })
                .collect(),
            is_view: true,
        });

        tables.push(DemoTable {
            schema: PUBLIC.into(),
            name: "app_settings".into(),
            columns: vec![
                col("key", "varchar", false, true),
                col("value", "varchar", false, false),
                col("updated_at", "timestamptz", false, false),
            ],
            rows: vec![
                vec![
                    CellValue::Text("storefront.currency".into()),
                    CellValue::Text("EUR".into()),
                    CellValue::Text("2026-03-01 08:00:00+00".into()),
                ],
                vec![
                    CellValue::Text("storefront.locale".into()),
                    CellValue::Text("en-GB".into()),
                    CellValue::Text("2026-03-02 08:00:00+00".into()),
                ],
                vec![
                    CellValue::Text("orders.auto_capture".into()),
                    CellValue::Bool(true),
                    CellValue::Text("2026-03-03 08:00:00+00".into()),
                ],
            ],
            is_view: false,
        });

        let owner = RoleSummary {
            name: "app_owner".into(),
            is_superuser: false,
            inherit: true,
            create_role: false,
            create_db: false,
            can_login: true,
            replication: false,
            bypass_rls: false,
            conn_limit: 20,
            valid_until: None,
        };
        let readonly = RoleSummary {
            name: "app_readonly".into(),
            is_superuser: false,
            inherit: true,
            create_role: false,
            create_db: false,
            can_login: true,
            replication: false,
            bypass_rls: false,
            conn_limit: 10,
            valid_until: None,
        };
        let analytics = RoleSummary {
            name: "analytics".into(),
            is_superuser: false,
            inherit: true,
            create_role: false,
            create_db: false,
            can_login: false,
            replication: false,
            bypass_rls: false,
            conn_limit: -1,
            valid_until: None,
        };
        let mut role_members = HashMap::new();
        role_members.insert(
            "app_owner".into(),
            RoleMembers {
                member_of: vec!["app_readonly".into()],
                members: vec!["analytics".into()],
            },
        );
        role_members.insert(
            "app_readonly".into(),
            RoleMembers {
                member_of: vec![],
                members: vec!["app_owner".into()],
            },
        );
        role_members.insert(
            "analytics".into(),
            RoleMembers {
                member_of: vec!["app_owner".into()],
                members: vec![],
            },
        );

        Self {
            tables,
            schemas: vec![SCHEMA.into(), PUBLIC.into()],
            roles: vec![owner, readonly, analytics],
            role_members,
            created_roles: Vec::new(),
        }
    }

    pub fn label() -> &'static str {
        "Atelier Demo"
    }

    pub fn database() -> &'static str {
        "atelier_demo"
    }

    pub fn profile() -> esploro_core::ConnectionProfile {
        esploro_core::ConnectionProfile {
            id: "demo".into(),
            display_name: Self::label().into(),
            color: Some("green".into()),
            folder: None,
            driver: esploro_core::DbDriver::Postgres,
            host: None,
            port: 0,
            socket_path: None,
            database: Self::database().into(),
            username: "demo".into(),
            ssl_mode: esploro_core::SslMode::Disable,
            pool_max_connections: 0,
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    pub fn schemas(&self) -> Vec<String> {
        self.schemas.clone()
    }

    fn table(&self, schema: &str, table: &str) -> Option<&DemoTable> {
        self.tables
            .iter()
            .find(|t| t.schema == schema && t.name == table)
    }

    fn table_mut(&mut self, schema: &str, table: &str) -> Option<&mut DemoTable> {
        self.tables
            .iter_mut()
            .find(|t| t.schema == schema && t.name == table)
    }

    pub fn objects(&self, schema: &str) -> SchemaObjects {
        let mut tables = Vec::new();
        let mut views = Vec::new();
        for t in self.tables.iter().filter(|t| t.schema == schema) {
            if t.is_view {
                views.push(t.name.clone());
            } else {
                tables.push(TableSummary {
                    name: t.name.clone(),
                    estimated_row_count: Some(t.rows.len() as i64),
                });
            }
        }
        tables.sort_by(|a, b| a.name.cmp(&b.name));
        views.sort();
        let sequences = if schema == SCHEMA {
            vec!["order_number_seq".into()]
        } else {
            vec![]
        };
        SchemaObjects {
            tables,
            views,
            sequences,
            functions: vec![FunctionSummary {
                name: "order_total".into(),
                result_type: "numeric".into(),
            }],
        }
    }

    pub fn columns(&self, schema: &str, table: &str) -> Vec<ColumnDef> {
        self.table(schema, table)
            .map(|t| {
                t.columns
                    .iter()
                    .map(|c| ColumnDef {
                        name: c.name.clone(),
                        data_type: c.data_type.clone(),
                        is_nullable: c.nullable,
                        column_default: c.default.clone(),
                        is_primary_key: c.primary_key,
                        is_foreign_key: false,
                        foreign_key_ref: None,
                        is_enum: c.is_enum,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn result_columns(t: &DemoTable) -> Vec<ResultColumn> {
        t.columns
            .iter()
            .map(|c| ResultColumn {
                name: c.name.clone(),
                data_type: c.data_type.clone(),
                is_nullable: c.nullable,
                is_primary_key: c.primary_key,
                is_foreign_key: false,
                is_enum: c.is_enum,
            })
            .collect()
    }

    fn filtered_indices(&self, t: &DemoTable, request: &TableQueryRequest) -> Vec<usize> {
        let mut indices: Vec<usize> = (0..t.rows.len()).collect();
        if let Some(raw) = request
            .raw_where
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            let conditions = parse_conditions(raw);
            indices.retain(|&i| {
                conditions
                    .iter()
                    .all(|c| condition_matches(&t.columns, &t.rows[i], c))
            });
        }
        for f in &request.filters {
            let Some(col_idx) = t.columns.iter().position(|c| c.name == f.column) else {
                continue;
            };
            indices.retain(|&i| {
                filter_matches(&t.rows[i][col_idx], f.operator.clone(), f.value.as_deref())
            });
        }
        if let Some(sort) = &request.sort_column
            && let Some(col_idx) = t.columns.iter().position(|c| &c.name == sort)
        {
            let desc = matches!(request.sort_direction, Some(SortDirection::Desc));
            indices.sort_by(|&a, &b| {
                let ord = compare_cells(&t.rows[a][col_idx], &t.rows[b][col_idx]);
                if desc { ord.reverse() } else { ord }
            });
        }
        indices
    }

    pub fn query_table(
        &self,
        schema: &str,
        table: &str,
        request: &TableQueryRequest,
    ) -> Result<(TableQueryResult, TableCountResult), AppError> {
        let t = self
            .table(schema, table)
            .ok_or_else(|| AppError::Validation(format!("Unknown demo table {schema}.{table}")))?;
        let indices = self.filtered_indices(t, request);
        let total = indices.len() as i64;
        let start = request.page as usize * request.page_size as usize;
        let end = (start + request.page_size as usize).min(indices.len());
        let page_indices = if start < indices.len() {
            &indices[start..end]
        } else {
            &[]
        };
        let rows = page_indices.iter().map(|&i| t.rows[i].clone()).collect();
        Ok((
            TableQueryResult {
                columns: Self::result_columns(t),
                rows,
                ctids: vec![None; page_indices.len()],
                page: request.page,
                page_size: request.page_size,
                execution_ms: 1,
                has_more: end < indices.len(),
            },
            TableCountResult {
                count: total,
                is_estimate: false,
            },
        ))
    }

    fn find_row(
        &self,
        schema: &str,
        table: &str,
        pk_conditions: &[esploro_core::data::PkCondition],
    ) -> Result<usize, AppError> {
        let t = self
            .table(schema, table)
            .ok_or_else(|| AppError::Validation(format!("Unknown demo table {schema}.{table}")))?;
        for (index, row) in t.rows.iter().enumerate() {
            let matches = pk_conditions.iter().all(|pk| {
                t.columns
                    .iter()
                    .position(|c| c.name == pk.column)
                    .and_then(|ci| row.get(ci))
                    .is_some_and(|cell| cell.display() == pk.value)
            });
            if matches {
                return Ok(index);
            }
        }
        Err(AppError::Validation("Demo row no longer exists".into()))
    }

    pub fn update_rows(&mut self, request: &UpdateRowsRequest) -> Result<(), AppError> {
        for change in &request.changes {
            let row_index =
                self.find_row(&request.schema, &request.table, &change.pk_conditions)?;
            let t = self
                .table_mut(&request.schema, &request.table)
                .ok_or_else(|| AppError::Validation("Unknown demo table".into()))?;
            for c in &change.column_changes {
                if let Some(ci) = t.columns.iter().position(|col| col.name == c.column) {
                    let next = match &c.value {
                        None => CellValue::Null,
                        Some(v) => parse_cell_value(t.columns[ci].data_type.as_str(), v),
                    };
                    t.rows[row_index][ci] = next;
                }
            }
        }
        Ok(())
    }

    pub fn delete_rows(
        &mut self,
        request: &DeleteRowsRequest,
    ) -> Result<Vec<esploro_core::data::DeleteRowResult>, AppError> {
        let mut results = Vec::new();
        for row in &request.rows {
            match self.find_row(&request.schema, &request.table, &row.pk_conditions) {
                Ok(index) => {
                    if let Some(t) = self.table_mut(&request.schema, &request.table) {
                        t.rows.remove(index);
                    }
                    results.push(esploro_core::data::DeleteRowResult {
                        sql: format!(
                            "DELETE FROM \"{schema}\".\"{table}\" -- demo row",
                            schema = request.schema,
                            table = request.table
                        ),
                        error: None,
                    });
                }
                Err(e) => results.push(esploro_core::data::DeleteRowResult {
                    sql: String::new(),
                    error: Some(e.to_string()),
                }),
            }
        }
        Ok(results)
    }

    pub fn roles(&self) -> Vec<RoleSummary> {
        self.roles.clone()
    }

    pub fn role_members(&self, name: &str) -> RoleMembers {
        self.role_members.get(name).cloned().unwrap_or(RoleMembers {
            member_of: vec![],
            members: vec![],
        })
    }

    pub fn role_privileges(&self, name: &str) -> RolePrivileges {
        if name == "app_owner" {
            RolePrivileges {
                table_grants: vec![RoleTableGrant {
                    schema: SCHEMA.into(),
                    table: "orders".into(),
                    privileges: vec![
                        "SELECT".into(),
                        "INSERT".into(),
                        "UPDATE".into(),
                        "DELETE".into(),
                    ],
                }],
                schema_grants: vec![RoleSchemaGrant {
                    schema: SCHEMA.into(),
                    privileges: vec!["USAGE".into(), "CREATE".into()],
                }],
            }
        } else if name == "app_readonly" {
            RolePrivileges {
                table_grants: vec![RoleTableGrant {
                    schema: SCHEMA.into(),
                    table: "orders".into(),
                    privileges: vec!["SELECT".into()],
                }],
                schema_grants: vec![RoleSchemaGrant {
                    schema: SCHEMA.into(),
                    privileges: vec!["USAGE".into()],
                }],
            }
        } else {
            RolePrivileges {
                table_grants: vec![],
                schema_grants: vec![],
            }
        }
    }

    pub fn create_role(&mut self, request: &CreateRoleRequest) -> Result<(), AppError> {
        if request.name.trim().is_empty() {
            return Err(AppError::Validation("Role name is required".into()));
        }
        if self.roles.iter().any(|r| r.name == request.name) {
            return Err(AppError::Validation(format!(
                "Role {} already exists",
                request.name
            )));
        }
        self.roles.push(RoleSummary {
            name: request.name.clone(),
            is_superuser: request.is_superuser.unwrap_or(false),
            inherit: request.inherit.unwrap_or(true),
            create_role: request.create_role.unwrap_or(false),
            create_db: request.create_db.unwrap_or(false),
            can_login: request.can_login.unwrap_or(false),
            replication: request.replication.unwrap_or(false),
            bypass_rls: request.bypass_rls.unwrap_or(false),
            conn_limit: request.conn_limit.unwrap_or(-1),
            valid_until: request.valid_until.clone(),
        });
        self.created_roles.push(request.name.clone());
        self.role_members.insert(
            request.name.clone(),
            RoleMembers {
                member_of: vec![],
                members: vec![],
            },
        );
        Ok(())
    }

    pub fn drop_role(&mut self, name: &str) -> Result<(), AppError> {
        if matches!(name, "app_owner" | "app_readonly" | "analytics") {
            return Err(AppError::Validation(
                "Demo built-in roles cannot be dropped".into(),
            ));
        }
        let before = self.roles.len();
        self.roles.retain(|r| r.name != name);
        self.role_members.remove(name);
        if self.roles.len() == before {
            return Err(AppError::Validation(format!("Role {name} does not exist")));
        }
        Ok(())
    }

    pub fn execute_sql(&self, sql: &str) -> Result<Vec<QueryResult>, AppError> {
        let mut results = Vec::new();
        for statement in sql.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            let result = self.eval_statement(statement);
            let failed = result.error.is_some();
            results.push(result);
            if failed {
                break;
            }
        }
        Ok(results)
    }

    fn eval_statement(&self, statement: &str) -> QueryResult {
        match self.try_select(statement) {
            Ok((columns, rows)) => QueryResult {
                columns,
                rows,
                rows_affected: None,
                execution_ms: 1,
                error: None,
            },
            Err(message) => QueryResult {
                columns: vec![],
                rows: vec![],
                rows_affected: None,
                execution_ms: 1,
                error: Some(QueryError {
                    message,
                    position: None,
                    code: None,
                }),
            },
        }
    }

    fn try_select(
        &self,
        statement: &str,
    ) -> Result<(Vec<ResultColumn>, Vec<Vec<CellValue>>), String> {
        let text = statement.trim();
        let lower = text.to_lowercase();
        if !lower.starts_with("select") {
            return Err(
                "Demo database supports SELECT statements for browsing and query practice.".into(),
            );
        }
        let body = text[6..].trim();
        let Some((select_part, rest)) = split_keyword(body, "from") else {
            let value = eval_expression(body)?;
            return Ok((
                vec![ResultColumn {
                    name: "?column?".into(),
                    data_type: match value {
                        CellValue::Int(_) => "integer".into(),
                        CellValue::Float(_) => "numeric".into(),
                        CellValue::Bool(_) => "boolean".into(),
                        _ => "text".into(),
                    },
                    is_nullable: false,
                    is_primary_key: false,
                    is_foreign_key: false,
                    is_enum: false,
                }],
                vec![vec![value]],
            ));
        };
        let (table_part, tail) = take_identifier(rest);
        let (schema, table_name) = match table_part.split_once('.') {
            Some((s, t)) => (s.to_string(), t.trim_matches('"').to_string()),
            None => (SCHEMA.to_string(), table_part.clone()),
        };
        let table = self
            .table(&schema, &table_name)
            .or_else(|| self.tables.iter().find(|t| t.name == table_name))
            .ok_or_else(|| format!("relation \"{schema}.{table_name}\" does not exist"))?;

        let (where_part, tail) = take_clause(tail, "where");
        let (order_part, tail) = take_clause(tail, "order by");
        let (limit_part, tail) = take_clause(tail, "limit");
        let (offset_part, returned_tail) = take_clause(tail, "offset");
        if !returned_tail.trim().is_empty() {
            return Err(format!(
                "Demo database could not parse \"{}\"",
                returned_tail.trim()
            ));
        }
        let conditions = where_part
            .map(|p| parse_conditions(p.trim()))
            .unwrap_or_default();
        let mut indices: Vec<usize> = (0..table.rows.len())
            .filter(|&i| {
                conditions
                    .iter()
                    .all(|c| condition_matches(&table.columns, &table.rows[i], c))
            })
            .collect();
        if let Some(order) = order_part {
            let order = order.trim();
            let lower = order.to_lowercase();
            let (col_part, desc) = if let Some(c) = lower.strip_suffix(" desc") {
                (order[..c.len()].trim(), true)
            } else if let Some(c) = lower.strip_suffix(" asc") {
                (order[..c.len()].trim(), false)
            } else {
                (order, false)
            };
            if let Some(ci) = table.columns.iter().position(|c| c.name == col_part) {
                indices.sort_by(|&a, &b| {
                    let ord = compare_cells(&table.rows[a][ci], &table.rows[b][ci]);
                    if desc { ord.reverse() } else { ord }
                });
            }
        }
        let limit: Option<usize> = limit_part.and_then(|p| p.trim().parse().ok());
        let offset: usize = offset_part.and_then(|p| p.trim().parse().ok()).unwrap_or(0);
        if offset > 0 {
            indices = indices.into_iter().skip(offset).collect();
        }
        if let Some(limit) = limit {
            indices.truncate(limit);
        }

        let selected = select_part.trim();
        if selected.eq_ignore_ascii_case("count(*)") {
            return Ok((
                vec![ResultColumn {
                    name: "count".into(),
                    data_type: "bigint".into(),
                    is_nullable: false,
                    is_primary_key: false,
                    is_foreign_key: false,
                    is_enum: false,
                }],
                vec![vec![CellValue::Int(indices.len() as i64)]],
            ));
        }

        let mut projection: Vec<usize> = Vec::new();
        if selected == "*" {
            projection = (0..table.columns.len()).collect();
        } else {
            for item in selected.split(',') {
                let name = item.split_whitespace().next().unwrap_or("");
                let ci = table
                    .columns
                    .iter()
                    .position(|c| c.name.eq_ignore_ascii_case(name))
                    .ok_or_else(|| format!("column \"{name}\" does not exist"))?;
                projection.push(ci);
            }
        }
        let columns = projection
            .iter()
            .map(|&i| ResultColumn {
                name: table.columns[i].name.clone(),
                data_type: table.columns[i].data_type.clone(),
                is_nullable: table.columns[i].nullable,
                is_primary_key: table.columns[i].primary_key,
                is_foreign_key: false,
                is_enum: table.columns[i].is_enum,
            })
            .collect();
        let rows = indices
            .iter()
            .map(|&ri| {
                projection
                    .iter()
                    .map(|&ci| table.rows[ri][ci].clone())
                    .collect()
            })
            .collect();
        Ok((columns, rows))
    }
}

fn title_case(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn eval_expression(expr: &str) -> Result<CellValue, String> {
    let e = expr.trim();
    if let Ok(n) = e.parse::<i64>() {
        return Ok(CellValue::Int(n));
    }
    if let Ok(n) = e.parse::<f64>() {
        return Ok(CellValue::Float(n));
    }
    if e.eq_ignore_ascii_case("true") {
        return Ok(CellValue::Bool(true));
    }
    if e.eq_ignore_ascii_case("false") {
        return Ok(CellValue::Bool(false));
    }
    if e.eq_ignore_ascii_case("now()") || e.eq_ignore_ascii_case("current_timestamp") {
        return Ok(CellValue::Text("2026-03-26 12:00:00+00".into()));
    }
    if e.eq_ignore_ascii_case("version()") {
        return Ok(CellValue::Text("Esploro Demo 1.0".into()));
    }
    if (e.starts_with('\'') && e.ends_with('\'')) && e.len() >= 2 {
        return Ok(CellValue::Text(e[1..e.len() - 1].replace("''", "'")));
    }
    Err("Demo database supports literals, now() and version() in SELECT".to_string())
}

fn parse_cell_value(data_type: &str, value: &str) -> CellValue {
    let lower = data_type.to_lowercase();
    if lower.contains("int") {
        value
            .parse::<i64>()
            .map(CellValue::Int)
            .unwrap_or_else(|_| CellValue::Text(value.into()))
    } else if lower.contains("numeric")
        || lower.contains("decimal")
        || lower.contains("float")
        || lower.contains("double")
    {
        value
            .parse::<f64>()
            .map(CellValue::Float)
            .unwrap_or_else(|_| CellValue::Text(value.into()))
    } else if lower.contains("bool") {
        match value.to_lowercase().as_str() {
            "true" | "t" | "1" | "yes" => CellValue::Bool(true),
            _ => CellValue::Bool(false),
        }
    } else if value.eq_ignore_ascii_case("null") {
        CellValue::Null
    } else {
        CellValue::Text(value.to_string())
    }
}

fn split_keyword<'a>(text: &'a str, keyword: &str) -> Option<(&'a str, &'a str)> {
    let lower = text.to_lowercase();
    let needle = format!(" {keyword} ");
    let pos = lower.find(&needle)?;
    Some((&text[..pos], &text[pos + needle.len()..]))
}

fn take_clause<'a>(text: &'a str, keyword: &str) -> (Option<&'a str>, &'a str) {
    let trimmed = text.trim_start();
    let lower = trimmed.to_lowercase();
    let starts = lower == keyword
        || lower
            .strip_prefix(keyword)
            .is_some_and(|r| r.starts_with(char::is_whitespace));
    if !starts {
        return (None, text);
    }
    let body_start = trimmed[keyword.len()..].trim_start();
    let lower_body = body_start.to_lowercase();
    let clauses = ["where", "order by", "limit", "offset", "group by", "having"];
    let mut cut = body_start.len();
    for other in clauses {
        if other == keyword {
            continue;
        }
        let mut search_from = 0;
        while let Some(pos) = lower_body[search_from..].find(other) {
            let abs = search_from + pos;
            let before_ok = abs == 0
                || lower_body[..abs]
                    .chars()
                    .next_back()
                    .is_some_and(char::is_whitespace);
            let after_ok = lower_body[abs + other.len()..]
                .chars()
                .next()
                .is_none_or(char::is_whitespace);
            if before_ok && after_ok {
                if abs < cut {
                    cut = abs;
                }
                break;
            }
            search_from = abs + other.len();
        }
    }
    let body = body_start[..cut].trim();
    let rest = &body_start[cut..];
    (Some(body), rest)
}

fn split_keyword_opt<'a>(text: &'a str, keyword: &str) -> (Option<&'a str>, &'a str) {
    match split_keyword(text, keyword) {
        Some((before, after)) => (Some(before), after),
        None => (None, text),
    }
}

fn take_identifier(text: &str) -> (String, &str) {
    let rest = text.trim_start();
    let end = rest.find(|c: char| c.is_whitespace()).unwrap_or(rest.len());
    (rest[..end].to_string(), &rest[end..])
}

#[derive(Debug)]
struct Condition {
    column: String,
    op: String,
    value: String,
}

fn parse_conditions(raw: &str) -> Vec<Condition> {
    let mut out = Vec::new();
    for part in raw.split([';', '&']) {
        let mut s = part.trim();
        if s.is_empty() {
            continue;
        }
        if s.to_lowercase().starts_with("and ") {
            s = s[4..].trim();
        }
        if let Some(rest) = s.to_lowercase().strip_prefix("and ") {
            let _ = rest;
        }
        if s.to_lowercase().starts_with("where ") {
            s = s[6..].trim();
        }
        let lower = s.to_lowercase();
        let (col, op, value) = if let Some(pos) = lower.find(" ilike ") {
            (s[..pos].trim(), "ilike", s[pos + 7..].trim())
        } else if let Some(pos) = lower.find(" like ") {
            (s[..pos].trim(), "like", s[pos + 6..].trim())
        } else if let Some(pos) = lower.find(" <> ") {
            (s[..pos].trim(), "!=", s[pos + 4..].trim())
        } else if let Some(pos) = lower.find(" != ") {
            (s[..pos].trim(), "!=", s[pos + 4..].trim())
        } else if let Some(pos) = lower.find(" >= ") {
            (s[..pos].trim(), ">=", s[pos + 4..].trim())
        } else if let Some(pos) = lower.find(" <= ") {
            (s[..pos].trim(), "<=", s[pos + 4..].trim())
        } else if let Some(pos) = lower.find(" = ") {
            (s[..pos].trim(), "=", s[pos + 3..].trim())
        } else if let Some(pos) = lower.find(" > ") {
            (s[..pos].trim(), ">", s[pos + 3..].trim())
        } else if let Some(pos) = lower.find(" < ") {
            (s[..pos].trim(), "<", s[pos + 3..].trim())
        } else if let Some(pos) = lower.find(" is null") {
            (s[..pos].trim(), "isnull", "")
        } else if let Some(pos) = lower.find(" is not null") {
            (s[..pos].trim(), "isnotnull", "")
        } else {
            continue;
        };
        let unquoted = value
            .trim()
            .trim_matches('\'')
            .trim_matches('"')
            .to_string();
        let column = col
            .trim()
            .trim_matches('"')
            .rsplit('.')
            .next()
            .unwrap_or(col)
            .to_string();
        out.push(Condition {
            column,
            op: op.to_string(),
            value: unquoted,
        });
    }
    out
}

fn condition_matches(columns: &[DemoColumn], row: &[CellValue], cond: &Condition) -> bool {
    let Some(ci) = columns.iter().position(|c| c.name == cond.column) else {
        return true;
    };
    let cell = &row[ci];
    match cond.op.as_str() {
        "isnull" => cell.is_null(),
        "isnotnull" => !cell.is_null(),
        "=" => cell_equals(cell, &cond.value),
        "!=" => !cell_equals(cell, &cond.value),
        "like" | "ilike" => {
            let hay = cell.display().to_lowercase();
            let needle = cond.value.trim_matches('%').to_lowercase();
            hay.contains(&needle)
        }
        ">" | "<" | ">=" | "<=" => {
            let ord = compare_cells(cell, &parse_cell_value("text", &cond.value));
            match cond.op.as_str() {
                ">" => ord.is_gt(),
                "<" => ord.is_lt(),
                ">=" => ord.is_ge(),
                _ => ord.is_le(),
            }
        }
        _ => true,
    }
}

fn cell_equals(cell: &CellValue, value: &str) -> bool {
    if value.eq_ignore_ascii_case("null") {
        return cell.is_null();
    }
    match cell {
        CellValue::Bool(b) => b.to_string().eq_ignore_ascii_case(value),
        CellValue::Int(i) => i.to_string() == value,
        CellValue::Float(f) => f.to_string() == value,
        other => other.display().eq_ignore_ascii_case(value),
    }
}

fn filter_matches(cell: &CellValue, op: FilterOperator, value: Option<&str>) -> bool {
    match op {
        FilterOperator::IsNull => cell.is_null(),
        FilterOperator::IsNotNull => !cell.is_null(),
        other => {
            let op = match other {
                FilterOperator::Eq => "=",
                FilterOperator::Neq => "!=",
                FilterOperator::Like => "like",
                FilterOperator::ILike => "ilike",
                FilterOperator::Gt => ">",
                FilterOperator::Lt => "<",
                FilterOperator::Gte => ">=",
                FilterOperator::Lte => "<=",
                _ => "=",
            };
            let cond = Condition {
                column: String::new(),
                op: op.into(),
                value: value.unwrap_or_default().to_string(),
            };
            match op {
                "=" => cell_equals(cell, &cond.value),
                "!=" => !cell_equals(cell, &cond.value),
                "like" | "ilike" => cell
                    .display()
                    .to_lowercase()
                    .contains(&cond.value.to_lowercase()),
                ">" | "<" | ">=" | "<=" => {
                    let ord = compare_cells(cell, &parse_cell_value("text", &cond.value));
                    match op {
                        ">" => ord.is_gt(),
                        "<" => ord.is_lt(),
                        ">=" => ord.is_ge(),
                        _ => ord.is_le(),
                    }
                }
                _ => true,
            }
        }
    }
}

fn compare_cells(a: &CellValue, b: &CellValue) -> std::cmp::Ordering {
    match (a, b) {
        (CellValue::Null, CellValue::Null) => std::cmp::Ordering::Equal,
        (CellValue::Null, _) => std::cmp::Ordering::Greater,
        (_, CellValue::Null) => std::cmp::Ordering::Less,
        (CellValue::Int(x), CellValue::Int(y)) => x.cmp(y),
        (CellValue::Float(x), CellValue::Float(y)) => {
            x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal)
        }
        (CellValue::Int(x), CellValue::Float(y)) => (*x as f64)
            .partial_cmp(y)
            .unwrap_or(std::cmp::Ordering::Equal),
        (CellValue::Float(x), CellValue::Int(y)) => x
            .partial_cmp(&(*y as f64))
            .unwrap_or(std::cmp::Ordering::Equal),
        _ => a.display().cmp(&b.display()),
    }
}

impl Default for DemoDb {
    fn default() -> Self {
        Self::new()
    }
}
