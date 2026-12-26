#![allow(dead_code)]

mod connections_ui;
mod demo;
mod grid_ui;
mod icons;
mod query_ui;
mod roles_ui;
mod settings_ui;
mod table_ui;
mod theme;
mod ui;
mod update;
mod where_clause;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use esploro_core::data::{
    CellValue, ColumnChange, ColumnFilter, DeleteRowRequest, DeleteRowsRequest, PkCondition,
    QueryResult, RowChange, SortDirection, TableCountResult, TableQueryRequest, TableQueryResult,
    UpdateRowsRequest,
};
use esploro_core::license::{LicenseStatus, UiPreferences};
use esploro_core::mcp::activity::{Activity, ActivityStore};
use esploro_core::mcp::lifecycle::{McpHost, McpLifecycle, McpStatus};
use esploro_core::mcp::policy::{McpPolicy, PolicyStore};
use esploro_core::roles::{RoleMembers, RoleSummary};
use esploro_core::saved_queries::SavedQuery;
use esploro_core::schema::{ColumnDef, SchemaObjects};
use esploro_core::{AppError, ConnectionInput, ConnectionProfile, DbDriver, SslMode};
use rune::{AppHandle, AppSpec, PopupMenuRequest, TextEdit, Tx};

pub struct Session {
    pub id: String,
    pub connection_id: String,
    pub database: String,
    pub driver: DbDriver,
    pub label: String,
    pub demo: bool,
}

pub struct ConnectionForm {
    pub editing_id: Option<String>,
    pub name: TextEdit,
    pub host: TextEdit,
    pub port: TextEdit,
    pub socket: TextEdit,
    pub database: TextEdit,
    pub username: TextEdit,
    pub password: TextEdit,
    pub driver: DbDriver,
    pub ssl_mode: SslMode,
    pub folder: TextEdit,
    pub testing: bool,
    pub saving: bool,
    pub error: Option<String>,
    pub result: Option<String>,
}

impl ConnectionForm {
    pub fn new(profile: Option<&ConnectionProfile>, password: Option<&str>) -> Self {
        let mut f = Self {
            editing_id: profile.map(|p| p.id.clone()),
            name: TextEdit::default(),
            host: TextEdit::default(),
            port: TextEdit::default(),
            socket: TextEdit::default(),
            database: TextEdit::default(),
            username: TextEdit::default(),
            password: TextEdit::default(),
            driver: DbDriver::Postgres,
            ssl_mode: SslMode::Prefer,
            folder: TextEdit::default(),
            testing: false,
            saving: false,
            error: None,
            result: None,
        };
        f.host.replace_text("localhost");
        f.port.replace_text("5432");
        if let Some(p) = profile {
            f.name.replace_text(&p.display_name);
            f.host.replace_text(p.host.as_deref().unwrap_or(""));
            f.port.replace_text(p.port.to_string());
            f.socket
                .replace_text(p.socket_path.as_deref().unwrap_or(""));
            f.database.replace_text(&p.database);
            f.username.replace_text(&p.username);
            f.driver = p.driver.clone();
            f.ssl_mode = p.ssl_mode.clone();
            f.folder.replace_text(p.folder.as_deref().unwrap_or(""));
            if let Some(pwd) = password {
                f.password.replace_text(pwd);
            }
        }
        f
    }

    pub fn input(&self) -> ConnectionInput {
        let host = self.host.text.trim();
        let socket = self.socket.text.trim();
        ConnectionInput {
            display_name: self.name.text.trim().to_string(),
            color: None,
            folder: (!self.folder.text.trim().is_empty())
                .then(|| self.folder.text.trim().to_string()),
            driver: self.driver.clone(),
            host: (!host.is_empty()).then(|| host.to_string()),
            port: self
                .port
                .text
                .trim()
                .parse()
                .unwrap_or_else(|_| self.driver.default_port()),
            socket_path: (!socket.is_empty()).then(|| socket.to_string()),
            database: self.database.text.trim().to_string(),
            username: self.username.text.trim().to_string(),
            ssl_mode: self.ssl_mode.clone(),
            pool_max_connections: 0,
        }
    }
}

trait DriverDefaults {
    fn default_port(&self) -> u16;
}

impl DriverDefaults for DbDriver {
    fn default_port(&self) -> u16 {
        match self {
            DbDriver::Postgres => 5432,
            DbDriver::Mysql => 3306,
        }
    }
}

#[derive(Default)]
pub struct TreeState {
    pub schemas: Vec<String>,
    pub objects: HashMap<String, SchemaObjects>,
    pub columns: HashMap<(String, String), Vec<ColumnDef>>,
    pub expanded: HashSet<String>,
    pub loading: HashSet<String>,
    pub error: Option<String>,
}

pub struct TableView {
    pub key: String,
    pub database: String,
    pub schema: String,
    pub table: String,
    pub data: Option<TableQueryResult>,
    pub count: Option<TableCountResult>,
    pub page: u32,
    pub page_size: u32,
    pub sort_column: Option<String>,
    pub sort_direction: Option<SortDirection>,
    pub raw_where: String,
    pub where_input: TextEdit,
    pub where_pick: usize,
    pub where_focused: bool,
    pub where_dismissed: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub generation: u64,
    pub selected_row: Option<usize>,
    pub selected_rows: BTreeSet<usize>,
    pub row_anchor: Option<usize>,
    pub pending_edit: Option<(usize, usize, CellValue)>,
    pub selected_cell: Option<(usize, usize)>,
    pub editing_cell: Option<(usize, usize)>,
    pub editor: TextEdit,
}

impl TableView {
    pub fn new(database: String, schema: String, table: String, key: String) -> Self {
        Self {
            key: key.clone(),
            database,
            schema,
            table,
            data: None,
            count: None,
            page: 0,
            page_size: 200,
            sort_column: None,
            sort_direction: None,
            raw_where: String::new(),
            where_input: TextEdit::default(),
            where_pick: 0,
            where_focused: false,
            where_dismissed: false,
            loading: false,
            error: None,
            generation: 0,
            selected_row: None,
            selected_rows: BTreeSet::new(),
            row_anchor: None,
            pending_edit: None,
            selected_cell: None,
            editing_cell: None,
            editor: TextEdit::default(),
        }
    }

    pub fn request(&self) -> TableQueryRequest {
        TableQueryRequest {
            database: self.database.clone(),
            schema: self.schema.clone(),
            table: self.table.clone(),
            filters: Vec::<ColumnFilter>::new(),
            sort_column: self.sort_column.clone(),
            sort_direction: self.sort_direction.clone(),
            page: self.page,
            page_size: self.page_size,
            raw_where: (!self.raw_where.trim().is_empty()).then(|| self.raw_where.clone()),
        }
    }
}

pub struct QueryResultView {
    pub result: QueryResult,
    pub selected_cell: Option<(usize, usize)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridTarget {
    Table(u64),
    Result(u64, usize),
}

pub struct QueryView {
    pub title: String,
    pub sql: TextEdit,
    pub name_input: TextEdit,
    pub results: Vec<QueryResultView>,
    pub error: Option<String>,
    pub running: bool,
    pub generation: u64,
    pub saved_id: Option<String>,
}

impl QueryView {
    pub fn new(title: impl Into<String>) -> Self {
        let title = title.into();
        let mut name_input = TextEdit::default();
        name_input.replace_text(&title);
        Self {
            title,
            sql: TextEdit::default(),
            name_input,
            results: Vec::new(),
            error: None,
            running: false,
            generation: 0,
            saved_id: None,
        }
    }
}

pub struct RolesView {
    pub roles: Vec<RoleSummary>,
    pub selected: Option<String>,
    pub members: Option<esploro_core::roles::RoleMembers>,
    pub privileges: Option<esploro_core::roles::RolePrivileges>,
    pub loading: bool,
    pub error: Option<String>,
    pub creating: bool,
    pub new_name: TextEdit,
    pub new_password: TextEdit,
    pub new_login: bool,
    pub confirm_drop: Option<String>,
}

impl Default for RolesView {
    fn default() -> Self {
        Self {
            roles: Vec::new(),
            selected: None,
            members: None,
            privileges: None,
            loading: false,
            error: None,
            creating: false,
            new_name: TextEdit::default(),
            new_password: TextEdit::default(),
            new_login: true,
            confirm_drop: None,
        }
    }
}

#[allow(clippy::large_enum_variant)]
pub enum TabKind {
    Welcome,
    Table(TableView),
    Query(QueryView),
    Roles(RolesView),
    Settings,
}

pub struct Tab {
    pub id: u64,
    pub title: String,
    pub kind: TabKind,
}

impl Tab {
    pub fn query(&self) -> Option<&QueryView> {
        match &self.kind {
            TabKind::Query(q) => Some(q),
            _ => None,
        }
    }
    pub fn query_mut(&mut self) -> Option<&mut QueryView> {
        match &mut self.kind {
            TabKind::Query(q) => Some(q),
            _ => None,
        }
    }
    pub fn table(&self) -> Option<&TableView> {
        match &self.kind {
            TabKind::Table(t) => Some(t),
            _ => None,
        }
    }
    pub fn table_mut(&mut self) -> Option<&mut TableView> {
        match &mut self.kind {
            TabKind::Table(t) => Some(t),
            _ => None,
        }
    }
    pub fn roles(&self) -> Option<&RolesView> {
        match &self.kind {
            TabKind::Roles(r) => Some(r),
            _ => None,
        }
    }
    pub fn roles_mut(&mut self) -> Option<&mut RolesView> {
        match &mut self.kind {
            TabKind::Roles(r) => Some(r),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsSection {
    Appearance,
    Editor,
    DataGrid,
    Mcp,
    McpActivity,
    License,
    About,
}

pub struct Toast {
    pub message: String,
    pub error: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RowSelect {
    Only,
    Range,
    Toggle,
}

pub enum ConfirmAction {
    DeleteConnection(String, String),
    DeleteRow { tab_id: u64, rows: Vec<usize> },
    DropRole { tab_id: u64, name: String },
    DeleteSavedQuery(String),
    ReplaceMcpToken,
}

pub struct Confirm {
    pub title: String,
    pub detail: String,
    pub action: ConfirmAction,
}

impl Confirm {
    pub fn action_label(&self) -> &'static str {
        match &self.action {
            ConfirmAction::DeleteConnection(..) | ConfirmAction::DeleteSavedQuery(_) => "Delete",
            ConfirmAction::DeleteRow { rows, .. } => {
                if rows.len() > 1 {
                    "Delete Rows"
                } else {
                    "Delete Row"
                }
            }
            ConfirmAction::DropRole { .. } => "Drop Role",
            ConfirmAction::ReplaceMcpToken => "Replace Token",
        }
    }
}

pub struct Esploro {
    pub dir: PathBuf,
    pub core: Arc<esploro_core::AppState>,
    pub rt: Option<tokio::runtime::Handle>,
    pub handle: Option<AppHandle<Esploro>>,
    pub mcp: Arc<McpLifecycle>,
    pub mcp_host: Arc<McpHost>,
    pub policy: Arc<PolicyStore>,
    pub activity: Arc<ActivityStore>,
    pub dark: bool,
    pub sidebar: bool,
    pub sidebar_search: TextEdit,
    pub connections: Vec<ConnectionProfile>,
    pub form: Option<ConnectionForm>,
    pub session: Option<Session>,
    pub tree: TreeState,
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub next_id: u64,
    pub settings_section: SettingsSection,
    pub prefs: UiPreferences,
    pub license: Option<LicenseStatus>,
    pub license_key: TextEdit,
    pub mcp_policy: McpPolicy,
    pub mcp_status: McpStatus,
    pub mcp_token: Option<String>,
    pub mcp_activity: Vec<Activity>,
    pub mcp_history_degraded: bool,
    pub saved_queries: Vec<SavedQuery>,
    pub toast: Option<Toast>,
    pub confirm: Option<Confirm>,
    pub menu: Option<PopupMenuRequest>,
    pub connecting: bool,
    pub palette: Option<TextEdit>,
    pub palette_pick: usize,
    pub updates: update::Updates,
    pub demo: Option<demo::DemoDb>,
}

impl Default for Esploro {
    fn default() -> Self {
        Self::new()
    }
}

pub fn runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .thread_name("esploro-worker")
            .build()
            .expect("tokio runtime")
    })
}

impl Esploro {
    pub fn new() -> Self {
        let dir = esploro_core::app_data_dir().unwrap_or_else(|_| PathBuf::from("."));
        Self::with_dir(dir)
    }

