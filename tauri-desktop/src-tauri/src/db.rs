use std::{
    collections::HashSet,
    fs,
    fs::OpenOptions,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use chrono::{Local, NaiveDate, NaiveTime};
use rand_core::{OsRng, RngCore};
use rusqlite::{params, Connection, OptionalExtension};
use tauri::Manager;
use uuid::Uuid;

use crate::models::{
    AccountInput, Category, CategoryInput, ShowCompletedByView, Task, TaskChildInput,
    TaskChildrenInput, TaskInput, TaskView, UserSession,
};
use crate::sync_repo::{
    enqueue_outbox, local_device_id, ENTITY_CATEGORY, ENTITY_SETTING, ENTITY_TASK,
    SETTING_LAST_CATEGORY, SETTING_LAST_PRIORITY, SETTING_SHOW_MONTH, SETTING_SHOW_TASKS,
    SETTING_SHOW_WEEK,
};

const ACTIVE_USER_KEY: &str = "active_user_id";
const LAST_TASK_CATEGORY_KEY_PREFIX: &str = "last_task_category:";
const LAST_TASK_PRIORITY_KEY_PREFIX: &str = "last_task_priority:";
const SCHEMA_VERSION: i64 = 14;
const BACKUP_MAGIC: &[u8] = b"SUITIME-BACKUP-1";
const BACKUP_SALT_LENGTH: usize = 16;
const BACKUP_NONCE_LENGTH: usize = 12;
const MAX_BACKUP_SIZE: u64 = 512 * 1024 * 1024;

pub fn app_db_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    Ok(dir.join("sui-time.sqlite3"))
}

pub fn open_app_db(app: &tauri::AppHandle) -> Result<Connection, String> {
    let conn = Connection::open(app_db_path(app)?).map_err(|error| error.to_string())?;
    configure_connection(&conn)?;
    initialize(&conn)?;
    Ok(conn)
}

pub fn initialize(conn: &Connection) -> Result<(), String> {
    configure_connection(conn)?;
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|error| error.to_string())?;
    if version > SCHEMA_VERSION {
        return Err("本地数据版本高于当前客户端，请升级应用后再打开".to_string());
    }
    if version < 1 {
        migrate_to_v1(conn)?;
    }
    if version < 2 {
        migrate_to_v2(conn)?;
    }
    if version < 3 {
        migrate_to_v3(conn)?;
    }
    if version < 4 {
        migrate_to_v4(conn)?;
    }
    if version < 5 {
        migrate_to_v5(conn)?;
    }
    if version < 6 {
        migrate_to_v6(conn)?;
    }
    if version < 7 {
        migrate_to_v7(conn)?;
    }
    if version < 8 {
        migrate_to_v8(conn)?;
    }
    if version < 9 {
        migrate_to_v9(conn)?;
    }
    if version < 10 {
        let transaction = conn
            .unchecked_transaction()
            .map_err(|error| error.to_string())?;
        transaction.execute_batch(
            "CREATE TABLE anniversaries (
                id TEXT PRIMARY KEY,
                owner_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                kind TEXT NOT NULL CHECK(kind IN ('countdown', 'anniversary', 'birthday', 'holiday')),
                title TEXT NOT NULL,
                date TEXT NOT NULL,
                notes TEXT NOT NULL DEFAULT '',
                pinned INTEGER NOT NULL DEFAULT 0,
                theme TEXT NOT NULL DEFAULT 'sky',
                photos_json TEXT NOT NULL DEFAULT '[]',
                cover_index INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
             );
             CREATE INDEX anniversaries_owner ON anniversaries(owner_id);
             PRAGMA user_version = 10;"
        ).map_err(|error| error.to_string())?;
        transaction.commit().map_err(|error| error.to_string())?;
    }
    if version < 11 {
        let transaction = conn
            .unchecked_transaction()
            .map_err(|error| error.to_string())?;
        transaction
            .execute_batch(
                "CREATE TABLE anniversary_records (
                anniversary_id TEXT NOT NULL REFERENCES anniversaries(id) ON DELETE CASCADE,
                owner_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                date TEXT NOT NULL,
                notes TEXT NOT NULL DEFAULT '',
                confirmed_at INTEGER,
                title TEXT NOT NULL,
                kind TEXT NOT NULL CHECK(kind IN ('countdown','anniversary','birthday','holiday')),
                original_date TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL,
                PRIMARY KEY(anniversary_id, date)
             );
             CREATE INDEX anniversary_records_owner_date ON anniversary_records(owner_id, date);
             PRAGMA user_version = 11;",
            )
            .map_err(|error| error.to_string())?;
        transaction.commit().map_err(|error| error.to_string())?;
    }
    if version < 12 {
        migrate_to_v12(conn)?;
    }
    if version < 13 {
        migrate_to_v13(conn)?;
    }
    if version < 14 {
        migrate_to_v14(conn)?;
    }
    Ok(())
}

fn configure_connection(conn: &Connection) -> Result<(), String> {
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|error| error.to_string())?;
    conn.execute_batch(
        "PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;",
    )
    .map_err(|error| error.to_string())
}

fn migrate_to_v1(conn: &Connection) -> Result<(), String> {
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    transaction
        .execute_batch(
            "PRAGMA foreign_keys = ON;
         CREATE TABLE IF NOT EXISTS users (
           id TEXT PRIMARY KEY,
           username TEXT NOT NULL UNIQUE COLLATE NOCASE,
           password_hash TEXT NOT NULL,
           created_at INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS app_settings (
           setting_key TEXT PRIMARY KEY,
           setting_value TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS categories (
           id TEXT PRIMARY KEY,
           owner_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
           name TEXT NOT NULL,
           color TEXT NOT NULL,
           icon TEXT NOT NULL DEFAULT 'tags',
           sort_order INTEGER NOT NULL DEFAULT 0,
           created_at INTEGER NOT NULL,
           updated_at INTEGER NOT NULL,
           UNIQUE(owner_id, name)
         );
         CREATE TABLE IF NOT EXISTS tasks (
           id TEXT PRIMARY KEY,
           owner_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
           title TEXT NOT NULL,
           category_id TEXT REFERENCES categories(id) ON DELETE SET NULL,
           planned_date TEXT,
           planned_time TEXT,
           status TEXT NOT NULL CHECK(status IN ('todo', 'done')),
           notes TEXT NOT NULL DEFAULT '',
           created_at INTEGER NOT NULL,
           completed_at INTEGER,
           updated_at INTEGER NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_tasks_owner_date ON tasks(owner_id, planned_date);
         CREATE INDEX IF NOT EXISTS idx_categories_owner_sort ON categories(owner_id, sort_order);",
        )
        .map_err(|error| error.to_string())?;
    transaction
        .execute_batch("PRAGMA user_version = 1;")
        .map_err(|error| error.to_string())?;
    transaction.commit().map_err(|error| error.to_string())
}

fn migrate_to_v2(conn: &Connection) -> Result<(), String> {
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    transaction
        .execute_batch(
            "ALTER TABLE tasks ADD COLUMN planned_end_time TEXT;
         ALTER TABLE tasks ADD COLUMN schedule_kind TEXT NOT NULL DEFAULT 'all_day';
         ALTER TABLE tasks ADD COLUMN priority TEXT NOT NULL DEFAULT 'not_urgent_not_important';
         ALTER TABLE tasks ADD COLUMN repeat_rule TEXT NOT NULL DEFAULT '{\"kind\":\"none\"}';
         ALTER TABLE tasks ADD COLUMN occurrence_overrides TEXT NOT NULL DEFAULT '{}';
         ALTER TABLE tasks ADD COLUMN parent_task_id TEXT REFERENCES tasks(id) ON DELETE CASCADE;
         CREATE INDEX IF NOT EXISTS idx_tasks_parent ON tasks(parent_task_id);",
        )
        .map_err(|error| error.to_string())?;
    transaction
        .execute_batch("PRAGMA user_version = 2;")
        .map_err(|error| error.to_string())?;
    transaction.commit().map_err(|error| error.to_string())
}

fn migrate_to_v3(conn: &Connection) -> Result<(), String> {
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    if table_exists(&transaction, "tags")? {
        transaction
            .execute_batch(
                "ALTER TABLE tags RENAME TO categories;
                 DROP INDEX IF EXISTS idx_tags_owner_sort;
                 CREATE INDEX IF NOT EXISTS idx_categories_owner_sort ON categories(owner_id, sort_order);",
            )
            .map_err(|error| error.to_string())?;
    }
    if column_exists(&transaction, "tasks", "tag_id")? {
        transaction
            .execute_batch("ALTER TABLE tasks RENAME COLUMN tag_id TO category_id;")
            .map_err(|error| error.to_string())?;
    }
    if !column_exists(&transaction, "categories", "icon")? {
        transaction
            .execute_batch("ALTER TABLE categories ADD COLUMN icon TEXT NOT NULL DEFAULT 'tags';")
            .map_err(|error| error.to_string())?;
    }
    transaction
        .execute(
            "UPDATE categories SET icon = CASE
                WHEN name LIKE '%工作%' THEN 'briefcase-business'
                WHEN name LIKE '%生活%' THEN 'house'
                WHEN name LIKE '%成长%' OR name LIKE '%自增%' OR name LIKE '%学习%' OR name LIKE '%阅读%' THEN 'book-open'
                WHEN name LIKE '%健康%' THEN 'heart-pulse'
                WHEN name LIKE '%运动%' THEN 'dumbbell'
                WHEN name LIKE '%财务%' OR name LIKE '%理财%' THEN 'wallet-cards'
                WHEN name LIKE '%家庭%' THEN 'users-round'
                WHEN name LIKE '%出行%' OR name LIKE '%旅行%' THEN 'plane'
                WHEN name LIKE '%餐%' THEN 'utensils'
                WHEN name LIKE '%购物%' THEN 'shopping-bag'
                WHEN name LIKE '%目标%' THEN 'target'
                WHEN name LIKE '%灵感%' THEN 'lightbulb'
                ELSE 'tags'
             END WHERE icon = 'tags'",
            [],
        )
        .map_err(|error| error.to_string())?;
    transaction
        .execute_batch("PRAGMA user_version = 3;")
        .map_err(|error| error.to_string())?;
    transaction.commit().map_err(|error| error.to_string())
}

fn migrate_to_v4(conn: &Connection) -> Result<(), String> {
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    if !column_exists(&transaction, "tasks", "reminder_offsets")? {
        transaction
            .execute_batch(
                "ALTER TABLE tasks ADD COLUMN reminder_offsets TEXT NOT NULL DEFAULT '[]';",
            )
            .map_err(|error| error.to_string())?;
    }
    transaction
        .execute_batch("PRAGMA user_version = 4;")
        .map_err(|error| error.to_string())?;
    transaction.commit().map_err(|error| error.to_string())
}

fn migrate_to_v5(conn: &Connection) -> Result<(), String> {
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    if !column_exists(&transaction, "tasks", "repeat_rule")?
        || !column_exists(&transaction, "tasks", "occurrence_overrides")?
    {
        transaction
            .execute_batch("PRAGMA user_version = 5;")
            .map_err(|error| error.to_string())?;
        return transaction.commit().map_err(|error| error.to_string());
    }
    let repeating_tasks = {
        let mut statement = transaction
            .prepare(
                "SELECT id, planned_date, occurrence_overrides
                 FROM tasks
                 WHERE status = 'done'
                   AND parent_task_id IS NULL
                   AND planned_date IS NOT NULL
                   AND json_valid(repeat_rule) = 1
                   AND COALESCE(json_extract(repeat_rule, '$.kind'), 'none') <> 'none'",
            )
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(|error| error.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?;
        rows
    };
    for (task_id, planned_date, occurrence_overrides) in repeating_tasks {
        let mut overrides = match serde_json::from_str::<serde_json::Value>(&occurrence_overrides) {
            Ok(serde_json::Value::Object(value)) => value,
            _ => serde_json::Map::new(),
        };
        let entry = overrides
            .entry(planned_date.clone())
            .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
        match entry {
            serde_json::Value::Object(value) => {
                value
                    .entry("status".to_string())
                    .or_insert_with(|| serde_json::json!("done"));
            }
            value => *value = serde_json::json!({ "status": "done" }),
        }
        transaction
            .execute(
                "UPDATE tasks
                 SET status = 'todo', completed_at = NULL, occurrence_overrides = ?1, updated_at = ?2
                 WHERE id = ?3",
                params![serde_json::Value::Object(overrides).to_string(), now_millis(), task_id],
            )
            .map_err(|error| error.to_string())?;
    }
    transaction
        .execute_batch("PRAGMA user_version = 5;")
        .map_err(|error| error.to_string())?;
    transaction.commit().map_err(|error| error.to_string())
}

fn migrate_to_v6(conn: &Connection) -> Result<(), String> {
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    if !column_exists(&transaction, "users", "show_completed")? {
        transaction
            .execute_batch(
                "ALTER TABLE users ADD COLUMN show_completed INTEGER NOT NULL DEFAULT 0 CHECK(show_completed IN (0, 1));",
            )
            .map_err(|error| error.to_string())?;
    }
    transaction
        .execute_batch("PRAGMA user_version = 6;")
        .map_err(|error| error.to_string())?;
    transaction.commit().map_err(|error| error.to_string())
}

fn migrate_to_v7(conn: &Connection) -> Result<(), String> {
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    transaction
        .execute_batch(
            "PRAGMA defer_foreign_keys = ON;
             CREATE TABLE tasks_v7 (
               id TEXT PRIMARY KEY,
               owner_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
               title TEXT NOT NULL,
               category_id TEXT REFERENCES categories(id) ON DELETE SET NULL,
               planned_date TEXT,
               planned_time TEXT,
               status TEXT NOT NULL CHECK(status IN ('todo', 'done', 'failed')),
               notes TEXT NOT NULL DEFAULT '',
               created_at INTEGER NOT NULL,
               completed_at INTEGER,
               updated_at INTEGER NOT NULL,
               planned_end_time TEXT,
               schedule_kind TEXT NOT NULL DEFAULT 'all_day',
               priority TEXT NOT NULL DEFAULT 'not_urgent_not_important',
               repeat_rule TEXT NOT NULL DEFAULT '{\"kind\":\"none\"}',
               occurrence_overrides TEXT NOT NULL DEFAULT '{}',
               parent_task_id TEXT REFERENCES tasks_v7(id) ON DELETE CASCADE DEFERRABLE INITIALLY DEFERRED,
               reminder_offsets TEXT NOT NULL DEFAULT '[]',
               failure_reason TEXT
             );
             INSERT INTO tasks_v7 (
               id, owner_id, title, category_id, planned_date, planned_time, status, notes,
               created_at, completed_at, updated_at, planned_end_time, schedule_kind, priority,
               repeat_rule, occurrence_overrides, parent_task_id, reminder_offsets, failure_reason
             )
             SELECT id, owner_id, title, category_id, planned_date, planned_time, status, notes,
                    created_at, completed_at, updated_at, planned_end_time, schedule_kind, priority,
                    repeat_rule, occurrence_overrides, parent_task_id, reminder_offsets, NULL
             FROM tasks;
             DROP TABLE tasks;
             ALTER TABLE tasks_v7 RENAME TO tasks;
             CREATE INDEX idx_tasks_owner_date ON tasks(owner_id, planned_date);
             CREATE INDEX idx_tasks_parent ON tasks(parent_task_id);
             PRAGMA user_version = 7;",
        )
        .map_err(|error| error.to_string())?;
    let mut check = transaction
        .prepare("PRAGMA foreign_key_check")
        .map_err(|error| error.to_string())?;
    if check.exists([]).map_err(|error| error.to_string())? {
        return Err("事项数据迁移后外键校验失败".to_string());
    }
    drop(check);
    transaction.commit().map_err(|error| error.to_string())
}

fn migrate_to_v8(conn: &Connection) -> Result<(), String> {
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    if !column_exists(&transaction, "users", "show_completed_all")? {
        transaction
            .execute_batch(
                "ALTER TABLE users ADD COLUMN show_completed_all INTEGER NOT NULL DEFAULT 0 CHECK(show_completed_all IN (0, 1));
                 ALTER TABLE users ADD COLUMN show_completed_week INTEGER NOT NULL DEFAULT 0 CHECK(show_completed_week IN (0, 1));
                 ALTER TABLE users ADD COLUMN show_completed_month INTEGER NOT NULL DEFAULT 0 CHECK(show_completed_month IN (0, 1));",
            )
            .map_err(|error| error.to_string())?;
    }
    transaction
        .execute_batch(
            "UPDATE users
             SET show_completed_all = show_completed,
                 show_completed_week = show_completed,
                 show_completed_month = show_completed;
             PRAGMA user_version = 8;",
        )
        .map_err(|error| error.to_string())?;
    transaction.commit().map_err(|error| error.to_string())
}

fn migrate_to_v9(conn: &Connection) -> Result<(), String> {
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    transaction
        .execute_batch("ALTER TABLE tasks ADD COLUMN sort_order INTEGER NOT NULL DEFAULT 0;")
        .map_err(|error| error.to_string())?;
    transaction
        .execute(
            "UPDATE tasks
             SET sort_order = (
               SELECT COUNT(*) FROM tasks sibling
               WHERE sibling.owner_id = tasks.owner_id
                 AND sibling.parent_task_id = tasks.parent_task_id
                 AND sibling.parent_task_id IS NOT NULL
                 AND (sibling.created_at < tasks.created_at
                   OR (sibling.created_at = tasks.created_at AND sibling.id < tasks.id))
             )
             WHERE parent_task_id IS NOT NULL",
            [],
        )
        .map_err(|error| error.to_string())?;
    transaction
        .execute_batch("PRAGMA user_version = 9;")
        .map_err(|error| error.to_string())?;
    transaction.commit().map_err(|error| error.to_string())
}

/// v12：同步所需的软删除墓碑、设备标识与待上传队列。
fn migrate_to_v12(conn: &Connection) -> Result<(), String> {
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    for table in [
        "categories",
        "tasks",
        "anniversaries",
        "anniversary_records",
    ] {
        if !column_exists(&transaction, table, "deleted_at")? {
            transaction
                .execute_batch(&format!(
                    "ALTER TABLE {table} ADD COLUMN deleted_at INTEGER;"
                ))
                .map_err(|error| error.to_string())?;
        }
        if !column_exists(&transaction, table, "device_id")? {
            transaction
                .execute_batch(&format!(
                    "ALTER TABLE {table} ADD COLUMN device_id TEXT NOT NULL DEFAULT '';"
                ))
                .map_err(|error| error.to_string())?;
        }
    }
    transaction
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS sync_outbox (
               owner_id TEXT NOT NULL,
               entity TEXT NOT NULL,
               entity_id TEXT NOT NULL,
               updated_at INTEGER NOT NULL,
               PRIMARY KEY (owner_id, entity, entity_id)
             );
             CREATE INDEX IF NOT EXISTS idx_categories_owner_updated ON categories(owner_id, updated_at);
             CREATE INDEX IF NOT EXISTS idx_tasks_owner_updated ON tasks(owner_id, updated_at);
             CREATE INDEX IF NOT EXISTS idx_anniversaries_owner_updated ON anniversaries(owner_id, updated_at);
             CREATE INDEX IF NOT EXISTS idx_anniversary_records_owner_updated ON anniversary_records(owner_id, updated_at);
             PRAGMA user_version = 12;",
        )
        .map_err(|error| error.to_string())?;
    transaction.commit().map_err(|error| error.to_string())
}

fn migrate_to_v13(conn: &Connection) -> Result<(), String> {
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    let repeating_tasks = {
        let mut statement = transaction
            .prepare(
                "SELECT id, owner_id, planned_date, occurrence_overrides
                 FROM tasks
                 WHERE parent_task_id IS NULL
                   AND deleted_at IS NULL
                   AND planned_date IS NOT NULL
                   AND json_valid(repeat_rule) = 1
                   AND COALESCE(json_extract(repeat_rule, '$.kind'), 'none') <> 'none'",
            )
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })
            .map_err(|error| error.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?;
        rows
    };
    let now = now_millis();
    for (task_id, owner_id, planned_date, occurrence_overrides) in repeating_tasks {
        if planned_date.trim().is_empty() {
            continue;
        }
        let done_ids = {
            let mut statement = transaction
                .prepare(
                    "SELECT id FROM tasks
                     WHERE owner_id = ?1 AND parent_task_id = ?2 AND status = 'done' AND deleted_at IS NULL
                     ORDER BY sort_order, created_at, id",
                )
                .map_err(|error| error.to_string())?;
            let rows = statement
                .query_map(params![owner_id, task_id], |row| row.get::<_, String>(0))
                .map_err(|error| error.to_string())?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|error| error.to_string())?
        };
        if done_ids.is_empty() {
            continue;
        }
        let mut overrides = match serde_json::from_str::<serde_json::Value>(&occurrence_overrides) {
            Ok(serde_json::Value::Object(value)) => value,
            _ => serde_json::Map::new(),
        };
        let entry = overrides
            .entry(planned_date)
            .or_insert_with(|| serde_json::json!({}));
        if !entry.is_object() {
            *entry = serde_json::json!({});
        }
        let entry = entry.as_object_mut().unwrap();
        let mut merged: Vec<String> = entry
            .get("childDoneIds")
            .and_then(serde_json::Value::as_array)
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| id.as_str().map(ToOwned::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        for id in done_ids {
            if !merged.contains(&id) {
                merged.push(id);
            }
        }
        entry.insert("childDoneIds".to_string(), serde_json::json!(merged));
        transaction
            .execute(
                "UPDATE tasks SET occurrence_overrides = ?1, updated_at = ?2 WHERE id = ?3",
                params![
                    serde_json::Value::Object(overrides).to_string(),
                    now,
                    task_id
                ],
            )
            .map_err(|error| error.to_string())?;
    }
    transaction
        .execute_batch("PRAGMA user_version = 13;")
        .map_err(|error| error.to_string())?;
    transaction.commit().map_err(|error| error.to_string())
}

fn migrate_to_v14(conn: &Connection) -> Result<(), String> {
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    if !column_exists(&transaction, "tasks", "progress")? {
        transaction
            .execute_batch(
                "ALTER TABLE tasks ADD COLUMN progress INTEGER NOT NULL DEFAULT 0 CHECK(progress BETWEEN 0 AND 100);",
            )
            .map_err(|error| error.to_string())?;
        transaction
            .execute_batch(
                "UPDATE tasks SET progress = 100 WHERE deleted_at IS NULL AND status = 'done';",
            )
            .map_err(|error| error.to_string())?;
        // 旧数据中的非重复父事项按已完成子事项回填；待完成父事项最高回填 99，避免未完成即显示满格。
        transaction
            .execute_batch(
                "UPDATE tasks SET progress = (
                    SELECT CAST(MIN(99, ROUND(100.0 * COUNT(CASE WHEN child.status = 'done' THEN 1 END) / COUNT(*))) AS INTEGER)
                    FROM tasks child
                    WHERE child.parent_task_id = tasks.id AND child.deleted_at IS NULL
                 )
                 WHERE deleted_at IS NULL
                   AND status = 'todo'
                   AND parent_task_id IS NULL
                   AND json_valid(repeat_rule) = 1
                   AND COALESCE(json_extract(repeat_rule, '$.kind'), 'none') = 'none'
                   AND EXISTS (SELECT 1 FROM tasks child WHERE child.parent_task_id = tasks.id AND child.deleted_at IS NULL);",
            )
            .map_err(|error| error.to_string())?;
    }
    transaction
        .execute_batch("PRAGMA user_version = 14;")
        .map_err(|error| error.to_string())?;
    transaction.commit().map_err(|error| error.to_string())
}

fn table_exists(conn: &Connection, table: &str) -> Result<bool, String> {
    conn.query_row(
        "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1",
        [table],
        |_| Ok(()),
    )
    .optional()
    .map(|value| value.is_some())
    .map_err(|error| error.to_string())
}

fn column_exists(conn: &Connection, table: &str, column: &str) -> Result<bool, String> {
    let mut statement = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|error| error.to_string())?;
    let columns = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|error| error.to_string())?;
    for value in columns {
        if value.map_err(|error| error.to_string())? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn needs_setup(conn: &Connection) -> Result<bool, String> {
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM users", [], |row| row.get(0))
        .map_err(|error| error.to_string())?;
    Ok(count == 0)
}

pub fn create_initial_account(
    conn: &Connection,
    input: &AccountInput,
) -> Result<UserSession, String> {
    if !needs_setup(conn)? {
        return Err("本机账号已创建，请直接登录".to_string());
    }
    validate_account(input)?;
    let now = now_millis();
    let user = UserSession {
        id: Uuid::new_v4().to_string(),
        username: input.username.trim().to_string(),
        display_name: input.username.trim().to_string(),
        show_completed_by_view: ShowCompletedByView {
            all: false,
            week: false,
            month: false,
        },
    };
    let hash = password_hash(&input.password)?;
    conn.execute(
        "INSERT INTO users (id, username, password_hash, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![user.id, user.username, hash, now],
    )
    .map_err(map_user_error)?;
    set_active_user(conn, &user.id)?;
    Ok(user)
}

pub fn login(conn: &Connection, input: &AccountInput) -> Result<UserSession, String> {
    validate_login(input)?;
    let row = conn
        .query_row(
            "SELECT id, username, password_hash, show_completed_all, show_completed_week, show_completed_month
             FROM users WHERE username = ?1 COLLATE NOCASE",
            [input.username.trim()],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    ShowCompletedByView {
                        all: row.get(3)?,
                        week: row.get(4)?,
                        month: row.get(5)?,
                    },
                ))
            },
        )
        .optional()
        .map_err(|error| error.to_string())?;
    let (id, username, hash, show_completed_by_view) =
        row.ok_or_else(|| "用户名或密码错误".to_string())?;
    let parsed = PasswordHash::new(&hash).map_err(|_| "本地账号数据异常".to_string())?;
    Argon2::default()
        .verify_password(input.password.as_bytes(), &parsed)
        .map_err(|_| "用户名或密码错误".to_string())?;
    set_active_user(conn, &id)?;
    Ok(UserSession {
        id,
        display_name: username.clone(),
        username,
        show_completed_by_view,
    })
}

