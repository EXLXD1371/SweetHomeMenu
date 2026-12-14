use rusqlite::{functions::FunctionFlags, Connection, Transaction, TransactionBehavior};
use std::{
    fmt, fs,
    path::{Path, PathBuf},
    time::Duration,
};

const APPLICATION_ID: i64 = 0x53484D4E; // SHMN; distinct from the historical Python database.
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/001_initial.sql"),
    include_str!("../migrations/002_seed.sql"),
    include_str!("../migrations/003_fruit.sql"),
    include_str!("../migrations/004_fruit_catalog.sql"),
    include_str!("../migrations/005_pear_varieties.sql"),
    include_str!("../migrations/006_settings_groups.sql"),
    include_str!("../migrations/007_meal_records.sql"),
    include_str!("../migrations/008_builtin_catalog.sql"),
];
pub const SCHEMA_VERSION: i64 = MIGRATIONS.len() as i64;
pub const DATABASE_FILENAME: &str = "menu.sqlite3";

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    Sql(rusqlite::Error),
    UnsupportedVersion(i64),
    ForeignDatabase,
    Integrity(String),
    DishWithoutIngredients(i64),
    Business(&'static str, String),
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "无法访问本地数据目录：{e}"),
            Self::Sql(e) => write!(f, "数据库操作失败：{e}"),
            Self::UnsupportedVersion(v) => {
                write!(f, "不支持数据库版本 {v}，当前支持至 {SCHEMA_VERSION}")
            }
            Self::ForeignDatabase => {
                f.write_str("此文件不是新版 SweetHomeMenu 数据库；请通过备份导入迁移")
            }
            Self::Integrity(e) => write!(f, "数据库完整性检查失败：{e}"),
            Self::DishWithoutIngredients(id) => write!(f, "菜品 {id} 至少需要一种食材"),
            Self::Business(_, message) => f.write_str(message),
        }
    }
}
impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::Sql(e) => Some(e),
            _ => None,
        }
    }
}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}
impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Self::Sql(e)
    }
}
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub struct DatabaseStatus {
    pub schema_version: i64,
    pub categories: i64,
    pub ingredients: i64,
    pub dishes: i64,
}

pub struct Database {
    pub(crate) connection: Connection,
    path: PathBuf,
}