    pub fn with_dir(dir: PathBuf) -> Self {
        let _ = esploro_core::ensure_dir(&dir);
        let core = Arc::new(esploro_core::AppState::default());
        let policy = Arc::new(PolicyStore::open(dir.join(esploro_core::mcp::POLICY_FILE)));
        let activity = Arc::new(ActivityStore::open(
            dir.join(esploro_core::mcp::ACTIVITY_FILE),
        ));
        let mcp_policy = policy.get();
        let mcp_host = Arc::new(McpHost {
            directory: dir.clone(),
            policy: policy.clone(),
            activity: activity.clone(),
            sessions: core.sessions.clone(),
            password: Arc::new(esploro_core::connections::lookup_password),
        });
        let mut state = Self {
            dir,
            core,
            rt: None,
            handle: None,
            mcp: Arc::new(McpLifecycle::default()),
            mcp_host,
            policy,
            activity,
            dark: false,
            sidebar: true,
            sidebar_search: TextEdit::default(),
            connections: Vec::new(),
            form: None,
            session: None,
            tree: TreeState::default(),
            tabs: Vec::new(),
            active: 0,
            next_id: 1,
            settings_section: SettingsSection::Mcp,
            prefs: esploro_core::license::default_ui_preferences(),
            license: None,
            license_key: TextEdit::default(),
            mcp_policy,
            mcp_status: McpStatus::Stopped,
            mcp_token: None,
            mcp_activity: Vec::new(),
            mcp_history_degraded: false,
            saved_queries: Vec::new(),
            toast: None,
            confirm: None,
            menu: None,
            connecting: false,
            palette: None,
            palette_pick: 0,
            updates: update::Updates::default(),
            demo: None,
        };
        state.open_welcome();
        state
    }

    pub fn init() -> Self {
        Self::new()
    }

    pub fn ask(&mut self, confirm: Confirm) {
        let answer = rune::MessageDialog::warning(confirm.title.clone())
            .detail(confirm.detail.clone())
            .button(rune::MessageButton::destructive(confirm.action_label()))
            .button(rune::MessageButton::cancel("Cancel"))
            .try_show();
        if answer.is_supported() {
            if answer.clicked() == Some(0) {
                self.confirm = Some(confirm);
                self.run_confirm();
            }
            return;
        }
        self.confirm = Some(confirm);
    }

    pub fn close_tab(&mut self, id: u64) {
        let Some(pos) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        self.tabs.remove(pos);
        if self.tabs.is_empty() {
            self.active = 0;
            self.open_welcome();
        } else if self.active >= self.tabs.len() {
            self.active = self.tabs.len() - 1;
        } else if pos < self.active {
            self.active -= 1;
        }
    }

    pub fn close_other_tabs(&mut self, id: u64) {
        if !self.tabs.iter().any(|t| t.id == id) {
            return;
        }
        self.tabs.retain(|t| t.id == id);
        self.active = 0;
    }

    pub fn spawn<Fut, A>(&self, fut: Fut)
    where
        Fut: std::future::Future<Output = A> + Send + 'static,
        A: FnOnce(&mut Esploro) + Send + 'static,
    {
        let (Some(rt), Some(handle)) = (self.rt.clone(), self.handle.clone()) else {
            return;
        };
        rt.spawn(async move {
            let apply = fut.await;
            handle.update(move |s: &mut Esploro, tx: &mut Tx| {
                apply(s);
                tx.instant();
            });
        });
    }

    pub fn grid_selected(&self, target: GridTarget) -> Option<(usize, usize)> {
        match target {
            GridTarget::Table(tab_id) => self
                .tabs
                .iter()
                .find(|t| t.id == tab_id)
                .and_then(|t| t.table())
                .and_then(|v| v.selected_cell),
            GridTarget::Result(tab_id, index) => self
                .tabs
                .iter()
                .find(|t| t.id == tab_id)
                .and_then(|t| t.query())
                .and_then(|q| q.results.get(index))
                .and_then(|r| r.selected_cell),
        }
    }

    pub fn grid_select(&mut self, target: GridTarget, row: usize, col: usize) {
        if self.grid_editing(target).is_some() {
            self.grid_commit_current(target);
        }
        match target {
            GridTarget::Table(tab_id) => {
                if let Some(view) = self
                    .tabs
                    .iter_mut()
                    .find(|t| t.id == tab_id)
                    .and_then(|t| t.table_mut())
                {
                    view.selected_cell = Some((row, col));
                    view.selected_row = Some(row);
                }
            }
            GridTarget::Result(tab_id, index) => {
                if let Some(result) = self
                    .tabs
                    .iter_mut()
                    .find(|t| t.id == tab_id)
                    .and_then(|t| t.query_mut())
                    .and_then(|q| q.results.get_mut(index))
                {
                    result.selected_cell = Some((row, col));
                }
            }
        }
    }

    pub fn select_rows(&mut self, tab_id: u64, row: usize, mode: RowSelect) {
        let Some(view) = self
            .tabs
            .iter_mut()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.table_mut())
        else {
            return;
        };
        let Some(row_count) = view.data.as_ref().map(|data| data.rows.len()) else {
            return;
        };
        if row >= row_count {
            return;
        }
        match mode {
            RowSelect::Only => {
                view.selected_rows.clear();
                view.selected_rows.insert(row);
                view.row_anchor = Some(row);
            }
            RowSelect::Range => {
                let anchor = view.row_anchor.unwrap_or(row);
                let (lo, hi) = if anchor <= row {
                    (anchor, row)
                } else {
                    (row, anchor)
                };
                for index in lo..=hi {
                    view.selected_rows.insert(index);
                }
                if view.row_anchor.is_none() {
                    view.row_anchor = Some(row);
                }
            }
            RowSelect::Toggle => {
                if !view.selected_rows.remove(&row) {
                    view.selected_rows.insert(row);
                }
                view.row_anchor = Some(row);
            }
        }
    }

