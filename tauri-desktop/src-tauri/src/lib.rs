mod anniversaries;
mod db;
#[cfg(target_os = "macos")]
mod macos_notifications;
mod models;
mod sync;
mod sync_http;
mod sync_merge;
mod sync_repo;

use sync::{
    sync_bind, sync_cancel_initialization, sync_get_status, sync_login, sync_now, sync_register,
    sync_unbind,
};

fn after_write<T>(app: &tauri::AppHandle, result: Result<T, String>) -> Result<T, String> {
    if result.is_ok() {
        sync::schedule(app);
    }
    result
}

use anniversaries::{
    delete_anniversary, get_anniversary, list_anniversaries, list_anniversary_records,
    pin_anniversary, save_anniversary, save_anniversary_record,
};
use db::{
    active_user, backup_app_data, complete_task_with_children, count_unfinished_task_children,
    create_initial_account, delete_category, delete_task, get_last_task_category,
    get_last_task_priority, list_categories, list_task_children, list_tasks, login, logout,
    needs_setup, open_app_db, reschedule_overdue_tasks, reschedule_task, restore_app_data,
    save_category, save_last_task_category, save_last_task_priority, save_show_completed,
    save_task, set_task_progress, set_task_status, sync_task_children, today_string,
};
use models::{
    AccountInput, BootState, Category, CategoryInput, ReminderNotificationRequest,
    ReminderPermissionResult, Task, TaskChildrenInput, TaskInput, TaskQuery, TaskView, UserSession,
};
use models::{
    Anniversary, AnniversaryInput, AnniversaryRecord, AnniversaryRecordInput, AnniversarySummary,
};

#[tauri::command]
fn list_user_anniversary_records(
    app: tauri::AppHandle,
    anniversary_id: Option<String>,
    start_date: Option<String>,
    end_date: Option<String>,
) -> Result<Vec<AnniversaryRecord>, String> {
    let conn = open_app_db(&app)?;
    list_anniversary_records(
        &conn,
        &require_user_id(&conn)?,
        anniversary_id.as_deref(),
        start_date.as_deref(),
        end_date.as_deref(),
    )
}

#[tauri::command]
fn save_user_anniversary_record(
    app: tauri::AppHandle,
    input: AnniversaryRecordInput,
) -> Result<AnniversaryRecord, String> {
    let conn = open_app_db(&app)?;
    after_write(
        &app,
        save_anniversary_record(&conn, &require_user_id(&conn)?, input),
    )
}

#[tauri::command]
fn list_user_anniversaries(app: tauri::AppHandle) -> Result<Vec<AnniversarySummary>, String> {
    let conn = open_app_db(&app)?;
    list_anniversaries(&conn, &require_user_id(&conn)?)
}

#[tauri::command]
fn get_user_anniversary(
    app: tauri::AppHandle,
    anniversary_id: String,
) -> Result<Anniversary, String> {
    let conn = open_app_db(&app)?;
    get_anniversary(&conn, &require_user_id(&conn)?, &anniversary_id)
}

#[tauri::command]
fn save_user_anniversary(
    app: tauri::AppHandle,
    input: AnniversaryInput,
) -> Result<Anniversary, String> {
    let conn = open_app_db(&app)?;
    after_write(
        &app,
        save_anniversary(&conn, &require_user_id(&conn)?, input),
    )
}

#[tauri::command]
fn remove_user_anniversary(app: tauri::AppHandle, anniversary_id: String) -> Result<(), String> {
    let conn = open_app_db(&app)?;
    after_write(
        &app,
        delete_anniversary(&conn, &require_user_id(&conn)?, &anniversary_id),
    )
}

#[tauri::command]
fn pin_user_anniversary(
    app: tauri::AppHandle,
    anniversary_id: String,
    pinned: bool,
) -> Result<(), String> {
    let conn = open_app_db(&app)?;
    after_write(
        &app,
        pin_anniversary(&conn, &require_user_id(&conn)?, &anniversary_id, pinned),
    )
}