impl Database {
    /// Supply a persistent, app-managed directory. The Tauri host will resolve this per platform.
    /// Does not consult the working directory, seed demo dishes, or recreate an invalid database.
    pub fn open(data_dir: impl AsRef<Path>) -> Result<Self> {
        let data_dir = data_dir.as_ref();
        fs::create_dir_all(data_dir)?;
        let path = data_dir.join(DATABASE_FILENAME);
        let mut connection = Connection::open(&path)?;
        configure(&connection)?;
        migrate(&mut connection, MIGRATIONS)?;
        fs::create_dir_all(data_dir.join("images"))?;
        Ok(Self { connection, path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn status(&self) -> Result<DatabaseStatus> {
        Ok(self.connection.query_row(
            "SELECT (SELECT user_version FROM pragma_user_version),
                    (SELECT count(*) FROM categories),
                    (SELECT count(*) FROM ingredients),
                    (SELECT count(*) FROM dishes)",
            [],
            |r| {
                Ok(DatabaseStatus {
                    schema_version: r.get(0)?,
                    categories: r.get(1)?,
                    ingredients: r.get(2)?,
                    dishes: r.get(3)?,
                })
            },
        )?)
    }

    /// Internal Rust service boundary, never an IPC SQL endpoint.
    /// Save a dish and its ingredient rows together. Errors (including empty dishes)
    /// roll back every statement; intermediate empty dishes are allowed inside the transaction.
    pub fn write<T>(&mut self, operation: impl FnOnce(&Transaction<'_>) -> Result<T>) -> Result<T> {
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let result = operation(&tx)?;
        validate_dishes(&tx)?;
        tx.commit()?;
        Ok(result)
    }
}

fn configure(connection: &Connection) -> Result<()> {
    connection.busy_timeout(Duration::from_secs(5))?;
    connection.pragma_update(None, "foreign_keys", true)?;
    connection.pragma_update(None, "synchronous", "FULL")?;
    let flags = FunctionFlags::SQLITE_UTF8
        | FunctionFlags::SQLITE_DETERMINISTIC
        | FunctionFlags::SQLITE_INNOCUOUS;
    connection.create_scalar_function("valid_label", 1, flags, |ctx| {
        let value = ctx.get::<String>(0)?;
        Ok(!value.is_empty() && value.trim() == value && !value.contains('\0'))
    })?;
    connection.create_scalar_function("valid_meal_date", 1, flags, |ctx| {
        Ok(crate::records::valid_date(&ctx.get::<String>(0)?))
    })?;
    connection.create_scalar_function("valid_image_ref", 1, flags, |ctx| {
        let value = ctx.get::<String>(0)?;
        // Portable reference under images/, with no device paths or traversal.
        Ok(value.starts_with("images/")
            && !value.contains(['\\', ':'])
            && !value.chars().any(char::is_control)
            && value.split('/').all(|part| {
                !part.is_empty()
                    && part != "."
                    && part != ".."
                    && part.trim() == part
                    && !part.ends_with('.')
            }))
    })?;
    Ok(())
}

fn migrate(connection: &mut Connection, migrations: &[&str]) -> Result<()> {
    // Version inspection and migration share the write lock: concurrent first opens cannot seed twice.
    let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let app_id: i64 = tx.pragma_query_value(None, "application_id", |r| r.get(0))?;
    let version: i64 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if app_id != 0 && app_id != APPLICATION_ID {
        return Err(Error::ForeignDatabase);
    }
    if version < 0 || version > migrations.len() as i64 {
        return Err(Error::UnsupportedVersion(version));
    }
    if app_id == 0 {
        let objects: i64 = tx.query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name NOT GLOB 'sqlite_*'",
            [],
            |r| r.get(0),
        )?;
        if version != 0 || objects != 0 {
            return Err(Error::ForeignDatabase);
        }
    } else if version == 0 {
        return Err(Error::Integrity("缺少数据库版本".into()));
    }
    for (index, sql) in migrations.iter().enumerate().skip(version as usize) {
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (index + 1) as i64)?;
    }
    tx.pragma_update(None, "application_id", APPLICATION_ID)?;
    validate_integrity(&tx)?;
    tx.commit()?;
    Ok(())
}

pub(crate) fn validate_dishes(connection: &Connection) -> Result<()> {
    let mut statement = connection.prepare(
        "SELECT id FROM dishes WHERE NOT EXISTS
         (SELECT 1 FROM dish_ingredients WHERE dish_id = dishes.id) LIMIT 1",
    )?;
    let mut rows = statement.query([])?;
    if let Some(row) = rows.next()? {
        return Err(Error::DishWithoutIngredients(row.get(0)?));
    }
    let has_fruit: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('dishes') WHERE name='fruit')",
        [],
        |r| r.get(0),
    )?;
    if has_fruit {
        let invalid: bool = connection.query_row("SELECT EXISTS(SELECT 1 FROM dishes d WHERE d.fruit=1 AND ((SELECT COUNT(*) FROM dish_ingredients WHERE dish_id=d.id)<>1 OR EXISTS(SELECT 1 FROM dish_ingredients r JOIN ingredients i ON i.id=r.ingredient_id WHERE r.dish_id=d.id AND i.name<>d.name COLLATE NOCASE)))", [], |r| r.get(0))?;
        if invalid {
            return Err(Error::Business(
                "validation",
                "水果条目必须仅关联同名食材，请在条目编辑中调整".into(),
            ));
        }
    }
    Ok(())
}

fn validate_integrity(connection: &Connection) -> Result<()> {
    let check: String = connection.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    if check != "ok" {
        return Err(Error::Integrity(check));
    }
    let mut statement = connection.prepare("PRAGMA foreign_key_check")?;
    if statement.query([])?.next()?.is_some() {
        return Err(Error::Integrity("存在无效食材或分类引用".into()));
    }
    validate_dishes(connection)
}

#[cfg(test)]
mod tests;