    pub fn clear_row_selection(&mut self, tab_id: u64) {
        if let Some(view) = self
            .tabs
            .iter_mut()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.table_mut())
        {
            view.selected_rows.clear();
            view.row_anchor = None;
        }
    }

    pub fn grid_row_selected(&self, target: GridTarget, row: usize) -> bool {
        match target {
            GridTarget::Table(tab_id) => self
                .tabs
                .iter()
                .find(|t| t.id == tab_id)
                .and_then(|t| t.table())
                .is_some_and(|view| view.selected_rows.contains(&row)),
            GridTarget::Result(..) => self
                .grid_selected(target)
                .is_some_and(|(selected_row, _)| selected_row == row),
        }
    }

    pub fn table_delete_rows_at(&self, tab_id: u64, row: usize) -> Vec<usize> {
        self.tabs
            .iter()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.table())
            .map(|view| {
                if !view.selected_rows.is_empty() && view.selected_rows.contains(&row) {
                    view.selected_rows.iter().copied().collect()
                } else {
                    vec![row]
                }
            })
            .unwrap_or_else(|| vec![row])
    }

    pub fn ask_delete_rows(&mut self, tab_id: u64, mut rows: Vec<usize>) {
        rows.sort_unstable();
        rows.dedup();
        if rows.is_empty() {
            return;
        }
        let Some(view) = self
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.table())
        else {
            return;
        };
        let count = rows.len();
        let schema = view.schema.clone();
        let table = view.table.clone();
        let has_pending = view
            .pending_edit
            .as_ref()
            .is_some_and(|(row, _, _)| rows.contains(row));
        let title = if count == 1 {
            "Delete row?".to_string()
        } else {
            format!("Delete {count} rows?")
        };
        let detail = if count == 1 {
            "This deletes the selected row from the table.".to_string()
        } else {
            format!("Permanently delete {count} selected rows from {schema}.{table}?")
        };
        let detail = if has_pending {
            format!("{detail} Unsaved edits on selected rows will be discarded.")
        } else {
            detail
        };
        self.ask(Confirm {
            title,
            detail,
            action: ConfirmAction::DeleteRow { tab_id, rows },
        });
    }

    pub fn grid_begin_edit(&mut self, target: GridTarget, row: usize, col: usize) -> bool {
        let GridTarget::Table(tab_id) = target else {
            return false;
        };
        let Some(view) = self
            .tabs
            .iter_mut()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.table_mut())
        else {
            return false;
        };
        let seed = view
            .data
            .as_ref()
            .and_then(|d| d.rows.get(row))
            .and_then(|r| r.get(col))
            .and_then(|c| c.display_opt())
            .unwrap_or_default();
        view.editor.replace_text(seed);
        view.selected_cell = Some((row, col));
        view.selected_row = Some(row);
        view.editing_cell = Some((row, col));
        true
    }

    pub fn grid_editing(&self, target: GridTarget) -> Option<(usize, usize)> {
        match target {
            GridTarget::Table(tab_id) => self
                .tabs
                .iter()
                .find(|t| t.id == tab_id)
                .and_then(|t| t.table())
                .and_then(|v| v.editing_cell),
            GridTarget::Result(_, _) => None,
        }
    }

    pub fn grid_editor(&self, target: GridTarget) -> Option<&TextEdit> {
        match target {
            GridTarget::Table(tab_id) => self
                .tabs
                .iter()
                .find(|t| t.id == tab_id)
                .and_then(|t| t.table())
                .map(|v| &v.editor),
            GridTarget::Result(_, _) => None,
        }
    }

    pub fn grid_editor_mut(&mut self, target: GridTarget) -> Option<&mut TextEdit> {
        match target {
            GridTarget::Table(tab_id) => self
                .tabs
                .iter_mut()
                .find(|t| t.id == tab_id)
                .and_then(|t| t.table_mut())
                .map(|v| &mut v.editor),
            GridTarget::Result(_, _) => None,
        }
    }

    pub fn grid_cancel_edit(&mut self, target: GridTarget) {
        if let GridTarget::Table(tab_id) = target
            && let Some(view) = self
                .tabs
                .iter_mut()
                .find(|t| t.id == tab_id)
                .and_then(|t| t.table_mut())
        {
            view.editing_cell = None;
        }
    }

    pub fn grid_commit(&mut self, target: GridTarget, row: usize, col: usize, value: String) {
        if let GridTarget::Table(tab_id) = target {
            self.table_commit_cell(tab_id, row, col, value);
        }
    }

    pub fn grid_commit_current(&mut self, target: GridTarget) -> bool {
        let Some((row, col)) = self.grid_editing(target) else {
            return false;
        };
        let Some(value) = self.grid_editor(target).map(|e| e.text.clone()) else {
            return false;
        };
        self.grid_commit(target, row, col, value);
        true
    }

    pub fn grid_cell_value(&self, target: GridTarget, row: usize, col: usize) -> Option<String> {
        match target {
            GridTarget::Table(tab_id) => self
                .tabs
                .iter()
                .find(|t| t.id == tab_id)
                .and_then(|t| t.table())
                .and_then(|v| v.data.as_ref())
                .and_then(|d| d.rows.get(row))
                .and_then(|r| r.get(col))
                .map(|c| c.display()),
            GridTarget::Result(tab_id, index) => self
                .tabs
                .iter()
                .find(|t| t.id == tab_id)
                .and_then(|t| t.query())
                .and_then(|q| q.results.get(index))
                .and_then(|r| r.result.rows.get(row))
                .and_then(|r| r.get(col))
                .map(|c| c.display()),
        }
    }

    pub fn grid_dimensions(&self, target: GridTarget) -> (usize, usize) {
        match target {
            GridTarget::Table(tab_id) => self
                .tabs
                .iter()
                .find(|t| t.id == tab_id)
                .and_then(|t| t.table())
                .and_then(|v| v.data.as_ref())
                .map(|d| (d.rows.len(), d.columns.len()))
                .unwrap_or((0, 0)),
            GridTarget::Result(tab_id, index) => self
                .tabs
                .iter()
                .find(|t| t.id == tab_id)
                .and_then(|t| t.query())
                .and_then(|q| q.results.get(index))
                .map(|r| (r.result.rows.len(), r.result.columns.len()))
                .unwrap_or((0, 0)),
        }
    }

    pub fn grid_sort(&mut self, target: GridTarget, column: &str) {
        if let GridTarget::Table(tab_id) = target {
            let next = self
                .tabs
                .iter()
                .find(|t| t.id == tab_id)
                .and_then(|t| t.table())
                .map(|v| {
                    if v.sort_column.as_deref() == Some(column) {
                        match v.sort_direction {
                            Some(SortDirection::Asc) => SortDirection::Desc,
                            _ => SortDirection::Asc,
                        }
                    } else {
                        SortDirection::Asc
                    }
                })
                .unwrap_or(SortDirection::Asc);
            self.set_table_sort(tab_id, column, next);
        }
    }

    pub fn active_grid_target(&self) -> Option<GridTarget> {
        let tab = self.tabs.get(self.active)?;
        match &tab.kind {
            TabKind::Table(view) => view
                .data
                .as_ref()
                .is_some_and(|d| !d.rows.is_empty() && !d.columns.is_empty())
                .then_some(GridTarget::Table(tab.id)),
            TabKind::Query(query) => {
                if query.results.is_empty() {
                    return None;
                }
                let index = query
                    .results
                    .iter()
                    .position(|r| r.selected_cell.is_some())
                    .unwrap_or(0);
                let has_cells = query
                    .results
                    .get(index)
                    .is_some_and(|r| !r.result.rows.is_empty() && !r.result.columns.is_empty());
                has_cells.then_some(GridTarget::Result(tab.id, index))
            }
            _ => None,
        }
    }

    pub fn new_tab(&mut self, title: impl Into<String>, kind: TabKind) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.push(Tab {
            id,
            title: title.into(),
            kind,
        });
        self.active = self.tabs.len() - 1;
        id
    }

    pub fn open_welcome(&mut self) {
        if let Some(index) = self
            .tabs
            .iter()
            .position(|t| matches!(t.kind, TabKind::Welcome))
        {
            self.active = index;
            return;
        }
        self.new_tab("Welcome", TabKind::Welcome);
    }

    pub fn open_settings(&mut self) {
        if let Some(index) = self
            .tabs
            .iter()
            .position(|t| matches!(t.kind, TabKind::Settings))
        {
            self.active = index;
            return;
        }
        self.new_tab("Settings", TabKind::Settings);
    }

    pub fn open_roles(&mut self) {
        if let Some(index) = self
            .tabs
            .iter()
            .position(|t| matches!(t.kind, TabKind::Roles(_)))
        {
            self.active = index;
            return;
        }
        let id = self.new_tab("Roles", TabKind::Roles(RolesView::default()));
        self.refresh_roles(id);
    }

    pub fn open_query_tab(
        &mut self,
        title: impl Into<String>,
        sql: Option<&str>,
        saved_id: Option<String>,
    ) {
        let title = title.into();
        let mut query = QueryView::new(title.clone());
        if let Some(sql) = sql {
            query.sql.replace_text(sql);
        }
        query.saved_id = saved_id;
        self.new_tab(title, TabKind::Query(query));
    }

    pub fn toast(&mut self, message: impl Into<String>, error: bool) {
        let message = message.into();
        self.toast = Some(Toast {
            message: message.clone(),
            error,
        });
        let Some(rt) = self.rt.clone() else { return };
        let Some(handle) = self.handle.clone() else {
            return;
        };
        rt.spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(4)).await;
            handle.update(move |s: &mut Esploro, tx: &mut Tx| {
                if s.toast.as_ref().is_some_and(|t| t.message == message) {
                    s.toast = None;
                    tx.instant();
                }
            });
        });
    }

    fn start_async(&mut self, handle: &AppHandle<Esploro>) {
        self.handle = Some(handle.clone());
        self.rt = Some(runtime().handle().clone());
        self.refresh_connections();
        self.refresh_prefs();
        self.refresh_license();
        self.refresh_mcp_policy();
        self.refresh_mcp_activity();
        self.refresh_saved_queries();
        let mcp = self.mcp.clone();
        let host = self.mcp_host.clone();
        let handle2 = handle.clone();
        runtime().spawn(async move {
            mcp.start(&host).await;
            let status = mcp.status().await;
            let token = mcp.token().await.ok();
            handle2.update(move |s: &mut Esploro, tx: &mut Tx| {
                s.mcp_status = status;
                s.mcp_token = token;
                tx.instant();
            });
        });
        let handle3 = handle.clone();
        runtime().spawn(async move {
            loop {
                let _ = esploro_core::license::revalidate_license_background().await;
                let h = handle3.clone();
                h.update(|s: &mut Esploro, tx: &mut Tx| {
                    s.refresh_license();
                    tx.instant();
                });
                tokio::time::sleep(std::time::Duration::from_secs(24 * 60 * 60)).await;
            }
        });
    }

    pub fn refresh_connections(&self) {
        let dir = self.dir.clone();
        self.spawn(async move {
            let result = esploro_core::connections::list_connections(&dir).await;
            move |s: &mut Esploro| match result {
                Ok(connections) => s.connections = connections,
                Err(e) => s.toast(format!("Could not load connections: {e}"), true),
            }
        });
    }

    pub fn refresh_prefs(&self) {
        let dir = self.dir.clone();
        self.spawn(async move {
            let result = esploro_core::license::get_ui_preferences(&dir).await;
            move |s: &mut Esploro| {
                if let Ok(prefs) = result {
                    s.dark = prefs.ui.theme == "dark" || prefs.ui.theme == "tairiki-dark";
                    s.prefs = prefs;
                }
            }
        });
    }

    pub fn refresh_license(&self) {
        let dir = self.dir.clone();
        let core = self.core.clone();
        self.spawn(async move {
            let result = esploro_core::license::get_license_status(&dir, &core).await;
            move |s: &mut Esploro| {
                if let Ok(status) = result {
                    s.license = Some(status);
                }
            }
        });
    }

    pub fn refresh_mcp_policy(&mut self) {
        self.mcp_policy = self.policy.get();
        let policy = self.policy.clone();
        let mcp = self.mcp.clone();
        let host = self.mcp_host.clone();
        self.spawn(async move {
            let policy_now = policy.get();
            let status_now = mcp.status().await;
            let token_now = mcp.token().await.ok();
            let _ = host;
            move |s: &mut Esploro| {
                s.mcp_policy = policy_now;
                s.mcp_status = status_now;
                s.mcp_token = token_now;
            }
        });
    }

    pub fn set_mcp_enabled(&mut self, enabled: bool) {
        let mcp = self.mcp.clone();
        let host = self.mcp_host.clone();
        self.spawn(async move {
            let result = mcp.set_enabled(&host, enabled).await;
            let policy = host.policy.get();
            let status = mcp.status().await;
            let token = mcp.token().await.ok();
            move |s: &mut Esploro| {
                s.mcp_policy = policy;
                s.mcp_status = status;
                s.mcp_token = token;
                if let Err(e) = result {
                    s.toast(format!("MCP update failed: {e}"), true);
                }
            }
        });
    }

    pub fn set_mcp_grants(&mut self, grants: Vec<String>) {
        let mcp = self.mcp.clone();
        let host = self.mcp_host.clone();
        self.mcp_policy.permitted_connection_ids = grants.clone();
        self.spawn(async move {
            let result = mcp.set_grants(&host, grants).await;
            let policy = host.policy.get();
            let status = mcp.status().await;
            let token = mcp.token().await.ok();
            move |s: &mut Esploro| {
                s.mcp_policy = policy;
                s.mcp_status = status;
                s.mcp_token = token;
                if let Err(e) = result {
                    s.toast(format!("MCP update failed: {e}"), true);
                }
            }
        });
    }

    pub fn set_mcp_local_launch(&mut self, enabled: bool) {
        let mcp = self.mcp.clone();
        let host = self.mcp_host.clone();
        self.mcp_policy.local_launch_enabled = enabled;
        self.spawn(async move {
            let result = mcp.set_local_launch_enabled(&host, enabled).await;
            let policy = host.policy.get();
            move |s: &mut Esploro| {
                s.mcp_policy = policy;
                if let Err(e) = result {
                    s.toast(format!("MCP update failed: {e}"), true);
                }
            }
        });
    }

    pub fn retry_mcp(&mut self) {
        let mcp = self.mcp.clone();
        let host = self.mcp_host.clone();
        self.mcp_status = McpStatus::Starting;
        self.spawn(async move {
            let _ = mcp.retry(&host).await;
            let status = mcp.status().await;
            let token = mcp.token().await.ok();
            move |s: &mut Esploro| {
                s.mcp_status = status;
                s.mcp_token = token;
            }
        });
    }

    pub fn replace_mcp_token(&mut self) {
        let mcp = self.mcp.clone();
        let host = self.mcp_host.clone();
        self.spawn(async move {
            let result = mcp.replace_token(&host).await;
            let status = mcp.status().await;
            let token = mcp.token().await.ok();
            move |s: &mut Esploro| {
                s.mcp_status = status;
                s.mcp_token = token;
                match result {
                    Ok(()) => s.toast("MCP token replaced", false),
                    Err(e) => s.toast(e, true),
                }
            }
        });
    }

    pub fn dismiss_license_banner(&mut self) {
        let core = self.core.clone();
        self.spawn(async move {
            let _ = esploro_core::license::dismiss_license_banner(&core).await;
            let dismissed = false;
            let _ = dismissed;
            move |s: &mut Esploro| {
                if let Some(status) = s.license.as_mut() {
                    status.banner_visible = false;
                }
            }
        });
    }

    pub fn answer_usage_dialog(&mut self, answer: &'static str) {
        let dir = self.dir.clone();
        let core = self.core.clone();
        self.spawn(async move {
            let result =
                esploro_core::license::answer_usage_dialog(&dir, &core, answer.to_string()).await;
            move |s: &mut Esploro| {
                if let Ok(status) = result {
                    s.license = Some(status);
                }
            }
        });
    }

    pub fn clear_mcp_activity(&mut self) {
        let activity = self.activity.clone();
        self.spawn(async move {
            let result = activity.clear();
            let history = activity.history();
            let degraded = activity.degraded();
            move |s: &mut Esploro| {
                s.mcp_activity = history;
                s.mcp_history_degraded = degraded;
                if let Err(e) = result {
                    s.toast(format!("Could not clear history: {e}"), true);
                }
            }
        });
    }

    pub fn retry_mcp_history(&mut self) {
        let activity = self.activity.clone();
        self.spawn(async move {
            let result = activity.retry();
            let degraded = activity.degraded();
            move |s: &mut Esploro| {
                s.mcp_history_degraded = degraded;
                if let Err(e) = result {
                    s.toast(format!("History storage unavailable: {e}"), true);
                }
            }
        });
    }

    pub fn activate_license(&mut self) {
        let key = self.license_key.text.clone();
        if key.trim().is_empty() {
            return;
        }
        let dir = self.dir.clone();
        let core = self.core.clone();
        self.spawn(async move {
            let result = esploro_core::license::activate_license(&dir, &core, key).await;
            move |s: &mut Esploro| match result {
                Ok(status) => {
                    s.license = Some(status);
                    s.license_key.replace_text("");
                    s.toast("License activated", false);
                }
                Err(e) => s.toast(e.to_string(), true),
            }
        });
    }

    pub fn deactivate_license(&mut self) {
        let dir = self.dir.clone();
        let core = self.core.clone();
        self.spawn(async move {
            let result = esploro_core::license::deactivate_license(&dir, &core).await;
            move |s: &mut Esploro| {
                if let Ok(status) = result {
                    s.license = Some(status);
                    s.toast("License deactivated", false);
                }
            }
        });
    }

    pub fn refresh_mcp_activity(&self) {
        let activity = self.activity.clone();
        self.spawn(async move {
            let history = activity.history();
            let degraded = activity.degraded();
            move |s: &mut Esploro| {
                s.mcp_activity = history;
                s.mcp_history_degraded = degraded;
            }
        });
    }

    pub fn refresh_saved_queries(&self) {
        let dir = self.dir.clone();
        self.spawn(async move {
            let result = esploro_core::saved_queries::list_saved_queries(&dir).await;
            move |s: &mut Esploro| {
                if let Ok(queries) = result {
                    s.saved_queries = queries;
                }
            }
        });
    }

    pub fn update_settings<F>(&mut self, change: F)
    where
        F: FnOnce(&mut UiPreferences),
    {
        change(&mut self.prefs);
        let dir = self.dir.clone();
        let prefs = self.prefs.clone();
        self.spawn(async move {
            let result = esploro_core::license::set_ui_preferences(&dir, prefs).await;
            move |s: &mut Esploro| {
                if let Err(e) = result {
                    s.toast(format!("Could not save preferences: {e}"), true);
                }
            }
        });
    }

    // ── connections ─────────────────────────────────────────────────────────

    pub fn open_connection_form(&mut self, profile: Option<&ConnectionProfile>) {
        self.form = Some(ConnectionForm::new(profile, None));
        if let Some(p) = profile {
            let id = p.id.clone();
            let lookup_id = id.clone();
            self.spawn(async move {
                let password = tokio::task::spawn_blocking(move || {
                    esploro_core::connections::lookup_password(&lookup_id)
                })
                .await
                .ok()
                .and_then(|r| r.ok());
                move |s: &mut Esploro| {
                    if let (Some(form), Some(password)) = (s.form.as_mut(), password)
                        && form.editing_id.as_deref() == Some(&id)
                    {
                        form.password.replace_text(&password);
                    }
                }
            });
        }
    }

    pub fn test_form(&mut self) {
        let Some(form) = self.form.as_mut() else {
            return;
        };
        let input = form.input();
        let password = form.password.text.clone();
        form.testing = true;
        form.error = None;
        form.result = None;
        let dir = self.dir.clone();
        self.spawn(async move {
            let result = esploro_core::connections::test_connection(input, password).await;
            let _ = dir;
            move |s: &mut Esploro| {
                if let Some(form) = s.form.as_mut() {
                    form.testing = false;
                    match result {
                        Ok(ms) => form.result = Some(format!("Connected in {ms} ms")),
                        Err(e) => form.error = Some(e.to_string()),
                    }
                }
            }
        });
    }

    pub fn save_form(&mut self) {
        let Some(form) = self.form.as_mut() else {
            return;
        };
        let input = form.input();
        if input.display_name.is_empty() {
            form.error = Some("Display name is required".into());
            return;
        }
        let password = form.password.text.clone();
        let editing_id = form.editing_id.clone();
        form.saving = true;
        form.error = None;
        let dir = self.dir.clone();
        let core = self.core.clone();
        self.spawn(async move {
            let result = if let Some(id) = editing_id {
                esploro_core::connections::update_connection(
                    &dir,
                    id,
                    input,
                    (!password.is_empty()).then_some(password),
                    &core,
                )
                .await
                .map(|_| ())
            } else {
                esploro_core::connections::create_connection(&dir, input, password)
                    .await
                    .map(|_| ())
            };
            let connections = esploro_core::connections::list_connections(&dir).await.ok();
            move |s: &mut Esploro| match result {
                Ok(()) => {
                    s.form = None;
                    if let Some(connections) = connections {
                        s.connections = connections;
                    }
                    s.toast("Connection saved", false);
                }
                Err(e) => {
                    if let Some(form) = s.form.as_mut() {
                        form.saving = false;
                        form.error = Some(e.to_string());
                    }
                }
            }
        });
    }

    pub fn connect_profile(&mut self, id: String) {
        if id == "demo" {
            self.connect_demo();
            return;
        }
        let Some(profile) = self.connections.iter().find(|p| p.id == id).cloned() else {
            return;
        };
        self.connecting = true;
        let dir = self.dir.clone();
        let core = self.core.clone();
        self.spawn(async move {
            let result = esploro_core::connections::connect(&dir, id, &core).await;
            let (session, error) = match result {
                Ok(session_id) => {
                    let schemas = esploro_core::schema::list_schemas(
                        session_id.clone(),
                        profile.database.clone(),
                        &core,
                    )
                    .await;
                    (Some((session_id, schemas)), None)
                }
                Err(e) => (None, Some(e.to_string())),
            };
            move |s: &mut Esploro| {
                s.connecting = false;
                if let Some(msg) = error {
                    s.toast(msg, true);
                    return;
                }
                if let Some((session_id, schemas)) = session {
                    if let Some(old) = s.session.take() {
                        let core = s.core.clone();
                        s.spawn(async move {
                            let _ = esploro_core::connections::disconnect(old.id, &core).await;
                            move |_: &mut Esploro| {}
                        });
                    }
                    s.session = Some(Session {
                        id: session_id,
                        connection_id: profile.id.clone(),
                        database: profile.database.clone(),
                        driver: profile.driver.clone(),
                        label: profile.display_name.clone(),
                        demo: false,
                    });
                    s.tree = TreeState::default();
                    match schemas {
                        Ok(list) => {
                            s.tree.schemas = list;
                            let default_schema = s
                                .tree
                                .schemas
                                .iter()
                                .find(|n| n.as_str() == "public")
                                .cloned()
                                .or_else(|| s.tree.schemas.first().cloned());
                            if let Some(schema) = default_schema {
                                s.toggle_schema(schema);
                            }
                        }
                        Err(e) => s.tree.error = Some(e.to_string()),
                    }
                    s.toast(format!("Connected to {}", profile.display_name), false);
                    s.open_query_tab("Query", None, None);
                }
            }
        });
    }

    pub fn connect_demo(&mut self) {
        if let Some(old) = self.session.take()
            && !old.demo
        {
            let core = self.core.clone();
            self.spawn(async move {
                let _ = esploro_core::connections::disconnect(old.id, &core).await;
                move |_: &mut Esploro| {}
            });
        }
        self.demo = Some(demo::DemoDb::new());
        self.session = Some(Session {
            id: "demo".into(),
            connection_id: "demo".into(),
            database: demo::DemoDb::database().into(),
            driver: DbDriver::Postgres,
            label: demo::DemoDb::label().into(),
            demo: true,
        });
        self.tree = TreeState::default();
        self.tree.schemas = self.demo.as_ref().map(|d| d.schemas()).unwrap_or_default();
        if let Some(schema) = self
            .tree
            .schemas
            .iter()
            .find(|n| n.as_str() == "shop")
            .cloned()
            .or_else(|| self.tree.schemas.first().cloned())
        {
            self.toggle_schema(schema);
        }
        self.toast("Connected to Atelier Demo", false);
        self.open_query_tab("Query", None, None);
    }

    pub fn disconnect(&mut self) {
        let Some(session) = self.session.take() else {
            return;
        };
        let core = self.core.clone();
        self.spawn(async move {
            let _ = esploro_core::connections::disconnect(session.id, &core).await;
            move |s: &mut Esploro| {
                s.tree = TreeState::default();
                s.toast("Disconnected", false);
            }
        });
    }

    // ── schema tree ─────────────────────────────────────────────────────────

    pub fn toggle_schema(&mut self, schema: String) {
        let key = format!("s:{schema}");
        if self.tree.expanded.remove(&key) {
            return;
        }
        self.tree.expanded.insert(key);
        if self.session.as_ref().is_some_and(|s| s.demo) {
            if !self.tree.objects.contains_key(&schema)
                && let Some(db) = self.demo.as_ref()
            {
                let objects = db.objects(&schema);
                self.tree.objects.insert(schema, objects);
            }
            return;
        }
        let Some(session) = self.session.as_ref() else {
            return;
        };
        if self.tree.objects.contains_key(&schema) {
            return;
        }
        let session_id = session.id.clone();
        let database = session.database.clone();
        let core = self.core.clone();
        let s_key = schema.clone();
        self.tree.loading.insert(format!("s:{schema}"));
        self.spawn(async move {
            let result =
                esploro_core::schema::list_objects(session_id, database, s_key.clone(), &core)
                    .await;
            move |s: &mut Esploro| {
                s.tree.loading.remove(&format!("s:{}", s_key));
                match result {
                    Ok(objects) => {
                        s.tree.objects.insert(s_key, objects);
                    }
                    Err(e) => s.tree.error = Some(e.to_string()),
                }
            }
        });
    }

    pub fn toggle_table_columns(&mut self, schema: String, table: String) {
        let key = format!("t:{schema}.{table}");
        if self.tree.expanded.remove(&key) {
            return;
        }
        self.tree.expanded.insert(key.clone());
        if self.session.as_ref().is_some_and(|s| s.demo) {
            if !self
                .tree
                .columns
                .contains_key(&(schema.clone(), table.clone()))
                && let Some(db) = self.demo.as_ref()
            {
                let columns = db.columns(&schema, &table);
                self.tree.columns.insert((schema, table), columns);
            }
            return;
        }
        let Some(session) = self.session.as_ref() else {
            return;
        };
        if self
            .tree
            .columns
            .contains_key(&(schema.clone(), table.clone()))
        {
            return;
        }
        let session_id = session.id.clone();
        let database = session.database.clone();
        let core = self.core.clone();
        self.tree.loading.insert(key.clone());
        self.spawn(async move {
            let result = esploro_core::schema::list_columns(
                session_id,
                database,
                schema.clone(),
                table.clone(),
                &core,
            )
            .await;
            move |s: &mut Esploro| {
                s.tree.loading.remove(&key);
                match result {
                    Ok(columns) => {
                        s.tree.columns.insert((schema, table), columns);
                    }
                    Err(e) => s.tree.error = Some(e.to_string()),
                }
            }
        });
    }

    // ── table viewer ────────────────────────────────────────────────────────

    pub fn open_table(&mut self, schema: String, table: String) {
        if let Some(index) = self.tabs.iter().position(|t| {
            t.table()
                .is_some_and(|v| v.schema == schema && v.table == table)
        }) {
            self.active = index;
            return;
        }
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let database = session.database.clone();
        let id = self.next_id;
        let key = format!("table-{id}");
        let view = TableView::new(database, schema.clone(), table.clone(), key);
        let title = format!("{schema}.{table}");
        let tab_id = self.new_tab(title, TabKind::Table(view));
        let _ = id;
        self.load_table(tab_id);
    }

    pub fn sql_driver(&self) -> DbDriver {
        self.session
            .as_ref()
            .map(|session| session.driver.clone())
            .unwrap_or(DbDriver::Postgres)
    }

    pub fn apply_table_where(&mut self, tab_id: u64) {
        let driver = self.sql_driver();
        let columns = self
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.table())
            .and_then(|view| view.data.as_ref())
            .map(|data| data.columns.clone())
            .unwrap_or_default();
        let Some(view) = self
            .tabs
            .iter_mut()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.table_mut())
        else {
            return;
        };
        let normalized = where_clause::normalize(&view.where_input.text, &columns, &driver);
        view.where_input.replace_text(normalized.clone());
        view.raw_where = normalized.trim().to_string();
        view.where_pick = 0;
        view.where_dismissed = false;
        view.page = 0;
        self.load_table(tab_id);
    }

    pub fn active_table_id(&self) -> Option<u64> {
        self.tabs
            .get(self.active)
            .filter(|t| t.table().is_some())
            .map(|t| t.id)
    }

    pub fn load_table(&mut self, tab_id: u64) {
        if self.session.as_ref().is_some_and(|s| s.demo) {
            let Some(view) = self
                .tabs
                .iter_mut()
                .find(|t| t.id == tab_id)
                .and_then(|t| t.table_mut())
            else {
                return;
            };
            let request = view.request();
            let schema = view.schema.clone();
            let table = view.table.clone();
            view.loading = false;
            view.error = None;
            view.selected_rows.clear();
            view.row_anchor = None;
            let result = self
                .demo
                .as_ref()
                .map(|db| db.query_table(&schema, &table, &request));
            match result {
                Some(Ok((data, count))) => {
                    view.data = Some(data);
                    view.count = Some(count);
                    view.selected_cell = view.selected_cell.filter(|(r, _)| {
                        *r < view.data.as_ref().map(|d| d.rows.len()).unwrap_or(0)
                    });
                    view.selected_row = view.selected_cell.map(|(r, _)| r);
                }
                Some(Err(e)) => view.error = Some(e.to_string()),
                None => view.error = Some("Demo database is not loaded".into()),
            }
            return;
        }
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) else {
            return;
        };
        let Some(view) = tab.table_mut() else { return };
        view.loading = true;
        view.error = None;
        view.selected_rows.clear();
        view.row_anchor = None;
        view.generation += 1;
        let generation = view.generation;
        let request = view.request();
        let page = view.page;
        let session_id = session.id.clone();
        let core = self.core.clone();
        self.spawn(async move {
            let result =
                esploro_core::data::query_table_data(session_id.clone(), request.clone(), &core)
                    .await;
            let count = if request.page == 0 {
                esploro_core::data::query_table_count(session_id, request, &core)
                    .await
                    .ok()
            } else {
                None
            };
            move |s: &mut Esploro| {
                let Some(view) = s
                    .tabs
                    .iter_mut()
                    .find(|t| t.id == tab_id)
                    .and_then(|t| t.table_mut())
                else {
                    return;
                };
                if view.generation != generation {
                    return;
                }
                view.loading = false;
                match result {
                    Ok(data) => {
                        view.data = Some(data);
                        view.page = page;
                        if let Some(count) = count {
                            view.count = Some(count);
                        }
                    }
                    Err(e) => view.error = Some(e.to_string()),
                }
            }
        });
    }

    pub fn set_table_page(&mut self, tab_id: u64, next: bool) {
        let Some(view) = self
            .tabs
            .iter_mut()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.table_mut())
        else {
            return;
        };
        if next {
            let has_more = view.data.as_ref().is_some_and(|d| d.has_more);
            if has_more {
                view.page += 1;
            } else {
                return;
            }
        } else if view.page > 0 {
            view.page -= 1;
        } else {
            return;
        }
        self.load_table(tab_id);
    }

    pub fn set_table_sort(&mut self, tab_id: u64, column: &str, dir: SortDirection) {
        let Some(view) = self
            .tabs
            .iter_mut()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.table_mut())
        else {
            return;
        };
        let same = view.sort_column.as_deref() == Some(column);
        let flipped = same
            && matches!(
                (&view.sort_direction, &dir),
                (Some(SortDirection::Asc), SortDirection::Asc)
                    | (Some(SortDirection::Desc), SortDirection::Desc)
            );
        view.sort_column = Some(column.to_string());
        view.sort_direction = Some(match (&view.sort_direction, dir) {
            (_, d) if flipped => match d {
                SortDirection::Asc => SortDirection::Desc,
                SortDirection::Desc => SortDirection::Asc,
            },
            (_, d) => d,
        });
        view.page = 0;
        self.load_table(tab_id);
    }

    pub fn table_commit_cell(&mut self, tab_id: u64, row: usize, col: usize, value: String) {
        let is_demo = self.session.as_ref().is_some_and(|s| s.demo);
        if !is_demo && self.session.is_none() {
            return;
        }
        let Some(view) = self
            .tabs
            .iter_mut()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.table_mut())
        else {
            return;
        };
        let Some(data) = view.data.as_mut() else {
            return;
        };
        let Some(column) = data.columns.get(col) else {
            return;
        };
        if column.is_primary_key && value.is_empty() {
            view.error = Some("Primary key cannot be NULL".into());
            return;
        }
        let pk_conditions: Vec<PkCondition> = data
            .columns
            .iter()
            .enumerate()
            .filter(|(_, c)| c.is_primary_key)
            .filter_map(|(i, c)| {
                data.rows
                    .get(row)
                    .and_then(|r| r.get(i))
                    .and_then(|v| v.display_opt())
                    .map(|v| PkCondition {
                        column: c.name.clone(),
                        value: v,
                    })
            })
            .collect();
        let ctid = data.ctids.get(row).cloned().flatten();
        if pk_conditions.is_empty() && ctid.is_none() {
            view.error = Some("Row has no primary key and no ctid — cannot update".into());
            return;
        }
        let previous = data
            .rows
            .get(row)
            .and_then(|r| r.get(col))
            .cloned()
            .unwrap_or(CellValue::Null);
        let schema = view.schema.clone();
        let table = view.table.clone();
        let column_name = column.name.clone();
        let next = if value.is_empty() {
            CellValue::Null
        } else {
            CellValue::Text(value.clone())
        };
        if let Some(row_data) = data.rows.get_mut(row)
            && let Some(cell) = row_data.get_mut(col)
        {
            *cell = next;
        }
        view.pending_edit = Some((row, col, previous.clone()));
        view.editing_cell = None;
        let request = UpdateRowsRequest {
            schema,
            table,
            changes: vec![RowChange {
                pk_conditions,
                ctid,
                column_changes: vec![ColumnChange {
                    column: column_name,
                    value: if value.is_empty() { None } else { Some(value) },
                }],
            }],
        };
        if is_demo {
            let result = self
                .demo
                .as_mut()
                .map(|db| db.update_rows(&request))
                .unwrap_or_else(|| Err(AppError::Internal("Demo database is not loaded".into())));
            if let Some(view) = self
                .tabs
                .iter_mut()
                .find(|t| t.id == tab_id)
                .and_then(|t| t.table_mut())
            {
                view.pending_edit = None;
                if let Err(e) = result {
                    if let Some(data) = view.data.as_mut()
                        && let Some(cell) = data.rows.get_mut(row).and_then(|r| r.get_mut(col))
                    {
                        *cell = previous;
                    }
                    self.toast(format!("Update failed: {e}"), true);
                }
            }
            return;
        }
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let session_id = session.id.clone();
        let core = self.core.clone();
        self.spawn(async move {
            let result = esploro_core::data::update_rows(session_id, request, &core).await;
            move |s: &mut Esploro| {
                let Some(view) = s
                    .tabs
                    .iter_mut()
                    .find(|t| t.id == tab_id)
                    .and_then(|t| t.table_mut())
                else {
                    return;
                };
                view.pending_edit = None;
                if let Err(e) = result {
                    if let Some(data) = view.data.as_mut()
                        && let Some(cell) = data.rows.get_mut(row).and_then(|r| r.get_mut(col))
                    {
                        *cell = previous;
                    }
                    s.toast(format!("Update failed: {e}"), true);
                }
            }
        });
    }

    pub fn delete_table_rows(&mut self, tab_id: u64, rows: &[usize]) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let session_id = session.id.clone();
        let Some(view) = self
            .tabs
            .iter_mut()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.table_mut())
        else {
            return;
        };
        let Some(data) = view.data.as_ref() else {
            return;
        };
        let mut requests = Vec::new();
        for &row in rows {
            let pk_conditions: Vec<PkCondition> = data
                .columns
                .iter()
                .enumerate()
                .filter(|(_, c)| c.is_primary_key)
                .filter_map(|(i, c)| {
                    data.rows
                        .get(row)
                        .and_then(|r| r.get(i))
                        .and_then(|v| v.display_opt())
                        .map(|v| PkCondition {
                            column: c.name.clone(),
                            value: v,
                        })
                })
                .collect();
            let ctid = data.ctids.get(row).cloned().flatten();
            if pk_conditions.is_empty() && ctid.is_none() {
                continue;
            }
            requests.push(DeleteRowRequest {
                pk_conditions,
                ctid,
            });
        }
        if requests.is_empty() {
            self.toast("Cannot delete: no primary key or ctid", true);
            return;
        }
        let count = requests.len();
        let schema = view.schema.clone();
        let table = view.table.clone();
        let request = DeleteRowsRequest {
            schema,
            table,
            rows: requests,
        };
        let is_demo = self.session.as_ref().is_some_and(|s| s.demo);
        if is_demo {
            let result = self
                .demo
                .as_mut()
                .map(|db| db.delete_rows(&request))
                .unwrap_or_else(|| Ok(vec![]));
            match result {
                Ok(results) => {
                    if let Some(err) = results.iter().find_map(|r| r.error.clone()) {
                        self.toast(format!("Delete failed: {err}"), true);
                        self.load_table(tab_id);
                    } else {
                        self.toast(
                            if count == 1 {
                                "Row deleted".to_string()
                            } else {
                                format!("{count} rows deleted")
                            },
                            false,
                        );
                        self.load_table(tab_id);
                    }
                }
                Err(e) => self.toast(format!("Delete failed: {e}"), true),
            }
            return;
        }
        let core = self.core.clone();
        self.spawn(async move {
            let result = esploro_core::data::delete_rows(session_id, request, &core).await;
            move |s: &mut Esploro| match result {
                Ok(results) => {
                    if let Some(err) = results.iter().find_map(|r| r.error.clone()) {
                        s.toast(format!("Delete failed: {err}"), true);
                        s.load_table(tab_id);
                    } else {
                        s.toast(
                            if count == 1 {
                                "Row deleted".to_string()
                            } else {
                                format!("{count} rows deleted")
                            },
                            false,
                        );
                        s.load_table(tab_id);
                    }
                }
                Err(e) => s.toast(format!("Delete failed: {e}"), true),
            }
        });
    }

    // ── query editor ────────────────────────────────────────────────────────

    pub fn run_query(&mut self, tab_id: u64) {
        if self.session.is_none() {
            self.toast("Connect to a database first", true);
            return;
        }
        let is_demo = self.session.as_ref().is_some_and(|s| s.demo);
        let Some(query) = self
            .tabs
            .iter_mut()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.query_mut())
        else {
            return;
        };
        let sql = query.sql.text.clone();
        if sql.trim().is_empty() {
            return;
        }
        query.running = true;
        query.error = None;
        query.generation += 1;
        let generation = query.generation;
        if is_demo {
            let result = self
                .demo
                .as_ref()
                .map(|db| db.execute_sql(&sql))
                .unwrap_or_else(|| Err(AppError::Internal("Demo database is not loaded".into())));
            let Some(query) = self
                .tabs
                .iter_mut()
                .find(|t| t.id == tab_id)
                .and_then(|t| t.query_mut())
            else {
                return;
            };
            query.running = false;
            match result {
                Ok(results) => {
                    query.error = None;
                    query.results = results
                        .into_iter()
                        .map(|result| QueryResultView {
                            result,
                            selected_cell: None,
                        })
                        .collect();
                }
                Err(e) => query.error = Some(e.to_string()),
            }
            return;
        }
        let session_id = self
            .session
            .as_ref()
            .map(|s| s.id.clone())
            .unwrap_or_default();
        let core = self.core.clone();
        self.spawn(async move {
            let result = esploro_core::data::execute_sql(session_id, sql, &core).await;
            move |s: &mut Esploro| {
                let Some(tab) = s.tabs.iter_mut().find(|t| t.id == tab_id) else {
                    return;
                };
                let Some(query) = tab.query_mut() else { return };
                if query.generation != generation {
                    return;
                }
                query.running = false;
                match result {
                    Ok(results) => {
                        query.error = None;
                        query.results = results
                            .into_iter()
                            .map(|result| QueryResultView {
                                result,
                                selected_cell: None,
                            })
                            .collect();
                    }
                    Err(e) => {
                        query.error = Some(e.to_string());
                    }
                }
            }
        });
    }

    pub fn save_query(&mut self, tab_id: u64, name: String) {
        let Some(query) = self
            .tabs
            .iter_mut()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.query_mut())
        else {
            return;
        };
        let sql = query.sql.text.clone();
        let id = query.saved_id.clone();
        let dir = self.dir.clone();
        let tab_title = name.clone();
        self.spawn(async move {
            let result = esploro_core::saved_queries::save_query(&dir, id, name, None, sql).await;
            let queries = esploro_core::saved_queries::list_saved_queries(&dir)
                .await
                .ok();
            move |s: &mut Esploro| match result {
                Ok(saved_id) => {
                    if let Some(query) = s
                        .tabs
                        .iter_mut()
                        .find(|t| t.id == tab_id)
                        .and_then(|t| t.query_mut())
                    {
                        query.saved_id = Some(saved_id);
                    }
                    if let Some(tab) = s.tabs.iter_mut().find(|t| t.id == tab_id) {
                        tab.title = tab_title;
                    }
                    if let Some(queries) = queries {
                        s.saved_queries = queries;
                    }
                    s.toast("Query saved", false);
                }
                Err(e) => s.toast(format!("Could not save query: {e}"), true),
            }
        });
    }

    // ── roles ───────────────────────────────────────────────────────────────

    pub fn refresh_roles(&mut self, tab_id: u64) {
        if self.session.is_none() {
            return;
        }
        if self.session.as_ref().is_some_and(|s| s.demo) {
            let list = self.demo.as_ref().map(|d| d.roles()).unwrap_or_default();
            if let Some(roles) = self
                .tabs
                .iter_mut()
                .find(|t| t.id == tab_id)
                .and_then(|t| t.roles_mut())
            {
                roles.loading = false;
                roles.error = None;
                roles.roles = list;
            }
            return;
        }
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let session_id = session.id.clone();
        let Some(roles) = self
            .tabs
            .iter_mut()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.roles_mut())
        else {
            return;
        };
        roles.loading = true;
        roles.error = None;
        let core = self.core.clone();
        self.spawn(async move {
            let result = esploro_core::roles::list_roles(session_id, &core).await;
            move |s: &mut Esploro| {
                let Some(roles) = s
                    .tabs
                    .iter_mut()
                    .find(|t| t.id == tab_id)
                    .and_then(|t| t.roles_mut())
                else {
                    return;
                };
                roles.loading = false;
                match result {
                    Ok(list) => roles.roles = list,
                    Err(e) => roles.error = Some(e.to_string()),
                }
            }
        });
    }

    pub fn select_role(&mut self, tab_id: u64, name: String) {
        if self.session.is_none() {
            return;
        }
        if self.session.as_ref().is_some_and(|s| s.demo) {
            let (members, privileges) = self
                .demo
                .as_ref()
                .map(|d| (d.role_members(&name), d.role_privileges(&name)))
                .unwrap_or_else(|| {
                    (
                        RoleMembers {
                            member_of: vec![],
                            members: vec![],
                        },
                        esploro_core::roles::RolePrivileges {
                            table_grants: vec![],
                            schema_grants: vec![],
                        },
                    )
                });
            if let Some(roles) = self
                .tabs
                .iter_mut()
                .find(|t| t.id == tab_id)
                .and_then(|t| t.roles_mut())
            {
                roles.selected = Some(name);
                roles.members = Some(members);
                roles.privileges = Some(privileges);
                roles.error = None;
            }
            return;
        }
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let session_id = session.id.clone();
        {
            let Some(roles) = self
                .tabs
                .iter_mut()
                .find(|t| t.id == tab_id)
                .and_then(|t| t.roles_mut())
            else {
                return;
            };
            roles.selected = Some(name.clone());
            roles.members = None;
            roles.privileges = None;
        }
        let core = self.core.clone();
        let role = name.clone();
        self.spawn(async move {
            let members =
                esploro_core::roles::list_role_members(session_id.clone(), role.clone(), &core)
                    .await;
            let privileges =
                esploro_core::roles::list_role_privileges(session_id, role.clone(), &core).await;
            move |s: &mut Esploro| {
                let Some(roles) = s
                    .tabs
                    .iter_mut()
                    .find(|t| t.id == tab_id)
                    .and_then(|t| t.roles_mut())
                else {
                    return;
                };
                if roles.selected.as_deref() != Some(&role) {
                    return;
                }
                match members {
                    Ok(members) => roles.members = Some(members),
                    Err(e) => roles.error = Some(e.to_string()),
                }
                match privileges {
                    Ok(privileges) => roles.privileges = Some(privileges),
                    Err(e) => roles.error = Some(e.to_string()),
                }
            }
        });
    }

    pub fn create_role(&mut self, tab_id: u64) {
        if self.session.is_none() {
            return;
        }
        let is_demo = self.session.as_ref().is_some_and(|s| s.demo);
        let session_id = self
            .session
            .as_ref()
            .map(|s| s.id.clone())
            .unwrap_or_default();
        let Some(roles) = self
            .tabs
            .iter_mut()
            .find(|t| t.id == tab_id)
            .and_then(|t| t.roles_mut())
        else {
            return;
        };
        let name = roles.new_name.text.trim().to_string();
        if name.is_empty() {
            roles.error = Some("Role name is required".into());
            return;
        }
        let request = esploro_core::roles::CreateRoleRequest {
            name: name.clone(),
            can_login: Some(roles.new_login),
            password: (!roles.new_password.text.is_empty())
                .then(|| roles.new_password.text.clone()),
            inherit: Some(true),
            ..Default::default()
        };
        if is_demo {
            let result = self
                .demo
                .as_mut()
                .map(|db| db.create_role(&request))
                .unwrap_or_else(|| Err(AppError::Internal("Demo database is not loaded".into())));
            let list = self.demo.as_ref().map(|d| d.roles()).unwrap_or_default();
            if let Some(roles) = self
                .tabs
                .iter_mut()
                .find(|t| t.id == tab_id)
                .and_then(|t| t.roles_mut())
            {
                roles.creating = false;
                match result {
                    Ok(()) => {
                        roles.new_name.replace_text("");
                        roles.new_password.replace_text("");
                        roles.roles = list;
                        roles.error = None;
                        self.toast(format!("Created role {name}"), false);
                    }
                    Err(e) => roles.error = Some(e.to_string()),
                }
            }
            return;
        }
        roles.creating = true;
        roles.error = None;
        let core = self.core.clone();
        self.spawn(async move {
            let result = esploro_core::roles::create_role(session_id.clone(), request, &core).await;
            let list = esploro_core::roles::list_roles(session_id, &core)
                .await
                .ok();
            move |s: &mut Esploro| {
                let Some(roles) = s
                    .tabs
                    .iter_mut()
                    .find(|t| t.id == tab_id)
                    .and_then(|t| t.roles_mut())
                else {
                    return;
                };
                roles.creating = false;
                match result {
                    Ok(_) => {
                        roles.new_name.replace_text("");
                        roles.new_password.replace_text("");
                        if let Some(list) = list {
                            roles.roles = list;
                        }
                        s.toast(format!("Created role {name}"), false);
                    }
                    Err(e) => roles.error = Some(e.to_string()),
                }
            }
        });
    }

    pub fn drop_role(&mut self, tab_id: u64, name: String) {
        if self.session.is_none() {
            return;
        }
        let is_demo = self.session.as_ref().is_some_and(|s| s.demo);
        if is_demo {
            let result = self
                .demo
                .as_mut()
                .map(|db| db.drop_role(&name))
                .unwrap_or_else(|| Err(AppError::Internal("Demo database is not loaded".into())));
            let list = self.demo.as_ref().map(|d| d.roles()).unwrap_or_default();
            match result {
                Ok(()) => {
                    if let Some(roles) = self
                        .tabs
                        .iter_mut()
                        .find(|t| t.id == tab_id)
                        .and_then(|t| t.roles_mut())
                    {
                        roles.roles = list;
                        if roles.selected.as_deref() == Some(&name) {
                            roles.selected = None;
                            roles.members = None;
                            roles.privileges = None;
                        }
                        roles.error = None;
                    }
                    self.toast(format!("Dropped role {name}"), false);
                }
                Err(e) => self.toast(format!("Drop failed: {e}"), true),
            }
            return;
        }
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let session_id = session.id.clone();
        let core = self.core.clone();
        self.spawn(async move {
            let result =
                esploro_core::roles::drop_role(session_id.clone(), name.clone(), &core).await;
            let list = esploro_core::roles::list_roles(session_id, &core)
                .await
                .ok();
            move |s: &mut Esploro| match result {
                Ok(()) => {
                    if let Some(roles) = s
                        .tabs
                        .iter_mut()
                        .find(|t| t.id == tab_id)
                        .and_then(|t| t.roles_mut())
                    {
                        if let Some(list) = list {
                            roles.roles = list;
                        }
                        if roles.selected.as_deref() == Some(&name) {
                            roles.selected = None;
                            roles.members = None;
                            roles.privileges = None;
                        }
                    }
                    s.toast(format!("Dropped role {name}"), false);
                }
                Err(e) => s.toast(format!("Drop failed: {e}"), true),
            }
        });
    }
}