#[tauri::command]
fn get_boot_state(app: tauri::AppHandle) -> Result<BootState, String> {
    let conn = open_app_db(&app)?;
    Ok(BootState {
        needs_setup: needs_setup(&conn)?,
        session: active_user(&conn)?,
    })
}

#[tauri::command]
fn create_account(app: tauri::AppHandle, input: AccountInput) -> Result<UserSession, String> {
    create_initial_account(&open_app_db(&app)?, &input)
}

#[tauri::command]
fn login_user(app: tauri::AppHandle, input: AccountInput) -> Result<UserSession, String> {
    login(&open_app_db(&app)?, &input)
}

#[tauri::command]
fn logout_user(app: tauri::AppHandle) -> Result<(), String> {
    logout(&open_app_db(&app)?)
}

#[tauri::command]
fn save_user_show_completed(
    app: tauri::AppHandle,
    view: TaskView,
    show_completed: bool,
) -> Result<bool, String> {
    let conn = open_app_db(&app)?;
    after_write(
        &app,
        save_show_completed(&conn, &require_user_id(&conn)?, view, show_completed),
    )
}

#[tauri::command]
fn get_user_last_task_category(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let conn = open_app_db(&app)?;
    get_last_task_category(&conn, &require_user_id(&conn)?)
}

#[tauri::command]
fn save_user_last_task_category(
    app: tauri::AppHandle,
    category_id: Option<String>,
) -> Result<Option<String>, String> {
    let conn = open_app_db(&app)?;
    after_write(
        &app,
        save_last_task_category(&conn, &require_user_id(&conn)?, category_id.as_deref()),
    )
}

#[tauri::command]
fn get_user_last_task_priority(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let conn = open_app_db(&app)?;
    get_last_task_priority(&conn, &require_user_id(&conn)?)
}

#[tauri::command]
fn save_user_last_task_priority(app: tauri::AppHandle, priority: String) -> Result<String, String> {
    let conn = open_app_db(&app)?;
    after_write(
        &app,
        save_last_task_priority(&conn, &require_user_id(&conn)?, &priority),
    )
}

#[tauri::command]
fn list_user_categories(app: tauri::AppHandle) -> Result<Vec<Category>, String> {
    let conn = open_app_db(&app)?;
    list_categories(&conn, &require_user_id(&conn)?)
}

#[tauri::command]
fn save_user_category(app: tauri::AppHandle, input: CategoryInput) -> Result<Category, String> {
    let conn = open_app_db(&app)?;
    after_write(&app, save_category(&conn, &require_user_id(&conn)?, input))
}

#[tauri::command]
fn remove_user_category(app: tauri::AppHandle, category_id: String) -> Result<(), String> {
    let conn = open_app_db(&app)?;
    after_write(
        &app,
        delete_category(&conn, &require_user_id(&conn)?, &category_id),
    )
}

#[tauri::command]
fn list_user_tasks(app: tauri::AppHandle, query: TaskQuery) -> Result<Vec<Task>, String> {
    let conn = open_app_db(&app)?;
    let owner_id = require_user_id(&conn)?;
    if reschedule_overdue_tasks(&conn, &owner_id, &today_string())? > 0 {
        sync::schedule(&app);
    }
    let mut tasks = list_tasks(&conn, &owner_id)?;
    let search = query.search.unwrap_or_default().trim().to_lowercase();
    tasks.retain(|task| {
        let matches_status = query.include_completed || task.status == "todo";
        let matches_search = search.is_empty()
            || task.title.to_lowercase().contains(&search)
            || task.notes.to_lowercase().contains(&search);
        let matches_start = query.start_date.as_ref().is_none_or(|date| {
            task.planned_date
                .as_ref()
                .is_some_and(|value| value >= date)
        });
        let matches_end = query.end_date.as_ref().is_none_or(|date| {
            task.planned_date
                .as_ref()
                .is_some_and(|value| value <= date)
        });
        matches_status && matches_search && matches_start && matches_end
    });
    Ok(tasks)
}