pub fn active_user(conn: &Connection) -> Result<Option<UserSession>, String> {
    let id = conn
        .query_row(
            "SELECT setting_value FROM app_settings WHERE setting_key = ?1",
            [ACTIVE_USER_KEY],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    let Some(id) = id else { return Ok(None) };
    conn.query_row(
        "SELECT id, username, show_completed_all, show_completed_week, show_completed_month
         FROM users WHERE id = ?1",
        [id],
        |row| {
            let username: String = row.get(1)?;
            Ok(UserSession {
                id: row.get(0)?,
                display_name: username.clone(),
                username,
                show_completed_by_view: ShowCompletedByView {
                    all: row.get(2)?,
                    week: row.get(3)?,
                    month: row.get(4)?,
                },
            })
        },
    )
    .optional()
    .map_err(|error| error.to_string())
}

pub fn logout(conn: &Connection) -> Result<(), String> {
    conn.execute(
        "DELETE FROM app_settings WHERE setting_key = ?1",
        [ACTIVE_USER_KEY],
    )
    .map_err(|error| error.to_string())?;
    Ok(())
}

pub fn save_show_completed(
    conn: &Connection,
    owner_id: &str,
    view: TaskView,
    show_completed: bool,
) -> Result<bool, String> {
    let column = match view {
        TaskView::All => "show_completed_all",
        TaskView::Week => "show_completed_week",
        TaskView::Month => "show_completed_month",
    };
    let setting_key = match view {
        TaskView::All => SETTING_SHOW_TASKS,
        TaskView::Week => SETTING_SHOW_WEEK,
        TaskView::Month => SETTING_SHOW_MONTH,
    };
    let now = now_millis();
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    let changed = transaction
        .execute(
            &format!("UPDATE users SET {column} = ?1 WHERE id = ?2"),
            params![show_completed, owner_id],
        )
        .map_err(|error| error.to_string())?;
    if changed == 0 {
        return Err("账号不存在或无权修改".to_string());
    }
    enqueue_outbox(&transaction, owner_id, ENTITY_SETTING, setting_key, now)?;
    transaction.commit().map_err(|error| error.to_string())?;
    Ok(show_completed)
}

pub fn get_last_task_category(conn: &Connection, owner_id: &str) -> Result<Option<String>, String> {
    let key = last_task_category_key(owner_id);
    let category_id = conn
        .query_row(
            "SELECT setting_value FROM app_settings WHERE setting_key = ?1",
            [&key],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    let Some(category_id) = category_id else {
        return Ok(None);
    };
    let valid = conn
        .query_row(
            "SELECT 1 FROM categories WHERE id = ?1 AND owner_id = ?2 AND deleted_at IS NULL",
            params![category_id, owner_id],
            |_| Ok(()),
        )
        .optional()
        .map_err(|error| error.to_string())?
        .is_some();
    if valid {
        Ok(Some(category_id))
    } else {
        save_last_task_category(conn, owner_id, None)?;
        Ok(None)
    }
}

pub fn save_last_task_category(
    conn: &Connection,
    owner_id: &str,
    category_id: Option<&str>,
) -> Result<Option<String>, String> {
    let key = last_task_category_key(owner_id);
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    if !transaction
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM users WHERE id=?1)",
            [owner_id],
            |row| row.get::<_, bool>(0),
        )
        .map_err(|error| error.to_string())?
    {
        return Err("账号不存在或无权修改".to_string());
    }
    let category_id = category_id.map(str::trim).filter(|value| !value.is_empty());
    let category_id = verify_category(&transaction, owner_id, category_id)?;
    if let Some(id) = &category_id {
        transaction
            .execute(
                "INSERT INTO app_settings (setting_key, setting_value) VALUES (?1, ?2)
             ON CONFLICT(setting_key) DO UPDATE SET setting_value = excluded.setting_value",
                params![key, id],
            )
            .map_err(|error| error.to_string())?;
    } else {
        transaction
            .execute("DELETE FROM app_settings WHERE setting_key = ?1", [&key])
            .map_err(|error| error.to_string())?;
    }
    enqueue_outbox(
        &transaction,
        owner_id,
        ENTITY_SETTING,
        SETTING_LAST_CATEGORY,
        now_millis(),
    )?;
    transaction.commit().map_err(|error| error.to_string())?;
    Ok(category_id)
}

fn last_task_category_key(owner_id: &str) -> String {
    format!("{LAST_TASK_CATEGORY_KEY_PREFIX}{owner_id}")
}