fn scene_dark_demo(s: &mut Esploro) {
    s.dark = true;
    scene_demo_table(s);
}

fn scene_demo_table(s: &mut Esploro) {
    s.connect_demo();
    s.tabs.clear();
    s.active = 0;
    s.open_table("shop".into(), "orders".into());
    s.load_table(s.active_table_id().unwrap_or(0));
    if let Some(view) = s.tabs.iter_mut().find_map(|t| t.table_mut()) {
        view.selected_cell = Some((0, 2));
        view.selected_row = Some(0);
    }
}

fn scene_form(s: &mut Esploro) {
    s.open_connection_form(None);
}

fn scene_settings(s: &mut Esploro) {
    s.settings_section = SettingsSection::Mcp;
    s.open_settings();
}

fn scene_palette(s: &mut Esploro) {
    s.palette = Some(TextEdit::default());
}

fn scene_appearance(s: &mut Esploro) {
    s.settings_section = SettingsSection::Appearance;
    s.open_settings();
}

fn scene_dark(s: &mut Esploro) {
    s.dark = true;
}

fn scene_filter(s: &mut Esploro) {
    scene_table(s);
    if let Some(view) = s.tabs.iter_mut().find_map(|t| t.table_mut()) {
        view.where_input.replace_text("email ilike '%ada%'");
        view.where_focused = true;
    }
}