#[tauri::command]
fn save_user_task(app: tauri::AppHandle, input: TaskInput) -> Result<Task, String> {
    let conn = open_app_db(&app)?;
    after_write(&app, save_task(&conn, &require_user_id(&conn)?, input))
}

#[tauri::command]
fn remove_user_task(app: tauri::AppHandle, task_id: String) -> Result<(), String> {
    let conn = open_app_db(&app)?;
    after_write(&app, delete_task(&conn, &require_user_id(&conn)?, &task_id))
}

#[tauri::command]
fn list_user_task_children(
    app: tauri::AppHandle,
    parent_task_id: String,
    occurrence_date: Option<String>,
) -> Result<Vec<Task>, String> {
    let conn = open_app_db(&app)?;
    list_task_children(
        &conn,
        &require_user_id(&conn)?,
        &parent_task_id,
        occurrence_date.as_deref(),
    )
}

#[tauri::command]
fn sync_user_task_children(
    app: tauri::AppHandle,
    input: TaskChildrenInput,
) -> Result<Vec<Task>, String> {
    let conn = open_app_db(&app)?;
    after_write(
        &app,
        sync_task_children(&conn, &require_user_id(&conn)?, input),
    )
}

#[tauri::command]
fn set_user_task_status(
    app: tauri::AppHandle,
    task_id: String,
    status: String,
    failure_reason: Option<String>,
) -> Result<Task, String> {
    let conn = open_app_db(&app)?;
    after_write(
        &app,
        set_task_status(
            &conn,
            &require_user_id(&conn)?,
            &task_id,
            &status,
            failure_reason.as_deref(),
        ),
    )
}

#[tauri::command]
fn set_user_task_progress(
    app: tauri::AppHandle,
    task_id: String,
    progress: i64,
) -> Result<Task, String> {
    let conn = open_app_db(&app)?;
    after_write(
        &app,
        set_task_progress(&conn, &require_user_id(&conn)?, &task_id, progress),
    )
}

#[tauri::command]
fn count_unfinished_user_task_children(
    app: tauri::AppHandle,
    task_id: String,
) -> Result<usize, String> {
    let conn = open_app_db(&app)?;
    count_unfinished_task_children(&conn, &require_user_id(&conn)?, &task_id)
}

#[tauri::command]
fn complete_user_task_with_children(
    app: tauri::AppHandle,
    task_id: String,
) -> Result<Task, String> {
    let conn = open_app_db(&app)?;
    after_write(
        &app,
        complete_task_with_children(&conn, &require_user_id(&conn)?, &task_id),
    )
}

#[tauri::command]
fn reschedule_user_task(
    app: tauri::AppHandle,
    task_id: String,
    planned_date: Option<String>,
) -> Result<Task, String> {
    let conn = open_app_db(&app)?;
    after_write(
        &app,
        reschedule_task(&conn, &require_user_id(&conn)?, &task_id, planned_date),
    )
}

#[tauri::command]
fn backup_app_data_command(
    app: tauri::AppHandle,
    backup_path: String,
    password: String,
) -> Result<String, String> {
    backup_app_data(&app, backup_path, password)
}

#[tauri::command]
fn restore_app_data_command(
    app: tauri::AppHandle,
    backup_path: String,
    password: String,
) -> Result<String, String> {
    restore_app_data(&app, backup_path, password)
}

#[tauri::command]
async fn get_native_reminder_permission() -> ReminderPermissionResult {
    #[cfg(target_os = "macos")]
    return tauri::async_runtime::spawn_blocking(macos_notifications::permission)
        .await
        .unwrap_or_else(|error| ReminderPermissionResult {
            status: "error".to_string(),
            detail: Some(format!("无法读取 macOS 通知权限：{error}")),
        });
    #[cfg(not(target_os = "macos"))]
    ReminderPermissionResult {
        status: "unsupported".to_string(),
        detail: None,
    }
}