pub fn get_last_task_priority(conn: &Connection, owner_id: &str) -> Result<Option<String>, String> {
    let key = last_task_priority_key(owner_id);
    let priority = conn
        .query_row(
            "SELECT setting_value FROM app_settings WHERE setting_key = ?1",
            [&key],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    let Some(priority) = priority else {
        return Ok(None);
    };
    if is_valid_priority(&priority) {
        Ok(Some(priority))
    } else {
        let transaction = conn
            .unchecked_transaction()
            .map_err(|error| error.to_string())?;
        transaction
            .execute("DELETE FROM app_settings WHERE setting_key = ?1", [&key])
            .map_err(|error| error.to_string())?;
        enqueue_outbox(
            &transaction,
            owner_id,
            ENTITY_SETTING,
            SETTING_LAST_PRIORITY,
            now_millis(),
        )?;
        transaction.commit().map_err(|error| error.to_string())?;
        Ok(None)
    }
}

pub fn save_last_task_priority(
    conn: &Connection,
    owner_id: &str,
    priority: &str,
) -> Result<String, String> {
    if !is_valid_priority(priority) {
        return Err("优先级无效".to_string());
    }
    let owner_exists = conn
        .query_row("SELECT 1 FROM users WHERE id = ?1", [owner_id], |_| Ok(()))
        .optional()
        .map_err(|error| error.to_string())?
        .is_some();
    if !owner_exists {
        return Err("账号不存在或无权修改".to_string());
    }
    let key = last_task_priority_key(owner_id);
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    transaction
        .execute(
            "INSERT INTO app_settings (setting_key, setting_value) VALUES (?1, ?2)
         ON CONFLICT(setting_key) DO UPDATE SET setting_value = excluded.setting_value",
            params![key, priority],
        )
        .map_err(|error| error.to_string())?;
    enqueue_outbox(
        &transaction,
        owner_id,
        ENTITY_SETTING,
        SETTING_LAST_PRIORITY,
        now_millis(),
    )?;
    transaction.commit().map_err(|error| error.to_string())?;
    Ok(priority.to_string())
}

fn last_task_priority_key(owner_id: &str) -> String {
    format!("{LAST_TASK_PRIORITY_KEY_PREFIX}{owner_id}")
}

fn is_valid_priority(priority: &str) -> bool {
    [
        "urgent_important",
        "important_not_urgent",
        "urgent_not_important",
        "not_urgent_not_important",
    ]
    .contains(&priority)
}

pub fn list_categories(conn: &Connection, owner_id: &str) -> Result<Vec<Category>, String> {
    let mut statement = conn.prepare("SELECT id, name, color, icon, sort_order FROM categories WHERE owner_id = ?1 AND deleted_at IS NULL ORDER BY sort_order, name COLLATE NOCASE")
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([owner_id], |row| {
            Ok(Category {
                id: row.get(0)?,
                name: row.get(1)?,
                color: row.get(2)?,
                icon: row.get(3)?,
                sort_order: row.get(4)?,
            })
        })
        .map_err(|error| error.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())
}

pub fn save_category(
    conn: &Connection,
    owner_id: &str,
    input: CategoryInput,
) -> Result<Category, String> {
    let name = input.name.trim();
    if name.is_empty() || name.chars().count() > 20 {
        return Err("分类名称需为 1 至 20 个字符".to_string());
    }
    if !is_hex_color(&input.color) {
        return Err("请选择有效的分类颜色".to_string());
    }
    if !is_category_icon(&input.icon) {
        return Err("请选择有效的分类图标".to_string());
    }
    let now = now_millis();
    let id = input.id.unwrap_or_else(|| Uuid::new_v4().to_string());
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    let device_id = local_device_id(&transaction)?;
    let changed = transaction.execute(
        "INSERT INTO categories (id, owner_id, name, color, icon, sort_order, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, ?8)
         ON CONFLICT(id) DO UPDATE SET name = excluded.name, color = excluded.color, icon = excluded.icon, sort_order = excluded.sort_order, updated_at = excluded.updated_at, device_id = excluded.device_id WHERE categories.owner_id = excluded.owner_id AND categories.deleted_at IS NULL",
        params![id, owner_id, name, input.color, input.icon, input.sort_order, now, device_id],
    ).map_err(map_category_error)?;
    if changed == 0 {
        return Err("分类不存在或无权修改".to_string());
    }
    enqueue_outbox(&transaction, owner_id, ENTITY_CATEGORY, &id, now)?;
    transaction.commit().map_err(|error| error.to_string())?;
    Ok(Category {
        id,
        name: name.to_string(),
        color: input.color,
        icon: input.icon,
        sort_order: input.sort_order,
    })
}

pub fn delete_category(conn: &Connection, owner_id: &str, category_id: &str) -> Result<(), String> {
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    let now = now_millis();
    let device_id = local_device_id(&transaction)?;
    let changed = transaction
        .execute(
            "UPDATE categories SET deleted_at = ?3, updated_at = ?3, device_id = ?4
         WHERE id = ?1 AND owner_id = ?2 AND deleted_at IS NULL",
            params![category_id, owner_id, now, device_id],
        )
        .map_err(|error| error.to_string())?;
    if changed == 0 {
        return Err("分类不存在或无权删除".to_string());
    }
    enqueue_outbox(&transaction, owner_id, ENTITY_CATEGORY, category_id, now)?;
    write_tasks(&transaction, owner_id,
        "UPDATE tasks SET category_id = NULL, updated_at = ?1 WHERE owner_id = ?2 AND category_id = ?3",
        params![now, owner_id, category_id], now)?;
    let cleared = transaction
        .execute(
            "DELETE FROM app_settings WHERE setting_key = ?1 AND setting_value = ?2",
            params![last_task_category_key(owner_id), category_id],
        )
        .map_err(|error| error.to_string())?;
    if cleared > 0 {
        enqueue_outbox(
            &transaction,
            owner_id,
            ENTITY_SETTING,
            SETTING_LAST_CATEGORY,
            now,
        )?;
    }
    transaction.commit().map_err(|error| error.to_string())
}

pub fn list_tasks(conn: &Connection, owner_id: &str) -> Result<Vec<Task>, String> {
    let mut statement = conn.prepare(
        "SELECT tasks.id, tasks.title, tasks.category_id, categories.name, categories.color, categories.icon, tasks.planned_date, tasks.planned_time, tasks.planned_end_time, tasks.schedule_kind, tasks.priority, tasks.repeat_rule, tasks.occurrence_overrides, tasks.reminder_offsets, tasks.sort_order, tasks.parent_task_id, tasks.status, tasks.notes, tasks.created_at, tasks.completed_at, tasks.updated_at, tasks.failure_reason, tasks.progress
         FROM tasks LEFT JOIN categories ON categories.id = tasks.category_id AND categories.owner_id = tasks.owner_id AND categories.deleted_at IS NULL
         WHERE tasks.owner_id = ?1 AND tasks.deleted_at IS NULL
         ORDER BY CASE WHEN tasks.planned_date IS NULL THEN 1 ELSE 0 END, tasks.planned_date, tasks.planned_time, tasks.created_at DESC",
    ).map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([owner_id], task_from_row)
        .map_err(|error| error.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())
}

fn occurrence_child_done_ids(overrides_json: &str, date: &str) -> HashSet<String> {
    serde_json::from_str::<serde_json::Value>(overrides_json)
        .ok()
        .and_then(|value| value.get(date).cloned())
        .and_then(|entry| entry.get("childDoneIds").cloned())
        .and_then(|ids| ids.as_array().cloned())
        .map(|ids| {
            ids.iter()
                .filter_map(|id| id.as_str().map(ToOwned::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

pub fn list_task_children(
    conn: &Connection,
    owner_id: &str,
    parent_task_id: &str,
    occurrence_date: Option<&str>,
) -> Result<Vec<Task>, String> {
    let parent = get_task(conn, owner_id, parent_task_id)?
        .ok_or_else(|| "事项不存在或无权修改".to_string())?;
    if let Some(date) = occurrence_date {
        validate_date(Some(date))?;
    }
    let mut statement = conn
        .prepare(
            "SELECT tasks.id, tasks.title, tasks.category_id, categories.name, categories.color, categories.icon, tasks.planned_date, tasks.planned_time, tasks.planned_end_time, tasks.schedule_kind, tasks.priority, tasks.repeat_rule, tasks.occurrence_overrides, tasks.reminder_offsets, tasks.sort_order, tasks.parent_task_id, tasks.status, tasks.notes, tasks.created_at, tasks.completed_at, tasks.updated_at, tasks.failure_reason, tasks.progress
             FROM tasks LEFT JOIN categories ON categories.id = tasks.category_id AND categories.owner_id = tasks.owner_id AND categories.deleted_at IS NULL
             WHERE tasks.owner_id = ?1 AND tasks.deleted_at IS NULL AND tasks.parent_task_id = ?2
             ORDER BY tasks.sort_order, tasks.created_at, tasks.id",
        )
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map(params![owner_id, parent_task_id], task_from_row)
        .map_err(|error| error.to_string())?;
    let mut children = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    if let Some(date) = occurrence_date {
        if !is_non_repeating_task(&parent) {
            let done_ids = occurrence_child_done_ids(&parent.occurrence_overrides, date);
            for child in &mut children {
                child.status = if done_ids.contains(&child.id) {
                    "done".to_string()
                } else {
                    "todo".to_string()
                };
                child.completed_at = None;
            }
        }
    }
    Ok(children)
}

pub fn reschedule_overdue_tasks(
    conn: &Connection,
    owner_id: &str,
    today: &str,
) -> Result<usize, String> {
    validate_date(Some(today))?;
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    let now = now_millis();
    let changed = write_tasks(
        &transaction,
        owner_id,
        "UPDATE tasks
             SET planned_date = ?1, updated_at = ?2
             WHERE owner_id = ?3 AND deleted_at IS NULL
               AND status = 'todo'
               AND planned_date IS NOT NULL
               AND planned_date < ?1
               AND parent_task_id IS NULL
               AND json_valid(repeat_rule) = 1
               AND json_extract(repeat_rule, '$.kind') = 'none'",
        params![today, now, owner_id],
        now,
    )?;
    transaction.commit().map_err(|error| error.to_string())?;
    Ok(changed)
}

pub fn save_task(conn: &Connection, owner_id: &str, input: TaskInput) -> Result<Task, String> {
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    let conn = &transaction;
    let title = input.title.trim();
    if title.is_empty() || title.chars().count() > 120 {
        return Err("事项标题需为 1 至 120 个字符".to_string());
    }
    validate_date(input.planned_date.as_deref())?;
    validate_time(input.planned_time.as_deref())?;
    validate_time(input.planned_end_time.as_deref())?;
    validate_task_options(&input)?;
    let failure_reason = normalize_failure_reason(input.failure_reason.as_deref())?;
    let category_id = verify_category(conn, owner_id, input.category_id.as_deref())?;
    let now = now_millis();
    let id = input.id.unwrap_or_else(|| Uuid::new_v4().to_string());
    let existing = get_task(conn, owner_id, &id)?;
    let occurrence_overrides = normalize_occurrence_overrides(&input.occurrence_overrides)?;
    let occurrence_overrides =
        preserve_terminal_override_history(existing.as_ref(), &occurrence_overrides)?;
    if let Some(parent_id) = input.parent_task_id.as_deref() {
        if parent_id == id || get_task(conn, owner_id, parent_id)?.is_none() {
            return Err("父事项不存在或无权使用".to_string());
        }
    }
    let changed = write_tasks(conn, owner_id,
        "INSERT INTO tasks (id, owner_id, title, category_id, planned_date, planned_time, planned_end_time, schedule_kind, priority, repeat_rule, occurrence_overrides, reminder_offsets, parent_task_id, status, failure_reason, notes, created_at, completed_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 'todo', NULL, ?14, ?15, NULL, ?15)
         ON CONFLICT(id) DO UPDATE SET title = excluded.title, category_id = excluded.category_id, planned_date = excluded.planned_date, planned_time = excluded.planned_time, planned_end_time = excluded.planned_end_time, schedule_kind = excluded.schedule_kind, priority = excluded.priority, repeat_rule = excluded.repeat_rule, occurrence_overrides = excluded.occurrence_overrides, reminder_offsets = excluded.reminder_offsets, parent_task_id = excluded.parent_task_id, status = CASE WHEN json_valid(excluded.repeat_rule) = 1 AND COALESCE(json_extract(excluded.repeat_rule, '$.kind'), 'none') <> 'none' THEN 'todo' ELSE tasks.status END, failure_reason = CASE WHEN json_valid(excluded.repeat_rule) = 1 AND COALESCE(json_extract(excluded.repeat_rule, '$.kind'), 'none') <> 'none' THEN NULL WHEN tasks.status = 'failed' THEN ?16 ELSE NULL END, completed_at = CASE WHEN json_valid(excluded.repeat_rule) = 1 AND COALESCE(json_extract(excluded.repeat_rule, '$.kind'), 'none') <> 'none' THEN NULL ELSE tasks.completed_at END, progress = CASE WHEN json_valid(excluded.repeat_rule) = 1 AND COALESCE(json_extract(excluded.repeat_rule, '$.kind'), 'none') <> 'none' THEN 0 ELSE tasks.progress END, notes = excluded.notes, updated_at = excluded.updated_at WHERE tasks.owner_id = excluded.owner_id AND tasks.deleted_at IS NULL",
        params![id, owner_id, title, category_id, input.planned_date, input.planned_time, input.planned_end_time, input.schedule_kind, input.priority, input.repeat_rule, occurrence_overrides, serde_json::to_string(&input.reminder_offsets).map_err(|error| error.to_string())?, input.parent_task_id, input.notes.trim(), now, failure_reason], now,
    )?;
    if changed == 0 {
        return Err("事项不存在或无权修改".to_string());
    }
    let result = get_task(conn, owner_id, &id)?.ok_or_else(|| "事项保存失败".to_string())?;
    transaction.commit().map_err(|error| error.to_string())?;
    Ok(result)
}

/// 调用方持有业务事务；仅为实际写入的事项更新设备标识并入队。
fn write_tasks<P: rusqlite::Params>(
    conn: &Connection,
    owner_id: &str,
    sql: &str,
    parameters: P,
    now: i64,
) -> Result<usize, String> {
    let ids = {
        let mut statement = conn
            .prepare(&format!("{sql} RETURNING id"))
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map(parameters, |row| row.get::<_, String>(0))
            .map_err(|error| error.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?
    };
    let device_id = local_device_id(conn)?;
    for id in &ids {
        conn.execute(
            "UPDATE tasks SET device_id = ?1 WHERE id = ?2 AND owner_id = ?3",
            params![device_id, id, owner_id],
        )
        .map_err(|error| error.to_string())?;
        enqueue_outbox(conn, owner_id, ENTITY_TASK, id, now)?;
    }
    Ok(ids.len())
}

fn tombstone_task(
    conn: &Connection,
    owner_id: &str,
    task_id: &str,
    now: i64,
) -> Result<(), String> {
    get_task(conn, owner_id, task_id)?.ok_or_else(|| "事项不存在或无权删除".to_string())?;
    write_tasks(conn, owner_id,
        "WITH RECURSIVE descendants(id) AS (
            SELECT id FROM tasks WHERE id = ?1 AND owner_id = ?2
            UNION SELECT t.id FROM tasks t JOIN descendants d ON t.parent_task_id = d.id WHERE t.owner_id = ?2
         ) UPDATE tasks SET deleted_at = ?3, updated_at = ?3
         WHERE owner_id = ?2 AND id IN (SELECT id FROM descendants) AND deleted_at IS NULL",
        params![task_id, owner_id, now], now)?;
    Ok(())
}

pub fn delete_task(conn: &Connection, owner_id: &str, task_id: &str) -> Result<(), String> {
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    tombstone_task(&transaction, owner_id, task_id, now_millis())?;
    transaction.commit().map_err(|error| error.to_string())
}

pub fn sync_task_children(
    conn: &Connection,
    owner_id: &str,
    input: TaskChildrenInput,
) -> Result<Vec<Task>, String> {
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    let parent = get_task(&transaction, owner_id, &input.parent_task_id)?
        .ok_or_else(|| "事项不存在或无权修改".to_string())?;
    let occurrence_date = input.occurrence_date.as_deref();
    if let Some(date) = occurrence_date {
        validate_date(Some(date))?;
        if is_non_repeating_task(&parent) {
            return Err("非重复事项不支持按出现保存子事项".to_string());
        }
    }

    let mut deleted_ids = HashSet::new();
    for child_id in &input.deleted_ids {
        if !deleted_ids.insert(child_id.clone()) {
            return Err("子事项删除列表重复".to_string());
        }
        let child = get_task(&transaction, owner_id, child_id)?
            .filter(|child| child.parent_task_id.as_deref() == Some(input.parent_task_id.as_str()))
            .ok_or_else(|| "子事项不存在或无权修改".to_string())?;
        tombstone_task(&transaction, owner_id, &child.id, now_millis())?;
    }

    let now = now_millis();
    let mut done_ids = Vec::new();
    for child in &input.children {
        if child.status == "done" {
            if let Some(id) = child.id.as_ref() {
                if !deleted_ids.contains(id) && !done_ids.contains(id) {
                    done_ids.push(id.clone());
                }
            }
        }
    }
    let mut seen_ids = HashSet::new();
    let mut seen_sort_orders = HashSet::new();
    for child in input.children {
        if child.sort_order < 0 || !seen_sort_orders.insert(child.sort_order) {
            return Err("子事项顺序无效".to_string());
        }
        sync_child_task(
            &transaction,
            owner_id,
            &input.parent_task_id,
            child,
            now,
            &mut seen_ids,
            occurrence_date.is_some(),
        )?;
    }
    if let Some(date) = occurrence_date {
        write_occurrence_child_status(
            &transaction,
            owner_id,
            &parent,
            date,
            &done_ids,
            &deleted_ids,
            now,
        )?;
    } else {
        sync_parent_status_from_children(&transaction, owner_id, &parent, now)?;
    }
    transaction.commit().map_err(|error| error.to_string())?;
    list_task_children(conn, owner_id, &input.parent_task_id, occurrence_date)
}

fn write_occurrence_child_status(
    conn: &Connection,
    owner_id: &str,
    parent: &Task,
    date: &str,
    done_ids: &[String],
    deleted_ids: &HashSet<String>,
    now: i64,
) -> Result<(), String> {
    let mut overrides =
        match serde_json::from_str::<serde_json::Value>(&parent.occurrence_overrides) {
            Ok(serde_json::Value::Object(value)) => value,
            _ => serde_json::Map::new(),
        };
    if !deleted_ids.is_empty() {
        for entry in overrides.values_mut() {
            let Some(object) = entry.as_object_mut() else {
                continue;
            };
            let Some(ids) = object.get_mut("childDoneIds") else {
                continue;
            };
            if let Some(array) = ids.as_array_mut() {
                array.retain(|id| id.as_str().is_some_and(|id| !deleted_ids.contains(id)));
            }
        }
    }
    let entry = overrides
        .entry(date.to_string())
        .or_insert_with(|| serde_json::json!({}));
    if !entry.is_object() {
        *entry = serde_json::json!({});
    }
    let child_total: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM tasks WHERE owner_id = ?1 AND parent_task_id = ?2 AND deleted_at IS NULL",
            params![owner_id, parent.id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    let done_count = done_ids.len() as i64;
    let entry = entry.as_object_mut().unwrap();
    entry.insert("childDoneIds".to_string(), serde_json::json!(done_ids));
    // 无子事项时只维护 childDoneIds，不覆盖用户手动设置的本次状态与进度。
    if child_total > 0 {
        let progress = if done_count >= child_total {
            100
        } else {
            ((done_count as f64 / child_total as f64) * 100.0)
                .round()
                .min(99.0) as i64
        };
        entry.insert("progress".to_string(), serde_json::json!(progress));
        if entry.get("status").and_then(serde_json::Value::as_str) != Some("failed") {
            entry.insert(
                "status".to_string(),
                serde_json::json!(if done_count >= child_total {
                    "done"
                } else {
                    "todo"
                }),
            );
            entry.insert("failureReason".to_string(), serde_json::Value::Null);
        }
    }
    let merged = normalize_occurrence_overrides(&serde_json::Value::Object(overrides).to_string())?;
    write_tasks(
        conn,
        owner_id,
        "UPDATE tasks SET occurrence_overrides = ?1, updated_at = ?2 WHERE id = ?3 AND owner_id = ?4 AND deleted_at IS NULL",
        params![merged, now, parent.id, owner_id],
        now,
    )?;
    Ok(())
}

fn sync_parent_status_from_children(
    conn: &Connection,
    owner_id: &str,
    parent: &Task,
    now: i64,
) -> Result<(), String> {
    if parent.parent_task_id.is_some()
        || parent.status == "failed"
        || !is_non_repeating_task(parent)
    {
        return Ok(());
    }
    let (child_count, unfinished_count): (i64, i64) = conn
        .query_row(
            "SELECT COUNT(*), COUNT(CASE WHEN status != 'done' THEN 1 END)
             FROM tasks WHERE owner_id = ?1 AND parent_task_id = ?2 AND deleted_at IS NULL",
            params![owner_id, parent.id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|error| error.to_string())?;
    if child_count == 0 {
        return Ok(());
    }
    let progress = if unfinished_count == 0 {
        100
    } else {
        (((child_count - unfinished_count) as f64 / child_count as f64) * 100.0)
            .round()
            .min(99.0) as i64
    };
    write_tasks(conn, owner_id,
        "UPDATE tasks SET progress = ?1,
            status = CASE WHEN ?1 >= 100 THEN 'done' WHEN status = 'done' THEN 'todo' ELSE status END,
            failure_reason = CASE WHEN ?1 >= 100 OR status = 'done' THEN NULL ELSE failure_reason END,
            completed_at = CASE WHEN ?1 >= 100 THEN ?2 WHEN status = 'done' THEN NULL ELSE completed_at END,
            updated_at = ?2
         WHERE id = ?3 AND owner_id = ?4 AND deleted_at IS NULL",
        params![progress, now, parent.id, owner_id], now,
    )?;
    Ok(())
}

fn is_non_repeating_task(task: &Task) -> bool {
    matches!(
        serde_json::from_str::<serde_json::Value>(&task.repeat_rule),
        Ok(serde_json::Value::Object(rule)) if rule.get("kind").and_then(serde_json::Value::as_str) == Some("none")
    )
}

fn sync_child_task(
    conn: &Connection,
    owner_id: &str,
    parent_task_id: &str,
    child: TaskChildInput,
    now: i64,
    seen_ids: &mut HashSet<String>,
    preserve_status: bool,
) -> Result<(), String> {
    let title = child.title.trim();
    if title.is_empty() || title.chars().count() > 120 {
        return Err("子事项标题需为 1 至 120 个字符".to_string());
    }
    if !["todo", "done"].contains(&child.status.as_str()) {
        return Err("子事项状态无效".to_string());
    }
    if child.sort_order < 0 {
        return Err("子事项顺序无效".to_string());
    }
    let status = if preserve_status {
        "todo"
    } else {
        child.status.as_str()
    };
    let completed_at = if status == "done" { Some(now) } else { None };
    if let Some(id) = child.id {
        if !seen_ids.insert(id.clone()) {
            return Err("子事项重复".to_string());
        }
        let changed = if preserve_status {
            write_tasks(conn, owner_id,
                "UPDATE tasks SET title = ?1, sort_order = ?2, updated_at = ?3 WHERE id = ?4 AND owner_id = ?5 AND parent_task_id = ?6 AND deleted_at IS NULL",
                params![title, child.sort_order, now, id, owner_id, parent_task_id], now,
            )?
        } else {
            write_tasks(conn, owner_id,
                "UPDATE tasks SET title = ?1, status = ?2, failure_reason = NULL, completed_at = ?3, sort_order = ?4, updated_at = ?5 WHERE id = ?6 AND owner_id = ?7 AND parent_task_id = ?8 AND deleted_at IS NULL",
                params![title, status, completed_at, child.sort_order, now, id, owner_id, parent_task_id], now,
            )?
        };
        if changed == 0 {
            return Err("子事项不存在或无权修改".to_string());
        }
        return Ok(());
    }

    write_tasks(conn, owner_id,
        "INSERT INTO tasks (id, owner_id, title, category_id, planned_date, planned_time, planned_end_time, schedule_kind, priority, repeat_rule, occurrence_overrides, reminder_offsets, sort_order, parent_task_id, status, failure_reason, notes, created_at, completed_at, updated_at)
         VALUES (?1, ?2, ?3, NULL, NULL, NULL, NULL, 'all_day', 'not_urgent_not_important', '{\"kind\":\"none\"}', '{}', '[]', ?4, ?5, ?6, NULL, '', ?7, ?8, ?7)",
        params![Uuid::new_v4().to_string(), owner_id, title, child.sort_order, parent_task_id, status, now, completed_at], now,
    )?;
    Ok(())
}

pub fn set_task_status(
    conn: &Connection,
    owner_id: &str,
    task_id: &str,
    status: &str,
    failure_reason: Option<&str>,
) -> Result<Task, String> {
    if !["todo", "done", "failed"].contains(&status) {
        return Err("事项状态无效".to_string());
    }
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    let current = get_task(&transaction, owner_id, task_id)?
        .ok_or_else(|| "事项不存在或无权修改".to_string())?;
    if status == "failed" && current.parent_task_id.is_some() {
        return Err("子事项不支持标记失败".to_string());
    }
    let reason = if status == "failed" {
        normalize_failure_reason(failure_reason)?
    } else {
        None
    };
    let now = now_millis();
    write_tasks(&transaction, owner_id,
        "UPDATE tasks SET status = ?1, failure_reason = ?2, completed_at = ?3, progress = CASE WHEN ?1 = 'done' THEN 100 WHEN ?1 = 'todo' AND status = 'done' THEN 0 ELSE progress END, updated_at = ?4 WHERE id = ?5 AND owner_id = ?6 AND deleted_at IS NULL",
        params![status, reason, if status == "done" { Some(now) } else { None }, now, task_id, owner_id], now,
    )?;
    if status == "todo" && current.status == "done" {
        write_tasks(&transaction, owner_id,
                "UPDATE tasks SET status = 'todo', failure_reason = NULL, completed_at = NULL, progress = 0, updated_at = ?1 WHERE owner_id = ?2 AND parent_task_id = ?3 AND deleted_at IS NULL",
                params![now, owner_id, task_id], now,
            )?;
    }
    transaction.commit().map_err(|error| error.to_string())?;
    get_task(conn, owner_id, task_id)?.ok_or_else(|| "事项修改失败".to_string())
}

pub fn set_task_progress(
    conn: &Connection,
    owner_id: &str,
    task_id: &str,
    progress: i64,
) -> Result<Task, String> {
    if !(0..100).contains(&progress) {
        return Err("进度需为 0 至 99，完成事项请使用完成操作".to_string());
    }
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    let current = get_task(&transaction, owner_id, task_id)?
        .ok_or_else(|| "事项不存在或无权修改".to_string())?;
    if current.parent_task_id.is_some() {
        return Err("子事项不支持设置进度".to_string());
    }
    if !is_non_repeating_task(&current) {
        return Err("重复事项请按单次出现设置进度".to_string());
    }
    if current.status != "todo" {
        return Err("请在恢复为待完成后调整进度".to_string());
    }
    let child_count: i64 = transaction
        .query_row(
            "SELECT COUNT(*) FROM tasks WHERE owner_id = ?1 AND parent_task_id = ?2 AND deleted_at IS NULL",
            params![owner_id, task_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    if child_count > 0 {
        return Err("有子事项时进度由子事项完成数自动计算".to_string());
    }
    let now = now_millis();
    write_tasks(&transaction, owner_id,
        "UPDATE tasks SET progress = ?1, updated_at = ?2 WHERE id = ?3 AND owner_id = ?4 AND deleted_at IS NULL",
        params![progress, now, task_id, owner_id], now,
    )?;
    transaction.commit().map_err(|error| error.to_string())?;
    get_task(conn, owner_id, task_id)?.ok_or_else(|| "事项修改失败".to_string())
}

pub fn count_unfinished_task_children(
    conn: &Connection,
    owner_id: &str,
    task_id: &str,
) -> Result<usize, String> {
    get_task(conn, owner_id, task_id)?.ok_or_else(|| "事项不存在或无权修改".to_string())?;
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM tasks WHERE owner_id = ?1 AND parent_task_id = ?2 AND deleted_at IS NULL AND status != 'done'",
            params![owner_id, task_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    usize::try_from(count).map_err(|error| error.to_string())
}

pub fn complete_task_with_children(
    conn: &Connection,
    owner_id: &str,
    task_id: &str,
) -> Result<Task, String> {
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    let current = get_task(&transaction, owner_id, task_id)?
        .ok_or_else(|| "事项不存在或无权修改".to_string())?;
    if current.status == "done" {
        transaction.commit().map_err(|error| error.to_string())?;
        return Ok(current);
    }

    let now = now_millis();
    write_tasks(&transaction, owner_id,
            "UPDATE tasks SET status = 'done', failure_reason = NULL, completed_at = ?1, progress = 100, updated_at = ?1 WHERE owner_id = ?2 AND parent_task_id = ?3 AND status != 'done' AND deleted_at IS NULL",
            params![now, owner_id, task_id], now,
        )?;
    write_tasks(&transaction, owner_id,
            "UPDATE tasks SET status = 'done', failure_reason = NULL, completed_at = ?1, progress = 100, updated_at = ?1 WHERE id = ?2 AND owner_id = ?3 AND deleted_at IS NULL",
            params![now, task_id, owner_id], now,
        )?;
    transaction.commit().map_err(|error| error.to_string())?;
    get_task(conn, owner_id, task_id)?.ok_or_else(|| "事项修改失败".to_string())
}

pub fn reschedule_task(
    conn: &Connection,
    owner_id: &str,
    task_id: &str,
    planned_date: Option<String>,
) -> Result<Task, String> {
    validate_date(planned_date.as_deref())?;
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    let now = now_millis();
    let changed = write_tasks(&transaction, owner_id,
            "UPDATE tasks SET planned_date = ?1, updated_at = ?2 WHERE id = ?3 AND owner_id = ?4 AND deleted_at IS NULL",
            params![planned_date, now, task_id, owner_id], now,
        )?;
    if changed == 0 {
        return Err("事项不存在或无权修改".to_string());
    }
    let result =
        get_task(&transaction, owner_id, task_id)?.ok_or_else(|| "事项修改失败".to_string())?;
    transaction.commit().map_err(|error| error.to_string())?;
    Ok(result)
}

fn get_task(conn: &Connection, owner_id: &str, task_id: &str) -> Result<Option<Task>, String> {
    conn.query_row(
        "SELECT tasks.id, tasks.title, tasks.category_id, categories.name, categories.color, categories.icon, tasks.planned_date, tasks.planned_time, tasks.planned_end_time, tasks.schedule_kind, tasks.priority, tasks.repeat_rule, tasks.occurrence_overrides, tasks.reminder_offsets, tasks.sort_order, tasks.parent_task_id, tasks.status, tasks.notes, tasks.created_at, tasks.completed_at, tasks.updated_at, tasks.failure_reason, tasks.progress
         FROM tasks LEFT JOIN categories ON categories.id = tasks.category_id AND categories.owner_id = tasks.owner_id AND categories.deleted_at IS NULL WHERE tasks.id = ?1 AND tasks.owner_id = ?2 AND tasks.deleted_at IS NULL",
        params![task_id, owner_id], task_from_row,
    ).optional().map_err(|error| error.to_string())
}

fn task_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Task> {
    Ok(Task {
        id: row.get(0)?,
        title: row.get(1)?,
        category_id: row.get(2)?,
        category_name: row.get(3)?,
        category_color: row.get(4)?,
        category_icon: row.get(5)?,
        planned_date: row.get(6)?,
        planned_time: row.get(7)?,
        planned_end_time: row.get(8)?,
        schedule_kind: row.get(9)?,
        priority: row.get(10)?,
        repeat_rule: row.get(11)?,
        occurrence_overrides: row.get(12)?,
        reminder_offsets: serde_json::from_str(&row.get::<_, String>(13)?).unwrap_or_default(),
        sort_order: row.get(14)?,
        parent_task_id: row.get(15)?,
        status: row.get(16)?,
        notes: row.get(17)?,
        created_at: row.get(18)?,
        completed_at: row.get(19)?,
        updated_at: row.get(20)?,
        failure_reason: row.get(21)?,
        progress: row.get(22)?,
    })
}

fn normalize_failure_reason(value: Option<&str>) -> Result<Option<String>, String> {
    let value = value.map(str::trim).filter(|value| !value.is_empty());
    if value.is_some_and(|value| value.chars().count() > 1000) {
        return Err("失败理由不能超过 1000 个字符".to_string());
    }
    Ok(value.map(ToOwned::to_owned))
}

fn normalize_occurrence_overrides(value: &str) -> Result<String, String> {
    let mut parsed: serde_json::Value =
        serde_json::from_str(value).map_err(|_| "重复事项实例配置无效".to_string())?;
    let overrides = parsed
        .as_object_mut()
        .ok_or_else(|| "重复事项实例配置无效".to_string())?;
    for override_value in overrides.values_mut() {
        let override_item = override_value
            .as_object_mut()
            .ok_or_else(|| "重复事项实例配置无效".to_string())?;
        let status = override_item
            .get("status")
            .map(|value| {
                value
                    .as_str()
                    .filter(|status| ["todo", "done", "failed"].contains(status))
                    .map(ToOwned::to_owned)
                    .ok_or_else(|| "重复事项实例状态无效".to_string())
            })
            .transpose()?;
        let reason = match override_item.get("failureReason") {
            Some(serde_json::Value::String(reason)) => Some(reason.clone()),
            Some(serde_json::Value::Null) | None => None,
            Some(_) => return Err("重复事项实例失败理由无效".to_string()),
        };
        if override_item.contains_key("failureReason") || status.as_deref() == Some("failed") {
            let normalized = if status.as_deref() == Some("failed") {
                normalize_failure_reason(reason.as_deref())?
            } else {
                None
            };
            override_item.insert(
                "failureReason".to_string(),
                normalized
                    .map(serde_json::Value::String)
                    .unwrap_or(serde_json::Value::Null),
            );
        }
        if let Some(value) = override_item.get("progress") {
            if value.as_u64().is_none_or(|progress| progress > 100) {
                return Err("重复事项实例进度无效".to_string());
            }
        }
        if let Some(value) = override_item.get_mut("childDoneIds") {
            let array = value
                .as_array()
                .ok_or_else(|| "重复事项实例子事项状态无效".to_string())?;
            if array.len() > 500
                || array.iter().any(|id| match id.as_str() {
                    Some(id) => id.trim().is_empty(),
                    None => true,
                })
            {
                return Err("重复事项实例子事项状态无效".to_string());
            }
            let mut seen = HashSet::new();
            let mut deduped = Vec::with_capacity(array.len());
            for id in array {
                let id = id.as_str().unwrap().trim();
                if seen.insert(id.to_string()) {
                    deduped.push(serde_json::Value::String(id.to_string()));
                }
            }
            *value = serde_json::Value::Array(deduped);
        }
    }
    serde_json::to_string(&parsed).map_err(|error| error.to_string())
}

fn preserve_terminal_override_history(
    existing: Option<&Task>,
    value: &str,
) -> Result<String, String> {
    let Some(existing) = existing else {
        return Ok(value.to_string());
    };
    let mut parsed: serde_json::Value =
        serde_json::from_str(value).map_err(|_| "重复事项实例配置无效".to_string())?;
    let overrides = parsed
        .as_object_mut()
        .ok_or_else(|| "重复事项实例配置无效".to_string())?;
    let snapshot = serde_json::json!({
        "title": existing.title,
        "categoryId": existing.category_id,
        "plannedTime": existing.planned_time,
        "plannedEndTime": existing.planned_end_time,
        "scheduleKind": existing.schedule_kind,
        "priority": existing.priority,
        "reminderOffsets": existing.reminder_offsets,
        "notes": existing.notes,
        "repeatRule": existing.repeat_rule,
    });
    let snapshot = snapshot
        .as_object()
        .ok_or_else(|| "重复事项实例配置无效".to_string())?;
    for override_value in overrides.values_mut() {
        let Some(override_item) = override_value.as_object_mut() else {
            return Err("重复事项实例配置无效".to_string());
        };
        let terminal = matches!(
            override_item
                .get("status")
                .and_then(serde_json::Value::as_str),
            Some("done") | Some("failed")
        );
        if !terminal || override_item.get("deleted") == Some(&serde_json::Value::Bool(true)) {
            continue;
        }
        for (key, field) in snapshot {
            override_item
                .entry(key.clone())
                .or_insert_with(|| field.clone());
        }
    }
    serde_json::to_string(&parsed).map_err(|error| error.to_string())
}

fn set_active_user(conn: &Connection, user_id: &str) -> Result<(), String> {
    conn.execute("INSERT INTO app_settings (setting_key, setting_value) VALUES (?1, ?2) ON CONFLICT(setting_key) DO UPDATE SET setting_value = excluded.setting_value", params![ACTIVE_USER_KEY, user_id]).map_err(|error| error.to_string())?;
    Ok(())
}

fn verify_category(
    conn: &Connection,
    owner_id: &str,
    category_id: Option<&str>,
) -> Result<Option<String>, String> {
    let Some(category_id) = category_id.filter(|value| !value.trim().is_empty()) else {
        return Ok(None);
    };
    let exists = conn
        .query_row(
            "SELECT 1 FROM categories WHERE id = ?1 AND owner_id = ?2 AND deleted_at IS NULL",
            params![category_id, owner_id],
            |_| Ok(()),
        )
        .optional()
        .map_err(|error| error.to_string())?
        .is_some();
    if !exists {
        return Err("所选分类不存在或无权使用".to_string());
    }
    Ok(Some(category_id.to_string()))
}

fn validate_account(input: &AccountInput) -> Result<(), String> {
    if input.username.trim().chars().count() < 2 || input.username.trim().chars().count() > 24 {
        return Err("用户名需为 2 至 24 个字符".to_string());
    }
    if input.password.chars().count() < 6 {
        return Err("密码至少需要 6 个字符".to_string());
    }
    Ok(())
}

fn validate_login(input: &AccountInput) -> Result<(), String> {
    if input.username.trim().is_empty() || input.password.is_empty() {
        return Err("用户名和密码不能为空".to_string());
    }
    Ok(())
}

fn password_hash(value: &str) -> Result<String, String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(value.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|error| error.to_string())
}

fn validate_date(value: Option<&str>) -> Result<(), String> {
    let Some(value) = value.filter(|value| !value.trim().is_empty()) else {
        return Ok(());
    };
    if NaiveDate::parse_from_str(value, "%Y-%m-%d").is_ok() {
        Ok(())
    } else {
        Err("计划日期格式无效".to_string())
    }
}

fn validate_time(value: Option<&str>) -> Result<(), String> {
    let Some(value) = value.filter(|value| !value.trim().is_empty()) else {
        return Ok(());
    };
    if NaiveTime::parse_from_str(value, "%H:%M").is_ok() {
        Ok(())
    } else {
        Err("计划时间格式无效".to_string())
    }
}

fn validate_task_options(input: &TaskInput) -> Result<(), String> {
    if !["all_day", "point", "range"].contains(&input.schedule_kind.as_str()) {
        return Err("时间类型无效".to_string());
    }
    if ![
        "urgent_important",
        "important_not_urgent",
        "urgent_not_important",
        "not_urgent_not_important",
    ]
    .contains(&input.priority.as_str())
    {
        return Err("优先级无效".to_string());
    }
    if input.schedule_kind != "all_day"
        && (input.planned_date.is_none() || input.planned_time.is_none())
    {
        return Err("定时事项需要设置日期和时间".to_string());
    }
    if input.schedule_kind == "range"
        && (input.planned_time.is_none()
            || input.planned_end_time.is_none()
            || input.planned_time >= input.planned_end_time)
    {
        return Err("时间段的结束时间必须晚于开始时间".to_string());
    }
    if input.repeat_rule.len() > 4000 || input.occurrence_overrides.len() > 20000 {
        return Err("重复事项配置过长".to_string());
    }
    if input.reminder_offsets.len() > 3
        || input
            .reminder_offsets
            .iter()
            .any(|offset| ![0, 5, 15, 30, 60, 120].contains(offset))
        || input
            .reminder_offsets
            .windows(2)
            .any(|pair| pair[0] >= pair[1])
    {
        return Err("提醒设置无效，最多可选 3 个预设提醒".to_string());
    }
    if !input.reminder_offsets.is_empty()
        && (input.parent_task_id.is_some()
            || input.planned_date.is_none()
            || input.planned_time.is_none()
            || input.schedule_kind == "all_day")
    {
        return Err("提醒需要设置主事项的具体日期和时间".to_string());
    }
    Ok(())
}

pub fn backup_app_data(
    app: &tauri::AppHandle,
    backup_path: String,
    password: String,
) -> Result<String, String> {
    let database_path = app_db_path(app)?;
    create_encrypted_backup(&database_path, Path::new(&backup_path), &password)?;
    Ok(backup_path)
}

pub fn restore_app_data(
    app: &tauri::AppHandle,
    backup_path: String,
    password: String,
) -> Result<String, String> {
    let database_path = app_db_path(app)?;
    let restored_bytes = decrypt_backup_file(Path::new(&backup_path), &password)?;
    let restore_path = temporary_database_path(&database_path, "restore");
    write_new_file(&restore_path, &restored_bytes)?;
    if let Err(error) = prepare_restored_database(&restore_path) {
        let _ = fs::remove_file(&restore_path);
        remove_sqlite_sidecars(&restore_path);
        return Err(error);
    }

    let rollback_path =
        backup_directory(app)?.join(format!("before-restore-{}.suitime-backup", now_millis()));
    if let Err(error) = create_encrypted_backup(&database_path, &rollback_path, &password) {
        let _ = fs::remove_file(&restore_path);
        return Err(error);
    }
    replace_database_file(&database_path, &restore_path)?;
    Ok(format!(
        "数据已恢复，恢复前备份已保存到 {}",
        rollback_path.display()
    ))
}

fn backup_directory(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let directory = app_db_path(app)?
        .parent()
        .ok_or_else(|| "无法确定本地数据目录".to_string())?
        .join("backups");
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    Ok(directory)
}

fn create_encrypted_backup(
    source: &Path,
    destination: &Path,
    password: &str,
) -> Result<(), String> {
    let snapshot = snapshot_database(source)?;
    let encrypted = encrypt_backup(&snapshot, password)?;
    write_new_file(destination, &encrypted)
}

fn snapshot_database(source: &Path) -> Result<Vec<u8>, String> {
    if !source.is_file() {
        return Err("当前没有可备份的本地数据".to_string());
    }
    let snapshot_path = temporary_database_path(source, "snapshot");
    let result = (|| {
        let conn = Connection::open(source).map_err(|error| error.to_string())?;
        configure_connection(&conn)?;
        let target = snapshot_path.to_string_lossy().replace('\'', "''");
        conn.execute_batch(&format!("VACUUM INTO '{target}'"))
            .map_err(|error| error.to_string())?;
        fs::read(&snapshot_path).map_err(|error| error.to_string())
    })();
    let _ = fs::remove_file(&snapshot_path);
    result
}

fn encrypt_backup(snapshot: &[u8], password: &str) -> Result<Vec<u8>, String> {
    validate_backup_password(password)?;
    if snapshot.len() as u64 > MAX_BACKUP_SIZE {
        return Err("本地数据过大，暂不支持导出".to_string());
    }
    let mut salt = [0_u8; BACKUP_SALT_LENGTH];
    let mut nonce = [0_u8; BACKUP_NONCE_LENGTH];
    OsRng.fill_bytes(&mut salt);
    OsRng.fill_bytes(&mut nonce);
    let cipher = Aes256Gcm::new_from_slice(&backup_key(password, &salt)?)
        .map_err(|_| "无法创建备份加密器".to_string())?;
    let encrypted = cipher
        .encrypt(Nonce::from_slice(&nonce), snapshot)
        .map_err(|_| "备份加密失败".to_string())?;
    let mut result =
        Vec::with_capacity(BACKUP_MAGIC.len() + salt.len() + nonce.len() + encrypted.len());
    result.extend_from_slice(BACKUP_MAGIC);
    result.extend_from_slice(&salt);
    result.extend_from_slice(&nonce);
    result.extend_from_slice(&encrypted);
    Ok(result)
}

fn decrypt_backup_file(path: &Path, password: &str) -> Result<Vec<u8>, String> {
    let metadata = fs::metadata(path).map_err(|_| "无法读取备份文件".to_string())?;
    if metadata.len()
        > MAX_BACKUP_SIZE
            + BACKUP_MAGIC.len() as u64
            + BACKUP_SALT_LENGTH as u64
            + BACKUP_NONCE_LENGTH as u64
            + 16
    {
        return Err("备份文件过大，已拒绝恢复".to_string());
    }
    let encrypted = fs::read(path).map_err(|_| "无法读取备份文件".to_string())?;
    decrypt_backup(&encrypted, password)
}

fn decrypt_backup(encrypted: &[u8], password: &str) -> Result<Vec<u8>, String> {
    validate_backup_password(password)?;
    let header_length = BACKUP_MAGIC.len() + BACKUP_SALT_LENGTH + BACKUP_NONCE_LENGTH;
    if encrypted.len() <= header_length || !encrypted.starts_with(BACKUP_MAGIC) {
        return Err("备份文件格式无效".to_string());
    }
    let salt_start = BACKUP_MAGIC.len();
    let nonce_start = salt_start + BACKUP_SALT_LENGTH;
    let cipher =
        Aes256Gcm::new_from_slice(&backup_key(password, &encrypted[salt_start..nonce_start])?)
            .map_err(|_| "无法创建备份解密器".to_string())?;
    cipher
        .decrypt(
            Nonce::from_slice(&encrypted[nonce_start..header_length]),
            &encrypted[header_length..],
        )
        .map_err(|_| "备份密码错误或文件已损坏".to_string())
}

fn backup_key(password: &str, salt: &[u8]) -> Result<[u8; 32], String> {
    let mut key = [0_u8; 32];
    Argon2::default()
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|_| "无法生成备份密钥".to_string())?;
    Ok(key)
}

fn validate_backup_password(password: &str) -> Result<(), String> {
    if password.chars().count() < 8 {
        return Err("备份密码至少需要 8 个字符".to_string());
    }
    Ok(())
}

fn validate_database_file(path: &Path) -> Result<(), String> {
    let conn = Connection::open(path).map_err(|_| "备份中的数据库无法打开".to_string())?;
    let check: String = conn
        .query_row("PRAGMA quick_check", [], |row| row.get(0))
        .map_err(|_| "备份中的数据库无法校验".to_string())?;
    if check != "ok" {
        return Err("备份中的数据库已损坏".to_string());
    }
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|_| "备份中的数据库无法校验".to_string())?;
    if version > SCHEMA_VERSION {
        return Err("备份来自更高版本的客户端，请升级应用后再恢复".to_string());
    }
    let category_table = if version < 3 { "tags" } else { "categories" };
    if version >= 11
        && !table_exists(&conn, "anniversary_records").map_err(|error| error.to_string())?
    {
        return Err("备份中的纪念记录不完整".to_string());
    }
    if version >= 10 && !table_exists(&conn, "anniversaries").map_err(|error| error.to_string())? {
        return Err("备份中的纪念日数据不完整".to_string());
    }
    for table in ["users", "app_settings", category_table, "tasks"] {
        if !table_exists(&conn, table).map_err(|_| "备份中的数据库无法校验".to_string())?
        {
            return Err("备份不属于岁岁时光或版本过旧".to_string());
        }
    }
    Ok(())
}

fn prepare_restored_database(path: &Path) -> Result<(), String> {
    validate_database_file(path)?;
    let conn = Connection::open(path).map_err(|error| error.to_string())?;
    initialize(&conn)?;
    let transaction = conn
        .unchecked_transaction()
        .map_err(|error| error.to_string())?;
    crate::sync_repo::reset_sync_state(&transaction)?;
    transaction.commit().map_err(|error| error.to_string())?;
    conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
        .map_err(|error| error.to_string())?;
    conn.close().map_err(|(_, error)| error.to_string())
}

fn replace_database_file(database_path: &Path, restored_path: &Path) -> Result<(), String> {
    let displaced_path = temporary_database_path(database_path, "previous");
    fs::rename(database_path, &displaced_path).map_err(|error| error.to_string())?;
    remove_sqlite_sidecars(database_path);
    if let Err(error) = fs::rename(restored_path, database_path) {
        let _ = fs::rename(&displaced_path, database_path);
        return Err(error.to_string());
    }
    let _ = fs::remove_file(displaced_path);
    Ok(())
}

fn temporary_database_path(database_path: &Path, purpose: &str) -> PathBuf {
    let parent = database_path.parent().unwrap_or_else(|| Path::new("."));
    parent.join(format!(".sui-time-{purpose}-{}.sqlite3", Uuid::new_v4()))
}

fn remove_sqlite_sidecars(database_path: &Path) {
    for suffix in ["-wal", "-shm"] {
        let _ = fs::remove_file(format!("{}{}", database_path.display(), suffix));
    }
}

fn write_new_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| error.to_string())?;
    file.write_all(bytes).map_err(|error| error.to_string())?;
    file.sync_all().map_err(|error| error.to_string())
}

fn is_hex_color(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value.chars().skip(1).all(|char| char.is_ascii_hexdigit())
}

fn is_category_icon(value: &str) -> bool {
    [
        "tags",
        "briefcase-business",
        "house",
        "book-open",
        "heart-pulse",
        "dumbbell",
        "wallet-cards",
        "users-round",
        "plane",
        "utensils",
        "shopping-bag",
        "target",
        "lightbulb",
    ]
    .contains(&value)
}

pub(crate) fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

pub fn today_string() -> String {
    Local::now().date_naive().format("%Y-%m-%d").to_string()
}

fn map_user_error(error: rusqlite::Error) -> String {
    if error.to_string().contains("UNIQUE constraint failed") {
        "该用户名已存在".to_string()
    } else {
        error.to_string()
    }
}

fn map_category_error(error: rusqlite::Error) -> String {
    if error.to_string().contains("UNIQUE constraint failed") {
        "已存在同名分类".to_string()
    } else {
        error.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        initialize(&conn).unwrap();
        conn
    }
    fn account(name: &str) -> AccountInput {
        AccountInput {
            username: name.to_string(),
            password: "password123".to_string(),
        }
    }

    fn task_input(
        title: &str,
        planned_date: Option<&str>,
        planned_time: Option<&str>,
        repeat_rule: &str,
        parent_task_id: Option<String>,
    ) -> TaskInput {
        TaskInput {
            id: None,
            title: title.to_string(),
            category_id: None,
            planned_date: planned_date.map(str::to_string),
            planned_time: planned_time.map(str::to_string),
            planned_end_time: None,
            schedule_kind: if planned_time.is_some() {
                "point".to_string()
            } else {
                "all_day".to_string()
            },
            priority: "not_urgent_not_important".to_string(),
            repeat_rule: repeat_rule.to_string(),
            occurrence_overrides: "{}".to_string(),
            reminder_offsets: vec![],
            parent_task_id,
            failure_reason: None,
            notes: String::new(),
        }
    }

    #[test]
    fn task_tombstones_include_descendants_and_reject_later_writes() {
        let conn = memory_db();
        conn.execute(
            "INSERT INTO users(id,username,password_hash,created_at) VALUES('one','甲','unused',0)",
            [],
        )
        .unwrap();
        let parent = save_task(
            &conn,
            "one",
            task_input("父", None, None, r#"{"kind":"none"}"#, None),
        )
        .unwrap();
        let child = save_task(
            &conn,
            "one",
            task_input(
                "子",
                None,
                None,
                r#"{"kind":"none"}"#,
                Some(parent.id.clone()),
            ),
        )
        .unwrap();
        let grandchild = save_task(
            &conn,
            "one",
            task_input(
                "孙",
                None,
                None,
                r#"{"kind":"none"}"#,
                Some(child.id.clone()),
            ),
        )
        .unwrap();
        conn.execute("DELETE FROM sync_outbox", []).unwrap();
        delete_task(&conn, "one", &parent.id).unwrap();
        let device = local_device_id(&conn).unwrap();
        for id in [&parent.id, &child.id, &grandchild.id] {
            let (deleted, updated, row_device): (i64, i64, String) = conn
                .query_row(
                    "SELECT deleted_at,updated_at,device_id FROM tasks WHERE id=?1",
                    [id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .unwrap();
            assert_eq!(deleted, updated);
            assert_eq!(row_device, device);
            assert!(get_task(&conn, "one", id).unwrap().is_none());
            assert!(reschedule_task(&conn, "one", id, None).is_err());
        }
        assert_eq!(crate::sync_repo::pending_count(&conn, "one").unwrap(), 3);
        assert!(list_tasks(&conn, "one").unwrap().is_empty());
        assert_eq!(
            reschedule_overdue_tasks(&conn, "one", "2026-01-01").unwrap(),
            0
        );
        let mut draft = task_input("不能复活", None, None, r#"{"kind":"none"}"#, None);
        draft.id = Some(parent.id.clone());
        assert!(save_task(&conn, "one", draft).is_err());
        assert!(delete_task(&conn, "one", &parent.id).is_err());
    }

    #[test]
    fn outbox_failure_rolls_back_task_and_setting_writes() {
        let conn = memory_db();
        conn.execute(
            "INSERT INTO users(id,username,password_hash,created_at) VALUES('one','甲','unused',0)",
            [],
        )
        .unwrap();
        let task = save_task(
            &conn,
            "one",
            task_input("原始", None, None, r#"{"kind":"none"}"#, None),
        )
        .unwrap();
        conn.execute("DELETE FROM sync_outbox", []).unwrap();
        conn.execute_batch("CREATE TRIGGER fail_outbox BEFORE INSERT ON sync_outbox BEGIN SELECT RAISE(ABORT,'blocked'); END;").unwrap();
        assert!(delete_task(&conn, "one", &task.id).is_err());
        assert!(set_task_status(&conn, "one", &task.id, "done", None).is_err());
        assert!(reschedule_task(&conn, "one", &task.id, Some("2026-01-01".into())).is_err());
        assert!(save_last_task_priority(&conn, "one", "urgent_important").is_err());
        assert!(save_show_completed(&conn, "one", TaskView::All, true).is_err());
        assert!(get_last_task_priority(&conn, "one").unwrap().is_none());
        let saved = get_task(&conn, "one", &task.id).unwrap().unwrap();
        assert_eq!(saved.status, "todo");
        assert!(saved.planned_date.is_none());
        assert_eq!(crate::sync_repo::pending_count(&conn, "one").unwrap(), 0);
    }

    #[test]
    fn restored_database_clears_sync_context_and_preserves_business_data() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("restore.sqlite3");
        {
            let conn = Connection::open(&path).unwrap();
            initialize(&conn).unwrap();
            conn.execute("INSERT INTO users(id,username,password_hash,created_at) VALUES('one','甲','unused',0)", []).unwrap();
            save_task(
                &conn,
                "one",
                task_input("保留", None, None, r#"{"kind":"none"}"#, None),
            )
            .unwrap();
            conn.execute(
                "INSERT INTO app_settings VALUES('sync_account:one','{}')",
                [],
            )
            .unwrap();
        }
        prepare_restored_database(&path).unwrap();
        let conn = Connection::open(&path).unwrap();
        assert_eq!(list_tasks(&conn, "one").unwrap().len(), 1);
        assert_eq!(crate::sync_repo::pending_count(&conn, "one").unwrap(), 0);
        assert!(crate::sync_repo::read_account(&conn, "one")
            .unwrap()
            .is_none());
        assert_eq!(
            conn.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            14
        );
    }

    #[test]
    fn setup_login_and_session_work() {
        let conn = memory_db();
        assert!(needs_setup(&conn).unwrap());
        let user = create_initial_account(&conn, &account("岁岁")).unwrap();
        assert!(!user.show_completed_by_view.all);
        assert!(!user.show_completed_by_view.week);
        assert!(!user.show_completed_by_view.month);
        assert_eq!(active_user(&conn).unwrap().unwrap().id, user.id);
        logout(&conn).unwrap();
        assert!(active_user(&conn).unwrap().is_none());
        assert_eq!(login(&conn, &account("岁岁")).unwrap().username, "岁岁");
    }

    #[test]
    fn v6_migration_adds_hidden_completed_preference() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE users (
               id TEXT PRIMARY KEY,
               username TEXT NOT NULL UNIQUE COLLATE NOCASE,
               password_hash TEXT NOT NULL,
               created_at INTEGER NOT NULL
             );
             INSERT INTO users VALUES ('user-1', '旧账号', 'unused', 0);
             PRAGMA user_version = 5;",
        )
        .unwrap();

        migrate_to_v6(&conn).unwrap();

        assert!(column_exists(&conn, "users", "show_completed").unwrap());
        assert!(!conn
            .query_row(
                "SELECT show_completed FROM users WHERE id = 'user-1'",
                [],
                |row| row.get::<_, bool>(0)
            )
            .unwrap());
        assert_eq!(
            conn.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            6
        );
    }

    #[test]
    fn v8_migration_copies_legacy_completed_preference_to_each_view() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE users (
               id TEXT PRIMARY KEY,
               username TEXT NOT NULL UNIQUE COLLATE NOCASE,
               password_hash TEXT NOT NULL,
               created_at INTEGER NOT NULL,
               show_completed INTEGER NOT NULL DEFAULT 0 CHECK(show_completed IN (0, 1))
             );
             INSERT INTO users VALUES ('show-user', '显示终态', 'unused', 0, 1);
             INSERT INTO users VALUES ('hide-user', '隐藏终态', 'unused', 0, 0);
             PRAGMA user_version = 7;",
        )
        .unwrap();

        migrate_to_v8(&conn).unwrap();

        assert!(column_exists(&conn, "users", "show_completed_all").unwrap());
        assert!(column_exists(&conn, "users", "show_completed_week").unwrap());
        assert!(column_exists(&conn, "users", "show_completed_month").unwrap());
        for user_id in ["show-user", "hide-user"] {
            let expected = user_id == "show-user";
            let values = conn
                .query_row(
                    "SELECT show_completed_all, show_completed_week, show_completed_month FROM users WHERE id = ?1",
                    [user_id],
                    |row| Ok((row.get::<_, bool>(0)?, row.get::<_, bool>(1)?, row.get::<_, bool>(2)?)),
                )
                .unwrap();
            assert_eq!(values, (expected, expected, expected));
        }
        assert_eq!(
            conn.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            8
        );
    }

    #[test]
    fn v7_migration_preserves_parent_tasks_and_supports_failed_status() {
        let conn = Connection::open_in_memory().unwrap();
        configure_connection(&conn).unwrap();
        migrate_to_v1(&conn).unwrap();
        migrate_to_v2(&conn).unwrap();
        migrate_to_v3(&conn).unwrap();
        migrate_to_v4(&conn).unwrap();
        migrate_to_v5(&conn).unwrap();
        migrate_to_v6(&conn).unwrap();
        conn.execute(
            "INSERT INTO users (id, username, password_hash, created_at) VALUES ('user-1', '迁移用户', 'unused', 0)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO tasks (id, owner_id, title, status, notes, created_at, updated_at) VALUES ('parent', 'user-1', '父事项', 'todo', '', 1, 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO tasks (id, owner_id, title, parent_task_id, status, notes, created_at, updated_at) VALUES ('child', 'user-1', '子事项', 'parent', 'done', '', 2, 2)",
            [],
        )
        .unwrap();

        initialize(&conn).unwrap();

        assert_eq!(
            conn.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            SCHEMA_VERSION
        );
        assert!(column_exists(&conn, "tasks", "failure_reason").unwrap());
        assert_eq!(
            conn.query_row(
                "SELECT parent_task_id FROM tasks WHERE id = 'child'",
                [],
                |row| row.get::<_, String>(0)
            )
            .unwrap(),
            "parent"
        );
        assert!(!conn
            .prepare("PRAGMA foreign_key_check")
            .unwrap()
            .exists([])
            .unwrap());
        assert!(conn
            .execute(
                "UPDATE tasks SET status = 'invalid' WHERE id = 'parent'",
                []
            )
            .is_err());
    }

    #[test]
    fn failed_status_reason_and_transitions_are_validated() {
        let conn = memory_db();
        let owner = create_initial_account(&conn, &account("失败状态用户")).unwrap();
        conn.execute(
            "INSERT INTO users (id, username, password_hash, created_at) VALUES ('user-b', '其他用户', 'unused', 0)",
            [],
        )
        .unwrap();
        let task = save_task(
            &conn,
            &owner.id,
            task_input("验证失败状态", None, None, r#"{"kind":"none"}"#, None),
        )
        .unwrap();
        let child = save_task(
            &conn,
            &owner.id,
            task_input(
                "不支持失败的子事项",
                None,
                None,
                r#"{"kind":"none"}"#,
                Some(task.id.clone()),
            ),
        )
        .unwrap();

        let failed =
            set_task_status(&conn, &owner.id, &task.id, "failed", Some("  暂时不考虑  ")).unwrap();
        assert_eq!(failed.status, "failed");
        assert_eq!(failed.failure_reason.as_deref(), Some("暂时不考虑"));
        assert!(failed.completed_at.is_none());
        assert!(set_task_status(&conn, "user-b", &task.id, "todo", None).is_err());
        assert!(set_task_status(&conn, &owner.id, &task.id, "invalid", None).is_err());
        assert!(set_task_status(
            &conn,
            &owner.id,
            &task.id,
            "failed",
            Some(&"理".repeat(1001)),
        )
        .is_err());
        assert!(set_task_status(&conn, &owner.id, &child.id, "failed", None).is_err());

        let done = set_task_status(&conn, &owner.id, &task.id, "done", Some("不会保留")).unwrap();
        assert_eq!(done.status, "done");
        assert!(done.failure_reason.is_none());
        assert!(done.completed_at.is_some());

        let restored = set_task_status(&conn, &owner.id, &task.id, "todo", None).unwrap();
        assert_eq!(restored.status, "todo");
        assert!(restored.failure_reason.is_none());
        assert!(restored.completed_at.is_none());
    }

    #[test]
    fn show_completed_preferences_are_view_scoped_and_user_scoped() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("preference.sqlite3");
        let owner_id = {
            let conn = Connection::open(&path).unwrap();
            initialize(&conn).unwrap();
            let owner = create_initial_account(&conn, &account("偏好用户")).unwrap();
            assert!(!owner.show_completed_by_view.all);
            assert!(save_show_completed(&conn, &owner.id, TaskView::All, true).unwrap());
            assert!(save_show_completed(&conn, &owner.id, TaskView::Month, true).unwrap());
            conn.execute(
                "INSERT INTO users (id, username, password_hash, created_at) VALUES ('user-b', '其他用户', 'unused', 0)",
                [],
            )
            .unwrap();
            let other_user_preferences = conn
                .query_row(
                    "SELECT show_completed_all, show_completed_week, show_completed_month FROM users WHERE id = 'user-b'",
                    [],
                    |row| Ok((row.get::<_, bool>(0)?, row.get::<_, bool>(1)?, row.get::<_, bool>(2)?)),
                )
                .unwrap();
            assert_eq!(other_user_preferences, (false, false, false));
            assert!(save_show_completed(&conn, "missing-user", TaskView::Week, true).is_err());
            owner.id
        };

        let reopened = Connection::open(&path).unwrap();
        initialize(&reopened).unwrap();
        let active = active_user(&reopened).unwrap().unwrap();
        assert_eq!(active.id, owner_id);
        assert!(active.show_completed_by_view.all);
        assert!(!active.show_completed_by_view.week);
        assert!(active.show_completed_by_view.month);
        logout(&reopened).unwrap();
        let logged_in = login(&reopened, &account("偏好用户")).unwrap();
        assert!(logged_in.show_completed_by_view.all);
        assert!(!logged_in.show_completed_by_view.week);
        assert!(logged_in.show_completed_by_view.month);
    }

    #[test]
    fn task_view_rejects_unknown_values() {
        assert!(serde_json::from_str::<TaskView>(r#""all""#).is_ok());
        assert!(serde_json::from_str::<TaskView>(r#""invalid""#).is_err());
    }

    #[test]
    fn v12_migration_preserves_rows_and_adds_sync_columns() {
        let conn = Connection::open_in_memory().unwrap();
        configure_connection(&conn).unwrap();
        for table in [
            "categories",
            "tasks",
            "anniversaries",
            "anniversary_records",
        ] {
            conn.execute_batch(&format!(
                "CREATE TABLE {table}(id TEXT, owner_id TEXT, updated_at INTEGER); INSERT INTO {table} VALUES('old','one',123);"
            )).unwrap();
        }
        conn.execute_batch("PRAGMA user_version=11;").unwrap();
        migrate_to_v12(&conn).unwrap();
        migrate_to_v12(&conn).unwrap();
        for table in [
            "categories",
            "tasks",
            "anniversaries",
            "anniversary_records",
        ] {
            let row: (String, i64, Option<i64>, String) = conn
                .query_row(
                    &format!("SELECT id,updated_at,deleted_at,device_id FROM {table}"),
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                )
                .unwrap();
            assert_eq!(row, ("old".into(), 123, None, String::new()));
        }
        assert!(table_exists(&conn, "sync_outbox").unwrap());
        assert_eq!(
            conn.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            12
        );
    }

    #[test]
    fn deleted_children_are_excluded_from_status_counts_and_writes() {
        let conn = memory_db();
        conn.execute(
            "INSERT INTO users(id,username,password_hash,created_at) VALUES('one','甲','unused',0)",
            [],
        )
        .unwrap();
        let parent = save_task(
            &conn,
            "one",
            task_input("父", None, None, r#"{"kind":"none"}"#, None),
        )
        .unwrap();
        let child = save_task(
            &conn,
            "one",
            task_input(
                "子",
                None,
                None,
                r#"{"kind":"none"}"#,
                Some(parent.id.clone()),
            ),
        )
        .unwrap();
        delete_task(&conn, "one", &child.id).unwrap();
        assert!(list_task_children(&conn, "one", &parent.id, None)
            .unwrap()
            .is_empty());
        assert_eq!(
            count_unfinished_task_children(&conn, "one", &parent.id).unwrap(),
            0
        );
        let before: (i64, i64) = conn
            .query_row(
                "SELECT deleted_at,updated_at FROM tasks WHERE id=?1",
                [&child.id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        complete_task_with_children(&conn, "one", &parent.id).unwrap();
        set_task_status(&conn, "one", &parent.id, "todo", None).unwrap();
        let after: (i64, i64) = conn
            .query_row(
                "SELECT deleted_at,updated_at FROM tasks WHERE id=?1",
                [&child.id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(before, after);
    }

    #[test]
    fn migration_records_current_schema_version() {
        let conn = memory_db();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
    }

    #[test]
    fn legacy_tags_are_migrated_to_categories_with_icons() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE users (id TEXT PRIMARY KEY, username TEXT NOT NULL, password_hash TEXT NOT NULL, created_at INTEGER NOT NULL);
             CREATE TABLE tags (id TEXT PRIMARY KEY, owner_id TEXT NOT NULL, name TEXT NOT NULL, color TEXT NOT NULL, sort_order INTEGER NOT NULL, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL);
             CREATE TABLE tasks (id TEXT PRIMARY KEY, owner_id TEXT NOT NULL, title TEXT NOT NULL, tag_id TEXT, planned_date TEXT, planned_time TEXT, status TEXT NOT NULL, notes TEXT NOT NULL, created_at INTEGER NOT NULL, completed_at INTEGER, updated_at INTEGER NOT NULL, planned_end_time TEXT, schedule_kind TEXT NOT NULL DEFAULT 'all_day', priority TEXT NOT NULL DEFAULT 'not_urgent_not_important', repeat_rule TEXT NOT NULL DEFAULT '{\"kind\":\"none\"}', occurrence_overrides TEXT NOT NULL DEFAULT '{}', parent_task_id TEXT REFERENCES tasks(id) ON DELETE CASCADE);
             INSERT INTO users VALUES ('user-1', '旧用户', 'unused', 0);
             INSERT INTO tags VALUES ('category-1', 'user-1', '工作安排', '#4F8EF7', 0, 0, 0);
             INSERT INTO tasks VALUES ('task-1', 'user-1', '完成方案', 'category-1', NULL, NULL, 'todo', '', 0, NULL, 0, NULL, 'all_day', 'not_urgent_not_important', '{\"kind\":\"none\"}', '{}', NULL);
             PRAGMA user_version = 2;",
        )
        .unwrap();

        initialize(&conn).unwrap();

        assert!(table_exists(&conn, "categories").unwrap());
        assert!(!table_exists(&conn, "tags").unwrap());
        assert_eq!(
            conn.query_row(
                "SELECT icon FROM categories WHERE id = 'category-1'",
                [],
                |row| row.get::<_, String>(0)
            )
            .unwrap(),
            "briefcase-business"
        );
        assert_eq!(
            conn.query_row(
                "SELECT category_id FROM tasks WHERE id = 'task-1'",
                [],
                |row| row.get::<_, String>(0)
            )
            .unwrap(),
            "category-1"
        );
    }

    #[test]
    fn legacy_backup_schema_is_accepted() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("legacy.sqlite3");
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE users (id TEXT PRIMARY KEY);
             CREATE TABLE app_settings (setting_key TEXT PRIMARY KEY, setting_value TEXT NOT NULL);
             CREATE TABLE tags (id TEXT PRIMARY KEY);
             CREATE TABLE tasks (id TEXT PRIMARY KEY, tag_id TEXT);
             PRAGMA user_version = 2;",
        )
        .unwrap();
        drop(conn);

        assert!(validate_database_file(&path).is_ok());
    }

    #[test]
    fn deleting_category_detaches_tasks() {
        let conn = memory_db();
        let user = create_initial_account(&conn, &account("用户甲")).unwrap();
        let category = save_category(
            &conn,
            &user.id,
            CategoryInput {
                id: None,
                name: "工作".to_string(),
                color: "#4F8EF7".to_string(),
                icon: "briefcase-business".to_string(),
                sort_order: 0,
            },
        )
        .unwrap();
        let task = save_task(
            &conn,
            &user.id,
            TaskInput {
                id: None,
                title: "完成方案".to_string(),
                category_id: Some(category.id.clone()),
                planned_date: Some("2026-07-16".to_string()),
                planned_time: None,
                planned_end_time: None,
                schedule_kind: "all_day".to_string(),
                priority: "not_urgent_not_important".to_string(),
                repeat_rule: "{\"kind\":\"none\"}".to_string(),
                occurrence_overrides: "{}".to_string(),
                reminder_offsets: vec![],
                parent_task_id: None,
                failure_reason: None,
                notes: String::new(),
            },
        )
        .unwrap();
        conn.execute("DELETE FROM sync_outbox", []).unwrap();
        delete_category(&conn, &user.id, &category.id).unwrap();
        assert!(list_categories(&conn, &user.id).unwrap().is_empty());
        assert!(verify_category(&conn, &user.id, Some(&category.id)).is_err());
        assert_eq!(crate::sync_repo::pending_count(&conn, &user.id).unwrap(), 2);
        let device = local_device_id(&conn).unwrap();
        for (table, id) in [("categories", &category.id), ("tasks", &task.id)] {
            let row_device: String = conn
                .query_row(
                    &format!("SELECT device_id FROM {table} WHERE id=?1"),
                    [id],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(row_device, device);
        }
        assert!(conn
            .query_row(
                "SELECT deleted_at FROM categories WHERE id=?1",
                [&category.id],
                |row| row.get::<_, Option<i64>>(0)
            )
            .unwrap()
            .is_some());
        assert!(get_task(&conn, &user.id, &task.id)
            .unwrap()
            .unwrap()
            .category_id
            .is_none());
    }

    #[test]
    fn last_task_category_is_account_scoped_and_cleared_on_delete() {
        let conn = memory_db();
        let user = create_initial_account(&conn, &account("用户甲")).unwrap();
        conn.execute(
            "INSERT INTO users (id, username, password_hash, created_at) VALUES ('user-b', '用户乙', 'unused', 0)",
            [],
        )
        .unwrap();
        let category_a = save_category(
            &conn,
            &user.id,
            CategoryInput {
                id: None,
                name: "工作".to_string(),
                color: "#4F8EF7".to_string(),
                icon: "briefcase-business".to_string(),
                sort_order: 0,
            },
        )
        .unwrap();
        let category_b = save_category(
            &conn,
            "user-b",
            CategoryInput {
                id: None,
                name: "生活".to_string(),
                color: "#13A66A".to_string(),
                icon: "house".to_string(),
                sort_order: 0,
            },
        )
        .unwrap();

        assert_eq!(
            save_last_task_category(&conn, &user.id, Some(&category_a.id)).unwrap(),
            Some(category_a.id.clone())
        );
        assert_eq!(
            get_last_task_category(&conn, &user.id).unwrap(),
            Some(category_a.id.clone())
        );
        assert!(save_last_task_category(&conn, &user.id, Some(&category_b.id)).is_err());
        assert_eq!(get_last_task_category(&conn, "user-b").unwrap(), None);

        delete_category(&conn, &user.id, &category_a.id).unwrap();
        assert_eq!(get_last_task_category(&conn, &user.id).unwrap(), None);
    }

    #[test]
    fn last_task_priority_is_validated_and_persists_per_account() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("priority.sqlite3");
        let conn = Connection::open(&path).unwrap();
        initialize(&conn).unwrap();
        let user = create_initial_account(&conn, &account("用户甲")).unwrap();
        conn.execute(
            "INSERT INTO users (id, username, password_hash, created_at) VALUES ('user-b', '用户乙', 'unused', 0)",
            [],
        )
        .unwrap();

        assert!(save_last_task_priority(&conn, &user.id, "invalid").is_err());
        assert!(save_last_task_priority(&conn, "missing-user", "urgent_important").is_err());
        assert_eq!(
            save_last_task_priority(&conn, &user.id, "important_not_urgent").unwrap(),
            "important_not_urgent"
        );
        assert_eq!(
            get_last_task_priority(&conn, &user.id).unwrap(),
            Some("important_not_urgent".to_string())
        );
        assert_eq!(get_last_task_priority(&conn, "user-b").unwrap(), None);
        drop(conn);

        let reopened = Connection::open(&path).unwrap();
        initialize(&reopened).unwrap();
        assert_eq!(
            get_last_task_priority(&reopened, &user.id).unwrap(),
            Some("important_not_urgent".to_string())
        );
    }

    #[test]
    fn failed_category_deletion_keeps_task_association() {
        let conn = memory_db();
        let user = create_initial_account(&conn, &account("用户甲")).unwrap();
        let category = save_category(
            &conn,
            &user.id,
            CategoryInput {
                id: None,
                name: "工作".to_string(),
                color: "#4F8EF7".to_string(),
                icon: "briefcase-business".to_string(),
                sort_order: 0,
            },
        )
        .unwrap();
        let task = save_task(
            &conn,
            &user.id,
            TaskInput {
                id: None,
                title: "完成方案".to_string(),
                category_id: Some(category.id.clone()),
                planned_date: None,
                planned_time: None,
                planned_end_time: None,
                schedule_kind: "all_day".to_string(),
                priority: "not_urgent_not_important".to_string(),
                repeat_rule: "{\"kind\":\"none\"}".to_string(),
                occurrence_overrides: "{}".to_string(),
                reminder_offsets: vec![],
                parent_task_id: None,
                failure_reason: None,
                notes: String::new(),
            },
        )
        .unwrap();
        conn.execute_batch("CREATE TRIGGER block_category_delete BEFORE UPDATE OF deleted_at ON categories BEGIN SELECT RAISE(ABORT, 'blocked'); END;").unwrap();

        assert!(delete_category(&conn, &user.id, &category.id).is_err());
        assert_eq!(
            get_task(&conn, &user.id, &task.id)
                .unwrap()
                .unwrap()
                .category_id,
            Some(category.id)
        );
    }

    #[test]
    fn invalid_dates_and_times_are_rejected() {
        assert!(validate_date(Some("2026-02-29")).is_err());
        assert!(validate_date(Some("2026/07/17")).is_err());
        assert!(validate_time(Some("24:00")).is_err());
        assert!(validate_time(Some("12:60")).is_err());
    }

    #[test]
    fn time_ranges_and_task_options_are_validated() {
        let mut input = TaskInput {
            id: None,
            title: "时间段事项".to_string(),
            category_id: None,
            planned_date: Some("2026-07-23".to_string()),
            planned_time: Some("18:00".to_string()),
            planned_end_time: Some("17:00".to_string()),
            schedule_kind: "range".to_string(),
            priority: "not_urgent_not_important".to_string(),
            repeat_rule: "{\"kind\":\"daily\"}".to_string(),
            occurrence_overrides: "{}".to_string(),
            reminder_offsets: vec![],
            parent_task_id: None,
            failure_reason: None,
            notes: String::new(),
        };
        assert!(validate_task_options(&input).is_err());
        input.planned_end_time = Some("19:00".to_string());
        assert!(validate_task_options(&input).is_ok());
        input.priority = "invalid".to_string();
        assert!(validate_task_options(&input).is_err());
    }

    #[test]
    fn timed_tasks_require_date_and_time_but_all_day_tasks_do_not() {
        let mut input = task_input("全天事项", None, None, r#"{"kind":"none"}"#, None);
        assert!(validate_task_options(&input).is_ok());
        input.schedule_kind = "point".to_string();
        assert!(validate_task_options(&input).is_err());
        input.planned_date = Some("2026-07-23".to_string());
        assert!(validate_task_options(&input).is_err());
        input.planned_time = Some("09:00".to_string());
        assert!(validate_task_options(&input).is_ok());
        input.schedule_kind = "range".to_string();
        input.planned_end_time = Some("10:00".to_string());
        assert!(validate_task_options(&input).is_ok());
        input.planned_date = None;
        assert!(validate_task_options(&input).is_err());
    }

    #[test]
    fn repeating_task_save_resets_global_completion_state() {
        let conn = memory_db();
        let user = create_initial_account(&conn, &account("重复事项用户")).unwrap();
        let task = save_task(
            &conn,
            &user.id,
            task_input(
                "每周复盘",
                Some("2026-08-07"),
                None,
                r#"{"kind":"none"}"#,
                None,
            ),
        )
        .unwrap();
        set_task_status(&conn, &user.id, &task.id, "failed", Some("旧失败理由")).unwrap();
        let mut recurring = task_input(
            "每周复盘",
            Some("2026-08-07"),
            None,
            r#"{"kind":"weekly"}"#,
            None,
        );
        recurring.id = Some(task.id.clone());
        let updated = save_task(&conn, &user.id, recurring).unwrap();
        assert_eq!(updated.status, "todo");
        assert!(updated.failure_reason.is_none());
        assert!(updated.completed_at.is_none());
    }

    #[test]
    fn repeating_task_update_preserves_terminal_override_snapshot() {
        let conn = memory_db();
        let user = create_initial_account(&conn, &account("重复历史用户")).unwrap();
        let source = save_task(
            &conn,
            &user.id,
            task_input(
                "旧版复盘",
                Some("2026-08-03"),
                Some("09:00"),
                r#"{"kind":"weekly"}"#,
                None,
            ),
        )
        .unwrap();
        let mut with_history = task_input(
            "旧版复盘",
            Some("2026-08-03"),
            Some("09:00"),
            r#"{"kind":"weekly"}"#,
            None,
        );
        with_history.id = Some(source.id.clone());
        with_history.occurrence_overrides = serde_json::json!({
            "2026-08-03": { "status": "done" },
            "2026-08-10": { "status": "failed", "failureReason": "临时中止" }
        })
        .to_string();
        let with_overrides = save_task(&conn, &user.id, with_history).unwrap();

        let mut changed = task_input(
            "新版复盘",
            Some("2026-08-04"),
            Some("10:00"),
            r#"{"kind":"weekly_slots","weekdays":[2]}"#,
            None,
        );
        changed.id = Some(source.id);
        changed.occurrence_overrides = with_overrides.occurrence_overrides;
        let updated = save_task(&conn, &user.id, changed).unwrap();
        let overrides: serde_json::Value =
            serde_json::from_str(&updated.occurrence_overrides).unwrap();

        for date in ["2026-08-03", "2026-08-10"] {
            assert_eq!(overrides[date]["title"], "旧版复盘");
            assert_eq!(overrides[date]["plannedTime"], "09:00");
            assert_eq!(overrides[date]["repeatRule"], r#"{"kind":"weekly"}"#);
        }
        assert_eq!(overrides["2026-08-03"]["status"], "done");
        assert_eq!(overrides["2026-08-10"]["status"], "failed");
        assert_eq!(updated.title, "新版复盘");
        assert_eq!(
            updated.repeat_rule,
            r#"{"kind":"weekly_slots","weekdays":[2]}"#
        );
    }

    #[test]
    fn repeating_occurrence_failure_reason_is_normalized_and_validated() {
        let conn = memory_db();
        let user = create_initial_account(&conn, &account("重复失败理由用户")).unwrap();
        let mut input = task_input(
            "每日复盘",
            Some("2026-08-19"),
            None,
            r#"{"kind":"daily"}"#,
            None,
        );
        input.occurrence_overrides =
            r#"{"2026-08-19":{"status":"failed","failureReason":"  临时中止  "}}"#.to_string();
        let saved = save_task(&conn, &user.id, input).unwrap();
        let overrides: serde_json::Value =
            serde_json::from_str(&saved.occurrence_overrides).unwrap();
        assert_eq!(overrides["2026-08-19"]["failureReason"], "临时中止");

        let mut oversized = task_input(
            "每日复盘",
            Some("2026-08-19"),
            None,
            r#"{"kind":"daily"}"#,
            None,
        );
        oversized.id = Some(saved.id.clone());
        oversized.occurrence_overrides = serde_json::json!({
            "2026-08-19": {
                "status": "failed",
                "failureReason": "理".repeat(1001)
            }
        })
        .to_string();
        assert!(save_task(&conn, &user.id, oversized).is_err());

        let mut invalid_status = task_input(
            "每日复盘",
            Some("2026-08-19"),
            None,
            r#"{"kind":"daily"}"#,
            None,
        );
        invalid_status.id = Some(saved.id);
        invalid_status.occurrence_overrides = r#"{"2026-08-19":{"status":"invalid"}}"#.to_string();
        assert!(save_task(&conn, &user.id, invalid_status).is_err());
    }

    #[test]
    fn parent_completion_updates_only_unfinished_owned_children() {
        let conn = memory_db();
        let owner = create_initial_account(&conn, &account("父子事项用户")).unwrap();
        conn.execute(
            "INSERT INTO users (id, username, password_hash, created_at) VALUES ('user-b', '其他用户', 'unused', 0)",
            [],
        )
        .unwrap();
        let parent = save_task(
            &conn,
            &owner.id,
            task_input("父事项", None, None, r#"{"kind":"none"}"#, None),
        )
        .unwrap();
        let unfinished_child = save_task(
            &conn,
            &owner.id,
            task_input(
                "未完成子事项",
                None,
                None,
                r#"{"kind":"none"}"#,
                Some(parent.id.clone()),
            ),
        )
        .unwrap();
        let finished_child = save_task(
            &conn,
            &owner.id,
            task_input(
                "已完成子事项",
                None,
                None,
                r#"{"kind":"none"}"#,
                Some(parent.id.clone()),
            ),
        )
        .unwrap();
        set_task_status(&conn, &owner.id, &finished_child.id, "done", None).unwrap();
        conn.execute(
            "UPDATE tasks SET completed_at = 123, updated_at = 123 WHERE id = ?1",
            [&finished_child.id],
        )
        .unwrap();
        let unrelated = save_task(
            &conn,
            &owner.id,
            task_input("无关事项", None, None, r#"{"kind":"none"}"#, None),
        )
        .unwrap();
        let other_user_task = save_task(
            &conn,
            "user-b",
            task_input("其他用户事项", None, None, r#"{"kind":"none"}"#, None),
        )
        .unwrap();

        assert_eq!(
            count_unfinished_task_children(&conn, &owner.id, &parent.id).unwrap(),
            1
        );
        assert!(count_unfinished_task_children(&conn, "user-b", &parent.id).is_err());
        assert!(complete_task_with_children(&conn, "user-b", &parent.id).is_err());

        let completed_parent = complete_task_with_children(&conn, &owner.id, &parent.id).unwrap();
        let completed_child = get_task(&conn, &owner.id, &unfinished_child.id)
            .unwrap()
            .unwrap();
        let preserved_child = get_task(&conn, &owner.id, &finished_child.id)
            .unwrap()
            .unwrap();
        assert_eq!(completed_parent.status, "done");
        assert_eq!(completed_child.status, "done");
        assert_eq!(completed_child.completed_at, completed_parent.completed_at);
        assert_eq!(preserved_child.completed_at, Some(123));
        assert_eq!(
            get_task(&conn, &owner.id, &unrelated.id)
                .unwrap()
                .unwrap()
                .status,
            "todo"
        );
        assert_eq!(
            get_task(&conn, "user-b", &other_user_task.id)
                .unwrap()
                .unwrap()
                .status,
            "todo"
        );

        let restored_parent = set_task_status(&conn, &owner.id, &parent.id, "todo", None).unwrap();
        assert_eq!(restored_parent.status, "todo");
        assert_eq!(
            get_task(&conn, &owner.id, &unfinished_child.id)
                .unwrap()
                .unwrap()
                .status,
            "todo"
        );
        assert_eq!(
            get_task(&conn, &owner.id, &finished_child.id)
                .unwrap()
                .unwrap()
                .status,
            "todo"
        );
        assert!(get_task(&conn, &owner.id, &unfinished_child.id)
            .unwrap()
            .unwrap()
            .completed_at
            .is_none());
        assert!(get_task(&conn, &owner.id, &finished_child.id)
            .unwrap()
            .unwrap()
            .completed_at
            .is_none());

        let standalone = save_task(
            &conn,
            &owner.id,
            task_input("无子事项", None, None, r#"{"kind":"none"}"#, None),
        )
        .unwrap();
        assert_eq!(
            count_unfinished_task_children(&conn, &owner.id, &standalone.id).unwrap(),
            0
        );
        assert_eq!(
            complete_task_with_children(&conn, &owner.id, &standalone.id)
                .unwrap()
                .status,
            "done"
        );
    }

    #[test]
    fn task_child_sync_saves_changes_and_rolls_back_on_invalid_input() {
        let conn = memory_db();
        let owner = create_initial_account(&conn, &account("子事项同步用户")).unwrap();
        let parent = save_task(
            &conn,
            &owner.id,
            task_input("父事项", None, None, r#"{"kind":"none"}"#, None),
        )
        .unwrap();
        let first = save_task(
            &conn,
            &owner.id,
            task_input(
                "第一个子事项",
                None,
                None,
                r#"{"kind":"none"}"#,
                Some(parent.id.clone()),
            ),
        )
        .unwrap();
        let second = save_task(
            &conn,
            &owner.id,
            task_input(
                "第二个子事项",
                None,
                None,
                r#"{"kind":"none"}"#,
                Some(parent.id.clone()),
            ),
        )
        .unwrap();

        let children = sync_task_children(
            &conn,
            &owner.id,
            TaskChildrenInput {
                parent_task_id: parent.id.clone(),
                children: vec![
                    TaskChildInput {
                        id: Some(first.id.clone()),
                        sort_order: 0,
                        title: "已更新子事项".to_string(),
                        status: "done".to_string(),
                    },
                    TaskChildInput {
                        id: None,
                        sort_order: 1,
                        title: "新增子事项".to_string(),
                        status: "todo".to_string(),
                    },
                ],
                deleted_ids: vec![second.id.clone()],
                occurrence_date: None,
            },
        )
        .unwrap();
        assert_eq!(children.len(), 2);
        let updated = children.iter().find(|child| child.id == first.id).unwrap();
        assert_eq!(updated.title, "已更新子事项");
        assert_eq!(updated.status, "done");
        assert!(get_task(&conn, &owner.id, &second.id).unwrap().is_none());

        let added = children.iter().find(|child| child.id != first.id).unwrap();
        let reordered = sync_task_children(
            &conn,
            &owner.id,
            TaskChildrenInput {
                parent_task_id: parent.id.clone(),
                children: vec![
                    TaskChildInput {
                        id: Some(added.id.clone()),
                        sort_order: 0,
                        title: added.title.clone(),
                        status: "todo".to_string(),
                    },
                    TaskChildInput {
                        id: Some(first.id.clone()),
                        sort_order: 1,
                        title: "已更新子事项".to_string(),
                        status: "done".to_string(),
                    },
                ],
                deleted_ids: vec![],
                occurrence_date: None,
            },
        )
        .unwrap();
        assert_eq!(reordered[0].id, added.id);
        assert_eq!(reordered[1].id, first.id);
        assert_eq!(reordered[0].sort_order, 0);
        assert_eq!(reordered[1].sort_order, 1);
        let result = sync_task_children(
            &conn,
            &owner.id,
            TaskChildrenInput {
                parent_task_id: parent.id.clone(),
                children: vec![
                    TaskChildInput {
                        id: Some(first.id.clone()),
                        sort_order: 0,
                        title: "不应保存".to_string(),
                        status: "todo".to_string(),
                    },
                    TaskChildInput {
                        id: Some(first.id.clone()),
                        sort_order: 1,
                        title: "重复子事项".to_string(),
                        status: "todo".to_string(),
                    },
                ],
                deleted_ids: vec![added.id.clone()],
                occurrence_date: None,
            },
        );
        assert!(result.is_err());
        assert_eq!(
            get_task(&conn, &owner.id, &first.id)
                .unwrap()
                .unwrap()
                .title,
            "已更新子事项"
        );
        assert!(get_task(&conn, &owner.id, &added.id).unwrap().is_some());
        assert!(sync_task_children(
            &conn,
            "other-user",
            TaskChildrenInput {
                parent_task_id: parent.id,
                children: vec![],
                deleted_ids: vec![],
                occurrence_date: None,
            },
        )
        .is_err());
    }

    #[test]
    fn task_child_sync_derives_parent_status_and_rolls_back_invalid_sync() {
        let conn = memory_db();
        let owner = create_initial_account(&conn, &account("子事项状态用户")).unwrap();
        let parent = save_task(
            &conn,
            &owner.id,
            task_input("普通父事项", None, None, r#"{"kind":"none"}"#, None),
        )
        .unwrap();
        let first = save_task(
            &conn,
            &owner.id,
            task_input(
                "子事项一",
                None,
                None,
                r#"{"kind":"none"}"#,
                Some(parent.id.clone()),
            ),
        )
        .unwrap();
        let second = save_task(
            &conn,
            &owner.id,
            task_input(
                "子事项二",
                None,
                None,
                r#"{"kind":"none"}"#,
                Some(parent.id.clone()),
            ),
        )
        .unwrap();

        sync_task_children(
            &conn,
            &owner.id,
            TaskChildrenInput {
                parent_task_id: parent.id.clone(),
                children: vec![
                    TaskChildInput {
                        id: Some(first.id.clone()),
                        sort_order: 0,
                        title: first.title.clone(),
                        status: "done".to_string(),
                    },
                    TaskChildInput {
                        id: Some(second.id.clone()),
                        sort_order: 1,
                        title: second.title.clone(),
                        status: "done".to_string(),
                    },
                ],
                deleted_ids: vec![],
                occurrence_date: None,
            },
        )
        .unwrap();
        let completed_parent = get_task(&conn, &owner.id, &parent.id).unwrap().unwrap();
        assert_eq!(completed_parent.status, "done");
        assert!(completed_parent.completed_at.is_some());

        let result = sync_task_children(
            &conn,
            &owner.id,
            TaskChildrenInput {
                parent_task_id: parent.id.clone(),
                children: vec![
                    TaskChildInput {
                        id: Some(first.id.clone()),
                        sort_order: 0,
                        title: first.title.clone(),
                        status: "todo".to_string(),
                    },
                    TaskChildInput {
                        id: Some(first.id.clone()),
                        sort_order: 1,
                        title: first.title.clone(),
                        status: "todo".to_string(),
                    },
                ],
                deleted_ids: vec![],
                occurrence_date: None,
            },
        );
        assert!(result.is_err());
        assert_eq!(
            get_task(&conn, &owner.id, &parent.id)
                .unwrap()
                .unwrap()
                .status,
            "done"
        );
        assert_eq!(
            get_task(&conn, &owner.id, &first.id)
                .unwrap()
                .unwrap()
                .status,
            "done"
        );

        sync_task_children(
            &conn,
            &owner.id,
            TaskChildrenInput {
                parent_task_id: parent.id.clone(),
                children: vec![
                    TaskChildInput {
                        id: Some(first.id.clone()),
                        sort_order: 0,
                        title: first.title.clone(),
                        status: "todo".to_string(),
                    },
                    TaskChildInput {
                        id: Some(second.id.clone()),
                        sort_order: 1,
                        title: second.title.clone(),
                        status: "done".to_string(),
                    },
                ],
                deleted_ids: vec![],
                occurrence_date: None,
            },
        )
        .unwrap();
        let restored_parent = get_task(&conn, &owner.id, &parent.id).unwrap().unwrap();
        assert_eq!(restored_parent.status, "todo");
        assert!(restored_parent.completed_at.is_none());
    }

    #[test]
    fn task_child_sync_preserves_failed_repeating_and_empty_parent_status() {
        let conn = memory_db();
        let owner = create_initial_account(&conn, &account("子事项排除用户")).unwrap();
        let failed_parent = save_task(
            &conn,
            &owner.id,
            task_input("失败父事项", None, None, r#"{"kind":"none"}"#, None),
        )
        .unwrap();
        let failed_first = save_task(
            &conn,
            &owner.id,
            task_input(
                "失败子事项一",
                None,
                None,
                r#"{"kind":"none"}"#,
                Some(failed_parent.id.clone()),
            ),
        )
        .unwrap();
        let failed_second = save_task(
            &conn,
            &owner.id,
            task_input(
                "失败子事项二",
                None,
                None,
                r#"{"kind":"none"}"#,
                Some(failed_parent.id.clone()),
            ),
        )
        .unwrap();
        set_task_status(
            &conn,
            &owner.id,
            &failed_parent.id,
            "failed",
            Some("暂缓处理"),
        )
        .unwrap();
        sync_task_children(
            &conn,
            &owner.id,
            TaskChildrenInput {
                parent_task_id: failed_parent.id.clone(),
                children: vec![
                    TaskChildInput {
                        id: Some(failed_first.id.clone()),
                        sort_order: 0,
                        title: failed_first.title.clone(),
                        status: "done".to_string(),
                    },
                    TaskChildInput {
                        id: Some(failed_second.id.clone()),
                        sort_order: 1,
                        title: failed_second.title.clone(),
                        status: "done".to_string(),
                    },
                ],
                deleted_ids: vec![],
                occurrence_date: None,
            },
        )
        .unwrap();
        let failed_result = get_task(&conn, &owner.id, &failed_parent.id)
            .unwrap()
            .unwrap();
        assert_eq!(failed_result.status, "failed");
        assert_eq!(failed_result.failure_reason.as_deref(), Some("暂缓处理"));

        let repeating_parent = save_task(
            &conn,
            &owner.id,
            task_input(
                "重复父事项",
                Some("2026-08-25"),
                None,
                r#"{"kind":"daily"}"#,
                None,
            ),
        )
        .unwrap();
        let repeating_child = save_task(
            &conn,
            &owner.id,
            task_input(
                "重复子事项",
                None,
                None,
                r#"{"kind":"none"}"#,
                Some(repeating_parent.id.clone()),
            ),
        )
        .unwrap();
        sync_task_children(
            &conn,
            &owner.id,
            TaskChildrenInput {
                parent_task_id: repeating_parent.id.clone(),
                children: vec![TaskChildInput {
                    id: Some(repeating_child.id.clone()),
                    sort_order: 0,
                    title: repeating_child.title,
                    status: "done".to_string(),
                }],
                deleted_ids: vec![],
                occurrence_date: None,
            },
        )
        .unwrap();
        assert_eq!(
            get_task(&conn, &owner.id, &repeating_parent.id)
                .unwrap()
                .unwrap()
                .status,
            "todo"
        );

        let standalone = save_task(
            &conn,
            &owner.id,
            task_input("已完成无子事项", None, None, r#"{"kind":"none"}"#, None),
        )
        .unwrap();
        set_task_status(&conn, &owner.id, &standalone.id, "done", None).unwrap();
        sync_task_children(
            &conn,
            &owner.id,
            TaskChildrenInput {
                parent_task_id: standalone.id.clone(),
                children: vec![],
                deleted_ids: vec![],
                occurrence_date: None,
            },
        )
        .unwrap();
        assert_eq!(
            get_task(&conn, &owner.id, &standalone.id)
                .unwrap()
                .unwrap()
                .status,
            "done"
        );
    }

    #[test]
    fn parent_completion_rolls_back_children_when_parent_update_fails() {
        let conn = memory_db();
        let owner = create_initial_account(&conn, &account("级联事务用户")).unwrap();
        let parent = save_task(
            &conn,
            &owner.id,
            task_input("事务父事项", None, None, r#"{"kind":"none"}"#, None),
        )
        .unwrap();
        let child = save_task(
            &conn,
            &owner.id,
            task_input(
                "事务子事项",
                None,
                None,
                r#"{"kind":"none"}"#,
                Some(parent.id.clone()),
            ),
        )
        .unwrap();
        conn.execute_batch(&format!(
            "CREATE TRIGGER block_parent_completion BEFORE UPDATE OF status ON tasks WHEN OLD.id = '{}' AND NEW.status = 'done' BEGIN SELECT RAISE(ABORT, 'blocked'); END;",
            parent.id
        ))
        .unwrap();

        assert!(complete_task_with_children(&conn, &owner.id, &parent.id).is_err());
        assert_eq!(
            get_task(&conn, &owner.id, &parent.id)
                .unwrap()
                .unwrap()
                .status,
            "todo"
        );
        assert_eq!(
            get_task(&conn, &owner.id, &child.id)
                .unwrap()
                .unwrap()
                .status,
            "todo"
        );
    }

    #[test]
    fn v5_migration_moves_repeating_global_completion_to_base_occurrence() {
        let conn = memory_db();
        let user = create_initial_account(&conn, &account("重复迁移用户")).unwrap();
        let task = save_task(
            &conn,
            &user.id,
            task_input(
                "每周复盘",
                Some("2026-08-07"),
                None,
                r#"{"kind":"weekly"}"#,
                None,
            ),
        )
        .unwrap();
        conn.execute(
            "UPDATE tasks SET status = 'done', completed_at = 123 WHERE id = ?1",
            [&task.id],
        )
        .unwrap();
        migrate_to_v5(&conn).unwrap();
        let migrated = get_task(&conn, &user.id, &task.id).unwrap().unwrap();
        let overrides: serde_json::Value =
            serde_json::from_str(&migrated.occurrence_overrides).unwrap();
        assert_eq!(migrated.status, "todo");
        assert!(migrated.completed_at.is_none());
        assert_eq!(overrides["2026-08-07"]["status"], "done");
    }

    #[test]
    fn empty_occurrence_child_sync_keeps_parent_status_and_progress() {
        let conn = memory_db();
        let owner = create_initial_account(&conn, &account("无子项完成用户")).unwrap();
        let mut done_input = task_input(
            "每周值班",
            Some("2026-12-11"),
            None,
            r#"{"kind":"weekly"}"#,
            None,
        );
        done_input.occurrence_overrides =
            r#"{"2026-12-11":{"status":"done","progress":100}}"#.to_string();
        let done_parent = save_task(&conn, &owner.id, done_input).unwrap();
        let mut doing_input = task_input(
            "每周巡检",
            Some("2026-12-11"),
            None,
            r#"{"kind":"weekly"}"#,
            None,
        );
        doing_input.occurrence_overrides = r#"{"2026-12-11":{"progress":60}}"#.to_string();
        let doing_parent = save_task(&conn, &owner.id, doing_input).unwrap();
        for parent in [&done_parent, &doing_parent] {
            sync_task_children(
                &conn,
                &owner.id,
                TaskChildrenInput {
                    parent_task_id: parent.id.clone(),
                    children: vec![],
                    deleted_ids: vec![],
                    occurrence_date: Some("2026-12-11".to_string()),
                },
            )
            .unwrap();
        }
        let done_overrides: serde_json::Value = serde_json::from_str(
            &get_task(&conn, &owner.id, &done_parent.id)
                .unwrap()
                .unwrap()
                .occurrence_overrides,
        )
        .unwrap();
        assert_eq!(done_overrides["2026-12-11"]["status"], "done");
        assert_eq!(done_overrides["2026-12-11"]["progress"], 100);
        let doing_overrides: serde_json::Value = serde_json::from_str(
            &get_task(&conn, &owner.id, &doing_parent.id)
                .unwrap()
                .unwrap()
                .occurrence_overrides,
        )
        .unwrap();
        assert_eq!(doing_overrides["2026-12-11"]["progress"], 60);
        assert!(doing_overrides["2026-12-11"].get("status").is_none());
    }

    #[test]
    fn occurrence_child_status_is_isolated_per_date() {
        let conn = memory_db();
        let owner = create_initial_account(&conn, &account("重复子事项用户")).unwrap();
        let parent = save_task(
            &conn,
            &owner.id,
            task_input(
                "每周周报",
                Some("2026-12-11"),
                None,
                r#"{"kind":"weekly"}"#,
                None,
            ),
        )
        .unwrap();
        let first = save_task(
            &conn,
            &owner.id,
            task_input(
                "工时",
                None,
                None,
                r#"{"kind":"none"}"#,
                Some(parent.id.clone()),
            ),
        )
        .unwrap();
        let second = save_task(
            &conn,
            &owner.id,
            task_input(
                "WPS在线周报",
                None,
                None,
                r#"{"kind":"none"}"#,
                Some(parent.id.clone()),
            ),
        )
        .unwrap();

        let synced = sync_task_children(
            &conn,
            &owner.id,
            TaskChildrenInput {
                parent_task_id: parent.id.clone(),
                children: vec![
                    TaskChildInput {
                        id: Some(first.id.clone()),
                        sort_order: 0,
                        title: first.title.clone(),
                        status: "done".to_string(),
                    },
                    TaskChildInput {
                        id: Some(second.id.clone()),
                        sort_order: 1,
                        title: second.title.clone(),
                        status: "todo".to_string(),
                    },
                    TaskChildInput {
                        id: None,
                        sort_order: 2,
                        title: "新子项".to_string(),
                        status: "done".to_string(),
                    },
                ],
                deleted_ids: vec![],
                occurrence_date: Some("2026-12-11".to_string()),
            },
        )
        .unwrap();
        assert_eq!(
            synced
                .iter()
                .find(|child| child.id == first.id)
                .unwrap()
                .status,
            "done"
        );
        assert_eq!(
            synced
                .iter()
                .find(|child| child.id == second.id)
                .unwrap()
                .status,
            "todo"
        );
        assert_eq!(
            synced
                .iter()
                .find(|child| child.title == "新子项")
                .unwrap()
                .status,
            "todo"
        );
        // 子行只代表系列定义，不被单次出现改写
        assert_eq!(
            get_task(&conn, &owner.id, &first.id)
                .unwrap()
                .unwrap()
                .status,
            "todo"
        );
        let base = list_task_children(&conn, &owner.id, &parent.id, Some("2026-12-11")).unwrap();
        assert_eq!(
            base.iter()
                .find(|child| child.id == first.id)
                .unwrap()
                .status,
            "done"
        );
        let next = list_task_children(&conn, &owner.id, &parent.id, Some("2026-12-18")).unwrap();
        assert!(next.iter().all(|child| child.status == "todo"));
        let plain = list_task_children(&conn, &owner.id, &parent.id, None).unwrap();
        assert!(plain.iter().all(|child| child.status == "todo"));
    }

    #[test]
    fn occurrence_child_status_clears_and_prunes_deleted_ids() {
        let conn = memory_db();
        let owner = create_initial_account(&conn, &account("清理子事项用户")).unwrap();
        let parent = save_task(
            &conn,
            &owner.id,
            task_input(
                "每周复盘",
                Some("2026-12-11"),
                None,
                r#"{"kind":"weekly"}"#,
                None,
            ),
        )
        .unwrap();
        let first = save_task(
            &conn,
            &owner.id,
            task_input(
                "子项一",
                None,
                None,
                r#"{"kind":"none"}"#,
                Some(parent.id.clone()),
            ),
        )
        .unwrap();
        let second = save_task(
            &conn,
            &owner.id,
            task_input(
                "子项二",
                None,
                None,
                r#"{"kind":"none"}"#,
                Some(parent.id.clone()),
            ),
        )
        .unwrap();
        let sync = |date: &str, children: Vec<TaskChildInput>, deleted_ids: Vec<String>| {
            sync_task_children(
                &conn,
                &owner.id,
                TaskChildrenInput {
                    parent_task_id: parent.id.clone(),
                    children,
                    deleted_ids,
                    occurrence_date: Some(date.to_string()),
                },
            )
        };
        sync(
            "2026-12-11",
            vec![TaskChildInput {
                id: Some(first.id.clone()),
                sort_order: 0,
                title: first.title.clone(),
                status: "done".to_string(),
            }],
            vec![],
        )
        .unwrap();
        sync(
            "2026-12-18",
            vec![TaskChildInput {
                id: Some(first.id.clone()),
                sort_order: 0,
                title: first.title.clone(),
                status: "done".to_string(),
            }],
            vec![],
        )
        .unwrap();
        // 恢复待办清空当前出现的完成态
        sync(
            "2026-12-11",
            vec![TaskChildInput {
                id: Some(first.id.clone()),
                sort_order: 0,
                title: first.title.clone(),
                status: "todo".to_string(),
            }],
            vec![],
        )
        .unwrap();
        let base = list_task_children(&conn, &owner.id, &parent.id, Some("2026-12-11")).unwrap();
        assert!(base.iter().all(|child| child.status == "todo"));
        let next = list_task_children(&conn, &owner.id, &parent.id, Some("2026-12-18")).unwrap();
        assert_eq!(
            next.iter()
                .find(|child| child.id == first.id)
                .unwrap()
                .status,
            "done"
        );
        // 删除子项后，所有出现里的残留 id 都被清理
        sync(
            "2026-12-18",
            vec![TaskChildInput {
                id: Some(first.id.clone()),
                sort_order: 0,
                title: first.title.clone(),
                status: "done".to_string(),
            }],
            vec![second.id.clone()],
        )
        .unwrap();
        assert!(get_task(&conn, &owner.id, &second.id).unwrap().is_none());
        let parent = get_task(&conn, &owner.id, &parent.id).unwrap().unwrap();
        let overrides: serde_json::Value =
            serde_json::from_str(&parent.occurrence_overrides).unwrap();
        for entry in overrides.as_object().unwrap().values() {
            let ids = entry.get("childDoneIds").and_then(|value| value.as_array());
            if let Some(ids) = ids {
                assert!(!ids.iter().any(|id| id == &serde_json::json!(second.id)));
            }
        }
    }

    #[test]
    fn occurrence_child_status_requires_repeating_parent_and_valid_ids() {
        let conn = memory_db();
        let owner = create_initial_account(&conn, &account("校验子事项用户")).unwrap();
        let plain = save_task(
            &conn,
            &owner.id,
            task_input(
                "普通事项",
                Some("2026-12-11"),
                None,
                r#"{"kind":"none"}"#,
                None,
            ),
        )
        .unwrap();
        let child = save_task(
            &conn,
            &owner.id,
            task_input(
                "子项",
                None,
                None,
                r#"{"kind":"none"}"#,
                Some(plain.id.clone()),
            ),
        )
        .unwrap();
        assert!(sync_task_children(
            &conn,
            &owner.id,
            TaskChildrenInput {
                parent_task_id: plain.id.clone(),
                children: vec![TaskChildInput {
                    id: Some(child.id.clone()),
                    sort_order: 0,
                    title: child.title.clone(),
                    status: "done".to_string(),
                }],
                deleted_ids: vec![],
                occurrence_date: Some("2026-12-11".to_string()),
            },
        )
        .is_err());

        let mut input = task_input(
            "每周事项",
            Some("2026-12-11"),
            None,
            r#"{"kind":"weekly"}"#,
            None,
        );
        input.occurrence_overrides = r#"{"2026-12-11":{"childDoneIds":"bad"}}"#.to_string();
        assert!(save_task(&conn, &owner.id, input).is_err());
        let mut input = task_input(
            "每周事项",
            Some("2026-12-11"),
            None,
            r#"{"kind":"weekly"}"#,
            None,
        );
        input.occurrence_overrides = r#"{"2026-12-11":{"childDoneIds":[1]}}"#.to_string();
        assert!(save_task(&conn, &owner.id, input).is_err());
        let mut input = task_input(
            "每周事项",
            Some("2026-12-11"),
            None,
            r#"{"kind":"weekly"}"#,
            None,
        );
        input.occurrence_overrides = r#"{"2026-12-11":{"childDoneIds":["a","a","b"]}}"#.to_string();
        let saved = save_task(&conn, &owner.id, input).unwrap();
        let overrides: serde_json::Value =
            serde_json::from_str(&saved.occurrence_overrides).unwrap();
        assert_eq!(
            overrides["2026-12-11"]["childDoneIds"],
            serde_json::json!(["a", "b"])
        );
    }

    #[test]
    fn v13_migration_moves_global_child_completion_to_base_occurrence() {
        let conn = memory_db();
        let owner = create_initial_account(&conn, &account("子项迁移用户")).unwrap();
        let parent = save_task(
            &conn,
            &owner.id,
            task_input(
                "每周周报",
                Some("2026-12-11"),
                None,
                r#"{"kind":"weekly"}"#,
                None,
            ),
        )
        .unwrap();
        let first = save_task(
            &conn,
            &owner.id,
            task_input(
                "工时",
                None,
                None,
                r#"{"kind":"none"}"#,
                Some(parent.id.clone()),
            ),
        )
        .unwrap();
        let second = save_task(
            &conn,
            &owner.id,
            task_input(
                "WPS在线周报",
                None,
                None,
                r#"{"kind":"none"}"#,
                Some(parent.id.clone()),
            ),
        )
        .unwrap();
        conn.execute(
            "UPDATE tasks SET status = 'done', completed_at = 123 WHERE id = ?1",
            [&first.id],
        )
        .unwrap();
        conn.execute(
            "UPDATE tasks SET occurrence_overrides = ?1 WHERE id = ?2",
            params![r#"{"2026-12-11":{"notes":"existing"}}"#, parent.id],
        )
        .unwrap();

        migrate_to_v13(&conn).unwrap();
        migrate_to_v13(&conn).unwrap();
        let migrated = get_task(&conn, &owner.id, &parent.id).unwrap().unwrap();
        let overrides: serde_json::Value =
            serde_json::from_str(&migrated.occurrence_overrides).unwrap();
        assert_eq!(overrides["2026-12-11"]["notes"], "existing");
        assert_eq!(
            overrides["2026-12-11"]["childDoneIds"],
            serde_json::json!([first.id.clone()])
        );
        assert!(!overrides["2026-12-11"]["childDoneIds"]
            .as_array()
            .unwrap()
            .iter()
            .any(|id| id == &serde_json::json!(second.id)));
        assert_eq!(
            get_task(&conn, &owner.id, &first.id)
                .unwrap()
                .unwrap()
                .status,
            "done"
        );
        let base = list_task_children(&conn, &owner.id, &parent.id, Some("2026-12-11")).unwrap();
        assert_eq!(
            base.iter()
                .find(|child| child.id == first.id)
                .unwrap()
                .status,
            "done"
        );
        let next = list_task_children(&conn, &owner.id, &parent.id, Some("2026-12-18")).unwrap();
        assert!(next.iter().all(|child| child.status == "todo"));
    }

    #[test]
    fn v14_migration_backfills_progress() {
        let conn = Connection::open_in_memory().unwrap();
        initialize(&conn).unwrap();
        conn.execute_batch("ALTER TABLE tasks DROP COLUMN progress; PRAGMA user_version = 13;")
            .unwrap();
        conn.execute(
            "INSERT INTO users(id,username,password_hash,created_at) VALUES('one','甲','unused',0)",
            [],
        )
        .unwrap();
        conn.execute_batch(
            "INSERT INTO tasks (id, owner_id, title, status, repeat_rule, created_at, updated_at) VALUES
               ('parent','one','父事项','todo','{\"kind\":\"none\"}',1,1),
               ('child-done','one','已完成子项','done','{\"kind\":\"none\"}',1,1),
               ('child-todo','one','未完成子项','todo','{\"kind\":\"none\"}',1,1),
               ('done','one','已完成','done','{\"kind\":\"none\"}',1,1),
               ('leaf','one','未开始','todo','{\"kind\":\"none\"}',1,1);
             UPDATE tasks SET parent_task_id = 'parent' WHERE id IN ('child-done','child-todo');",
        )
        .unwrap();

        initialize(&conn).unwrap();

        assert_eq!(
            get_task(&conn, "one", "parent").unwrap().unwrap().progress,
            50
        );
        assert_eq!(
            get_task(&conn, "one", "done").unwrap().unwrap().progress,
            100
        );
        assert_eq!(get_task(&conn, "one", "leaf").unwrap().unwrap().progress, 0);
        assert_eq!(
            conn.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            SCHEMA_VERSION
        );
    }

    #[test]
    fn task_progress_follows_manual_and_completion_rules() {
        let conn = memory_db();
        conn.execute(
            "INSERT INTO users(id,username,password_hash,created_at) VALUES('one','甲','unused',0)",
            [],
        )
        .unwrap();
        let task = save_task(
            &conn,
            "one",
            task_input("写方案", None, None, r#"{"kind":"none"}"#, None),
        )
        .unwrap();
        assert_eq!(task.progress, 0);

        let manual = set_task_progress(&conn, "one", &task.id, 40).unwrap();
        assert_eq!(manual.progress, 40);
        assert_eq!(manual.status, "todo");
        assert!(set_task_progress(&conn, "one", &task.id, 100).is_err());

        let done = set_task_status(&conn, "one", &task.id, "done", None).unwrap();
        assert_eq!(done.progress, 100);
        let reopened = set_task_status(&conn, "one", &task.id, "todo", None).unwrap();
        assert_eq!(reopened.progress, 0);

        set_task_progress(&conn, "one", &task.id, 30).unwrap();
        let failed = set_task_status(&conn, "one", &task.id, "failed", Some("卡住")).unwrap();
        assert_eq!(failed.progress, 30);
        let restored = set_task_status(&conn, "one", &task.id, "todo", None).unwrap();
        assert_eq!(restored.progress, 30);
    }

    #[test]
    fn child_changes_update_parent_and_occurrence_progress() {
        let conn = memory_db();
        let owner = create_initial_account(&conn, &account("进度用户")).unwrap();
        let parent = save_task(
            &conn,
            &owner.id,
            task_input("父事项", None, None, r#"{"kind":"none"}"#, None),
        )
        .unwrap();
        let children = sync_task_children(
            &conn,
            &owner.id,
            TaskChildrenInput {
                parent_task_id: parent.id.clone(),
                children: vec![
                    TaskChildInput {
                        id: None,
                        title: "子一".to_string(),
                        status: "done".to_string(),
                        sort_order: 0,
                    },
                    TaskChildInput {
                        id: None,
                        title: "子二".to_string(),
                        status: "todo".to_string(),
                        sort_order: 1,
                    },
                ],
                deleted_ids: vec![],
                occurrence_date: None,
            },
        )
        .unwrap();
        let halfway = get_task(&conn, &owner.id, &parent.id).unwrap().unwrap();
        assert_eq!(halfway.progress, 50);
        assert_eq!(halfway.status, "todo");
        assert!(set_task_progress(&conn, &owner.id, &parent.id, 70).is_err());

        sync_task_children(
            &conn,
            &owner.id,
            TaskChildrenInput {
                parent_task_id: parent.id.clone(),
                children: children
                    .iter()
                    .map(|child| TaskChildInput {
                        id: Some(child.id.clone()),
                        title: child.title.clone(),
                        status: "done".to_string(),
                        sort_order: child.sort_order,
                    })
                    .collect(),
                deleted_ids: vec![],
                occurrence_date: None,
            },
        )
        .unwrap();
        let completed = get_task(&conn, &owner.id, &parent.id).unwrap().unwrap();
        assert_eq!(completed.progress, 100);
        assert_eq!(completed.status, "done");

        let repeating = save_task(
            &conn,
            &owner.id,
            task_input(
                "每周复盘",
                Some("2026-12-11"),
                None,
                r#"{"kind":"weekly"}"#,
                None,
            ),
        )
        .unwrap();
        let occurrence_children = sync_task_children(
            &conn,
            &owner.id,
            TaskChildrenInput {
                parent_task_id: repeating.id.clone(),
                children: vec![
                    TaskChildInput {
                        id: None,
                        title: "回顾".to_string(),
                        status: "todo".to_string(),
                        sort_order: 0,
                    },
                    TaskChildInput {
                        id: None,
                        title: "计划".to_string(),
                        status: "todo".to_string(),
                        sort_order: 1,
                    },
                ],
                deleted_ids: vec![],
                occurrence_date: Some("2026-12-11".to_string()),
            },
        )
        .unwrap();
        sync_task_children(
            &conn,
            &owner.id,
            TaskChildrenInput {
                parent_task_id: repeating.id.clone(),
                children: occurrence_children
                    .iter()
                    .map(|child| TaskChildInput {
                        id: Some(child.id.clone()),
                        title: child.title.clone(),
                        status: if child.sort_order == 0 {
                            "done"
                        } else {
                            "todo"
                        }
                        .to_string(),
                        sort_order: child.sort_order,
                    })
                    .collect(),
                deleted_ids: vec![],
                occurrence_date: Some("2026-12-11".to_string()),
            },
        )
        .unwrap();
        let occurrence = get_task(&conn, &owner.id, &repeating.id).unwrap().unwrap();
        let overrides: serde_json::Value =
            serde_json::from_str(&occurrence.occurrence_overrides).unwrap();
        assert_eq!(overrides["2026-12-11"]["progress"], 50);
        assert_eq!(overrides["2026-12-11"]["status"], "todo");

        sync_task_children(
            &conn,
            &owner.id,
            TaskChildrenInput {
                parent_task_id: repeating.id.clone(),
                children: occurrence_children
                    .iter()
                    .map(|child| TaskChildInput {
                        id: Some(child.id.clone()),
                        title: child.title.clone(),
                        status: "done".to_string(),
                        sort_order: child.sort_order,
                    })
                    .collect(),
                deleted_ids: vec![],
                occurrence_date: Some("2026-12-11".to_string()),
            },
        )
        .unwrap();
        let completed_occurrence = get_task(&conn, &owner.id, &repeating.id).unwrap().unwrap();
        let completed_overrides: serde_json::Value =
            serde_json::from_str(&completed_occurrence.occurrence_overrides).unwrap();
        assert_eq!(completed_overrides["2026-12-11"]["progress"], 100);
        assert_eq!(completed_overrides["2026-12-11"]["status"], "done");
    }

    #[test]
    fn reminder_offsets_are_saved_and_validated() {
        let conn = memory_db();
        let user = create_initial_account(&conn, &account("提醒用户")).unwrap();
        let mut input = task_input(
            "准备会议",
            Some("2026-08-05"),
            Some("10:00"),
            "{\"kind\":\"none\"}",
            None,
        );
        input.reminder_offsets = vec![0, 15, 60];
        let task = save_task(&conn, &user.id, input).unwrap();
        assert_eq!(task.reminder_offsets, vec![0, 15, 60]);
        assert_eq!(
            conn.query_row(
                "SELECT reminder_offsets FROM tasks WHERE id = ?1",
                [&task.id],
                |row| row.get::<_, String>(0),
            )
            .unwrap(),
            "[0,15,60]"
        );

        let mut invalid = task_input(
            "准备会议",
            Some("2026-08-05"),
            Some("10:00"),
            "{\"kind\":\"none\"}",
            None,
        );
        invalid.reminder_offsets = vec![60, 15];
        assert!(validate_task_options(&invalid).is_err());
        invalid.reminder_offsets = vec![0, 5, 15, 30];
        assert!(validate_task_options(&invalid).is_err());
        invalid.reminder_offsets = vec![10];
        assert!(validate_task_options(&invalid).is_err());
        invalid.reminder_offsets = vec![15];
        invalid.planned_time = None;
        assert!(validate_task_options(&invalid).is_err());
    }

    #[test]
    fn overdue_non_repeating_tasks_are_rescheduled_without_touching_excluded_tasks() {
        let conn = memory_db();
        let owner = create_initial_account(&conn, &account("用户甲")).unwrap();
        conn.execute(
            "INSERT INTO users (id, username, password_hash, created_at) VALUES ('user-b', '用户乙', 'unused', 0)",
            [],
        )
        .unwrap();
        let overdue = save_task(
            &conn,
            &owner.id,
            task_input(
                "逾期事项",
                Some("2026-07-20"),
                Some("09:30"),
                r#"{"kind":"none"}"#,
                None,
            ),
        )
        .unwrap();
        let completed = save_task(
            &conn,
            &owner.id,
            task_input(
                "已完成事项",
                Some("2026-07-20"),
                None,
                r#"{"kind":"none"}"#,
                None,
            ),
        )
        .unwrap();
        set_task_status(&conn, &owner.id, &completed.id, "done", None).unwrap();
        let recurring = save_task(
            &conn,
            &owner.id,
            task_input(
                "重复事项",
                Some("2026-07-20"),
                None,
                r#"{"kind":"daily"}"#,
                None,
            ),
        )
        .unwrap();
        let undated = save_task(
            &conn,
            &owner.id,
            task_input("未安排事项", None, None, r#"{"kind":"none"}"#, None),
        )
        .unwrap();
        let parent = save_task(
            &conn,
            &owner.id,
            task_input("父事项", None, None, r#"{"kind":"none"}"#, None),
        )
        .unwrap();
        let child = save_task(
            &conn,
            &owner.id,
            task_input(
                "子事项",
                Some("2026-07-20"),
                None,
                r#"{"kind":"none"}"#,
                Some(parent.id),
            ),
        )
        .unwrap();
        let other_task = save_task(
            &conn,
            "user-b",
            task_input(
                "其他用户事项",
                Some("2026-07-20"),
                None,
                r#"{"kind":"none"}"#,
                None,
            ),
        )
        .unwrap();

        assert_eq!(
            reschedule_overdue_tasks(&conn, &owner.id, "2026-07-24").unwrap(),
            1
        );

        let updated = get_task(&conn, &owner.id, &overdue.id).unwrap().unwrap();
        assert_eq!(updated.planned_date.as_deref(), Some("2026-07-24"));
        assert_eq!(updated.planned_time.as_deref(), Some("09:30"));
        assert_eq!(
            get_task(&conn, &owner.id, &completed.id)
                .unwrap()
                .unwrap()
                .planned_date
                .as_deref(),
            Some("2026-07-20")
        );
        assert_eq!(
            get_task(&conn, &owner.id, &recurring.id)
                .unwrap()
                .unwrap()
                .planned_date
                .as_deref(),
            Some("2026-07-20")
        );
        assert!(get_task(&conn, &owner.id, &undated.id)
            .unwrap()
            .unwrap()
            .planned_date
            .is_none());
        assert_eq!(
            get_task(&conn, &owner.id, &child.id)
                .unwrap()
                .unwrap()
                .planned_date
                .as_deref(),
            Some("2026-07-20")
        );
        assert_eq!(
            get_task(&conn, "user-b", &other_task.id)
                .unwrap()
                .unwrap()
                .planned_date
                .as_deref(),
            Some("2026-07-20")
        );
    }

    #[test]
    fn encrypted_backup_can_be_verified_and_wrong_password_is_rejected() {
        let directory = tempfile::tempdir().unwrap();
        let source_path = directory.path().join("source.sqlite3");
        let conn = Connection::open(&source_path).unwrap();
        initialize(&conn).unwrap();
        create_initial_account(&conn, &account("备份用户")).unwrap();
        conn.execute_batch(
            "DROP TABLE anniversary_records;
             DROP TABLE anniversaries;
             ALTER TABLE users DROP COLUMN show_completed;
             PRAGMA user_version = 5;",
        )
        .unwrap();
        drop(conn);

        let snapshot = snapshot_database(&source_path).unwrap();
        let encrypted = encrypt_backup(&snapshot, "backup-password").unwrap();
        assert!(decrypt_backup(&encrypted, "wrong-password").is_err());

        let restored_path = directory.path().join("restored.sqlite3");
        write_new_file(
            &restored_path,
            &decrypt_backup(&encrypted, "backup-password").unwrap(),
        )
        .unwrap();
        validate_database_file(&restored_path).unwrap();
        let restored = Connection::open(restored_path).unwrap();
        initialize(&restored).unwrap();
        assert_eq!(
            restored
                .query_row("SELECT COUNT(*) FROM users", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert!(!restored
            .query_row("SELECT show_completed FROM users", [], |row| row
                .get::<_, bool>(0))
            .unwrap());
        assert_eq!(
            restored
                .query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            SCHEMA_VERSION
        );
    }

    #[test]
    fn anniversary_photos_survive_encrypted_backup_restore() {
        use base64::{engine::general_purpose::STANDARD, Engine};
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("source.sqlite3");
        let conn = Connection::open(&source).unwrap();
        initialize(&conn).unwrap();
        let user = create_initial_account(&conn, &account("纪念日用户")).unwrap();
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut jpeg)
            .encode(&[120, 160, 200], 1, 1, image::ExtendedColorType::Rgb8)
            .unwrap();
        let photo = format!("data:image/jpeg;base64,{}", STANDARD.encode(jpeg));
        let result = crate::anniversaries::save_anniversary(
            &conn,
            &user.id,
            crate::models::AnniversaryInput {
                id: None,
                kind: "birthday".into(),
                title: "生日".into(),
                date: "2023-12-13".into(),
                notes: "回忆".into(),
                pinned: true,
                theme: "warm".into(),
                photos: vec![photo.clone()],
                cover_index: 0,
            },
        )
        .unwrap();
        crate::anniversaries::save_anniversary_record(
            &conn,
            &user.id,
            crate::models::AnniversaryRecordInput {
                anniversary_id: result.summary.id.clone(),
                date: "2024-12-13".into(),
                notes: "一起吃蛋糕".into(),
                confirmed: true,
            },
        )
        .unwrap();
        drop(conn);
        let encrypted =
            encrypt_backup(&snapshot_database(&source).unwrap(), "backup-password").unwrap();
        let restored_path = directory.path().join("restored.sqlite3");
        write_new_file(
            &restored_path,
            &decrypt_backup(&encrypted, "backup-password").unwrap(),
        )
        .unwrap();
        validate_database_file(&restored_path).unwrap();
        let restored = Connection::open(&restored_path).unwrap();
        initialize(&restored).unwrap();
        let record =
            crate::anniversaries::get_anniversary(&restored, &user.id, &result.summary.id).unwrap();
        assert_eq!(record.photos, vec![photo]);
        assert_eq!(record.cover_index, 0);
        assert!(record.summary.pinned);
        assert_eq!(record.summary.notes, "回忆");
        let records = crate::anniversaries::list_anniversary_records(
            &restored,
            &user.id,
            Some(&result.summary.id),
            None,
            None,
        )
        .unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].notes, "一起吃蛋糕");
        assert!(records[0].confirmed_at.is_some());
        restored
            .execute_batch("DROP TABLE anniversary_records;")
            .unwrap();
        assert!(validate_database_file(&restored_path).is_err());
        restored.execute_batch("DROP TABLE anniversaries;").unwrap();
        drop(restored);
        assert!(validate_database_file(&restored_path).is_err());
    }

    #[test]
    fn task_owner_cannot_be_spoofed() {
        let conn = memory_db();
        let first = create_initial_account(&conn, &account("用户甲")).unwrap();
        let task = save_task(
            &conn,
            &first.id,
            TaskInput {
                id: None,
                title: "私人事项".to_string(),
                category_id: None,
                planned_date: None,
                planned_time: None,
                planned_end_time: None,
                schedule_kind: "all_day".to_string(),
                priority: "not_urgent_not_important".to_string(),
                repeat_rule: "{\"kind\":\"none\"}".to_string(),
                occurrence_overrides: "{}".to_string(),
                reminder_offsets: vec![],
                parent_task_id: None,
                failure_reason: None,
                notes: String::new(),
            },
        )
        .unwrap();
        conn.execute("INSERT INTO users (id, username, password_hash, created_at) VALUES ('user-b', '用户乙', 'unused', 0)", []).unwrap();
        assert!(delete_task(&conn, "user-b", &task.id).is_err());
    }
}