fn scene_suggest(s: &mut Esploro) {
    scene_table(s);
    if let Some(view) = s.tabs.iter_mut().find_map(|t| t.table_mut()) {
        view.where_input.replace_text("email ");
        view.where_focused = true;
    }
}

pub fn scene_table(s: &mut Esploro) {
    use esploro_core::data::{CellValue, ResultColumn, TableQueryResult};
    s.session = Some(Session {
        id: "scene".into(),
        connection_id: "scene".into(),
        database: "app".into(),
        driver: DbDriver::Postgres,
        label: "Demo".into(),
        demo: false,
    });
    let mut view = TableView::new(
        "app".into(),
        "public".into(),
        "users".into(),
        "table-scene".into(),
    );
    view.data = Some(TableQueryResult {
        columns: vec![
            ResultColumn {
                name: "id".into(),
                data_type: "bigint".into(),
                is_nullable: false,
                is_primary_key: true,
                is_foreign_key: false,
                is_enum: false,
            },
            ResultColumn {
                name: "email".into(),
                data_type: "text".into(),
                is_nullable: false,
                is_primary_key: false,
                is_foreign_key: false,
                is_enum: false,
            },
            ResultColumn {
                name: "plan".into(),
                data_type: "text".into(),
                is_nullable: true,
                is_primary_key: false,
                is_foreign_key: false,
                is_enum: false,
            },
            ResultColumn {
                name: "created_at".into(),
                data_type: "timestamp with time zone".into(),
                is_nullable: false,
                is_primary_key: false,
                is_foreign_key: false,
                is_enum: false,
            },
        ],
        rows: vec![
            vec![
                CellValue::Int(1),
                CellValue::Text("ada@example.com".into()),
                CellValue::Text("pro".into()),
                CellValue::Text("2026-01-04 09:12:44+00".into()),
            ],
            vec![
                CellValue::Int(2),
                CellValue::Text("grace@example.com".into()),
                CellValue::Null,
                CellValue::Text("2026-02-19 17:03:10+00".into()),
            ],
            vec![
                CellValue::Int(3),
                CellValue::Text("linus@example.com".into()),
                CellValue::Text("personal".into()),
                CellValue::Text("2026-03-30 12:41:02+00".into()),
            ],
        ],
        ctids: vec![None, None, None],
        page: 0,
        page_size: 200,
        execution_ms: 12,
        has_more: false,
    });
    view.count = Some(TableCountResult {
        count: 3,
        is_estimate: false,
    });
    s.new_tab("public.users", TabKind::Table(view));
}