#[tauri::command]
async fn request_native_reminder_permission() -> ReminderPermissionResult {
    #[cfg(target_os = "macos")]
    return tauri::async_runtime::spawn_blocking(macos_notifications::request_permission)
        .await
        .unwrap_or_else(|error| ReminderPermissionResult {
            status: "error".to_string(),
            detail: Some(format!("无法请求 macOS 通知权限：{error}")),
        });
    #[cfg(not(target_os = "macos"))]
    ReminderPermissionResult {
        status: "unsupported".to_string(),
        detail: None,
    }
}

#[tauri::command]
async fn replace_native_reminders(
    requests: Vec<ReminderNotificationRequest>,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    return tauri::async_runtime::spawn_blocking(move || {
        macos_notifications::replace_reminders(requests)
    })
    .await
    .map_err(|error| format!("无法同步 macOS 系统提醒：{error}"))?;
    #[cfg(not(target_os = "macos"))]
    {
        let _ = requests;
        Err("当前系统不支持原生提醒排程".to_string())
    }
}

#[tauri::command]
async fn clear_native_reminders() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    return tauri::async_runtime::spawn_blocking(macos_notifications::clear_reminders)
        .await
        .map_err(|error| format!("无法清除待发提醒：{error}"))?;
    #[cfg(not(target_os = "macos"))]
    Ok(())
}

#[tauri::command]
async fn send_native_reminder_test_notification() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    return tauri::async_runtime::spawn_blocking(macos_notifications::send_test_notification)
        .await
        .map_err(|error| format!("测试通知发送失败：{error}"))?;
    #[cfg(not(target_os = "macos"))]
    Err("当前系统不支持原生测试通知".to_string())
}

#[tauri::command]
async fn open_native_reminder_notification_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    return tauri::async_runtime::spawn_blocking(macos_notifications::open_notification_settings)
        .await
        .map_err(|error| format!("无法打开 macOS 通知设置：{error}"))?;
    #[cfg(not(target_os = "macos"))]
    Err("当前系统不支持打开通知设置".to_string())
}

fn require_user_id(conn: &rusqlite::Connection) -> Result<String, String> {
    active_user(conn)?
        .map(|user| user.id)
        .ok_or_else(|| "当前未登录，请重新登录".to_string())
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            #[cfg(target_os = "macos")]
            macos_notifications::initialize();
            sync::start(app.handle().clone());
            Ok(())
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            sync_get_status,
            sync_register,
            sync_login,
            sync_bind,
            sync_cancel_initialization,
            sync_now,
            sync_unbind,
            get_boot_state,
            create_account,
            login_user,
            logout_user,
            save_user_show_completed,
            get_user_last_task_category,
            save_user_last_task_category,
            get_user_last_task_priority,
            save_user_last_task_priority,
            list_user_categories,
            list_user_anniversaries,
            list_user_anniversary_records,
            save_user_anniversary_record,
            get_user_anniversary,
            save_user_anniversary,
            remove_user_anniversary,
            pin_user_anniversary,
            save_user_category,
            remove_user_category,
            list_user_tasks,
            save_user_task,
            remove_user_task,
            list_user_task_children,
            sync_user_task_children,
            set_user_task_status,
            set_user_task_progress,
            count_unfinished_user_task_children,
            complete_user_task_with_children,
            reschedule_user_task,
            backup_app_data_command,
            restore_app_data_command,
            get_native_reminder_permission,
            request_native_reminder_permission,
            replace_native_reminders,
            clear_native_reminders,
            send_native_reminder_test_notification,
            open_native_reminder_notification_settings
        ])
        .run(tauri::generate_context!())
        .expect("运行岁岁时光桌面端失败");
}