pub fn scene_query(s: &mut Esploro) {
    use esploro_core::data::{CellValue, QueryResult, ResultColumn};
    let mut query = QueryView::new("Query");
    query
        .sql
        .replace_text("select id, email from users order by id;\n");
    query.results = vec![QueryResultView {
        result: QueryResult {
            columns: vec![
                ResultColumn {
                    name: "id".into(),
                    data_type: "bigint".into(),
                    is_nullable: false,
                    is_primary_key: true,
                    is_foreign_key: false,
                    is_enum: false,
                },
                ResultColumn {
                    name: "email".into(),
                    data_type: "text".into(),
                    is_nullable: false,
                    is_primary_key: false,
                    is_foreign_key: false,
                    is_enum: false,
                },
            ],
            rows: vec![
                vec![CellValue::Int(1), CellValue::Text("ada@example.com".into())],
                vec![
                    CellValue::Int(2),
                    CellValue::Text("grace@example.com".into()),
                ],
            ],
            rows_affected: None,
            execution_ms: 4,
            error: None,
        },
        selected_cell: Some((0, 1)),
    }];
    s.new_tab("Query", TabKind::Query(query));
}

fn app_spec() -> AppSpec<Esploro> {
    AppSpec {
        min_size: Some((900.0, 600.0)),
        families: if cfg!(target_os = "macos") {
            ("system-ui", "ui-monospace")
        } else {
            ("Inter", "ui-monospace")
        },
        scenes: &[
            ("form", scene_form),
            ("settings", scene_settings),
            ("palette", scene_palette),
            ("appearance", scene_appearance),
            ("dark", scene_dark),
            ("table", scene_table),
            ("query", scene_query),
            ("demo", scene_demo_table),
            ("filter", scene_filter),
            ("suggest", scene_suggest),
            ("dark-demo", scene_dark_demo),
        ],
        poll: Some(ui::poll),
        on_key: Some(ui::on_key),
        ..AppSpec::new("Esploro", (1200.0, 780.0), Esploro::init, ui::view)
    }
}

fn menus() -> Vec<rune::MenuItem<Esploro>> {
    use rune::{MenuItem, Shortcut};
    let keys = |mut item: MenuItem<Esploro>, value: &str| {
        if let Ok(keys) = value.parse::<Shortcut>() {
            item = item.key_equivalent(keys);
        }
        item
    };
    vec![
        keys(
            MenuItem::new("New Connection…", |s: &mut Esploro, _| {
                s.open_connection_form(None)
            })
            .id("new-connection")
            .menu("Esploro"),
            "cmd+n",
        ),
        keys(
            MenuItem::new("New Query", |s: &mut Esploro, _| {
                s.open_query_tab("Query", None, None)
            })
            .id("new-query")
            .menu("Esploro"),
            "cmd+t",
        ),
        MenuItem::new("Roles", |s: &mut Esploro, _| s.open_roles())
            .id("roles")
            .menu("Esploro"),
        MenuItem::separator().menu("Esploro"),
        keys(
            MenuItem::new("Settings…", |s: &mut Esploro, _| s.open_settings())
                .id("settings")
                .menu("Esploro"),
            "cmd+,",
        ),
        keys(
            MenuItem::new("Command Palette…", |s: &mut Esploro, _| {
                s.palette_pick = 0;
                s.palette = Some(TextEdit::default());
            })
            .id("palette")
            .menu("Esploro"),
            "cmd+k",
        ),
        MenuItem::new("Check for Updates…", |s: &mut Esploro, _| {
            s.updates.check()
        })
        .id("check-updates")
        .menu("Esploro"),
        MenuItem::new("Toggle Theme", |s: &mut Esploro, _| {
            let next = if s.dark {
                "tairiki-light"
            } else {
                "tairiki-dark"
            };
            s.update_settings(|p| p.ui.theme = next.to_string());
            s.dark = !s.dark;
        })
        .id("theme")
        .menu("Esploro"),
    ]
}

pub fn start() {
    let app = rune::App::new(app_spec())
        .titlebar(rune::Titlebar::new(ui::BAR_H))
        .on_popup_menu(|s: &mut Esploro, request: PopupMenuRequest, _tx: &mut Tx| {
            s.menu = Some(request);
        });
    let app = menus()
        .into_iter()
        .fold(app, |app, item| app.menu_item(item));
    let handle = app.handle();
    app.on_ready(move |_| {
        let h = handle.clone();
        handle.update(move |s: &mut Esploro, tx: &mut Tx| {
            s.start_async(&h);
            tx.instant();
        });
        crate::update::start(handle.clone());
    })
    .run();
}

pub fn serve_mcp() -> Result<(), &'static str> {
    esploro_core::mcp::stdio::run()
}

#[cfg(test)]
mod headless_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_connection_form_port_follows_driver() {
        let form = ConnectionForm::new(None, None);
        assert_eq!(form.input().port, 5432);
        let mut form = ConnectionForm::new(None, None);
        form.driver = DbDriver::Mysql;
        form.port.replace_text("3306");
        assert_eq!(form.input().port, 3306);
    }
}
