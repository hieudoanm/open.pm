use std::path::{Component, Path as FsPath, PathBuf};
use std::sync::Arc;

use axum::Extension;
use axum::body::Body;
use axum::extract::{Multipart, Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Json, Response};
use pm_core::{AppError, Attachment, Result};
use pm_store::{activity, attachments, tasks};
use uuid::Uuid;

use super::{connection, not_found};
use crate::auth::CurrentUser;
use crate::state::AppState;

const MAX_ATTACHMENT_BYTES: usize = 20 * 1024 * 1024;

fn clean_filename(value: &str) -> Result<String> {
    let without_windows_path = value.replace('\\', "/");
    let name = FsPath::new(&without_windows_path)
        .file_name()
        .and_then(|part| part.to_str())
        .unwrap_or_default()
        .chars()
        .map(|character| {
            if character.is_control() || character == '"' {
                '_'
            } else {
                character
            }
        })
        .collect::<String>()
        .trim()
        .chars()
        .take(160)
        .collect::<String>();
    if name.is_empty() {
        return Err(AppError::BadRequest(
            "attachment filename is required".into(),
        ));
    }
    Ok(name)
}

pub(crate) fn attachment_absolute_path(data_dir: &FsPath, storage_path: &str) -> Option<PathBuf> {
    let relative = FsPath::new(storage_path);
    if relative.is_absolute() {
        return None;
    }
    let mut path = data_dir.to_path_buf();
    for component in relative.components() {
        match component {
            Component::Normal(part) => path.push(part),
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(path)
}

pub(crate) async fn remove_attachment_file(data_dir: &FsPath, storage_path: &str) {
    if let Some(path) = attachment_absolute_path(data_dir, storage_path) {
        let _ = tokio::fs::remove_file(path).await;
    }
}

pub async fn list(
    State(state): State<Arc<AppState>>,
    Path(task_id): Path<String>,
) -> Result<Json<Vec<Attachment>>> {
    let conn = connection(&state).await?;
    if tasks::get_task(&conn, &task_id)?.is_none() {
        return Err(not_found("task"));
    }
    Ok(Json(attachments::list_attachments(&conn, &task_id)?))
}

pub async fn upload(
    State(state): State<Arc<AppState>>,
    Extension(current): Extension<CurrentUser>,
    Path(task_id): Path<String>,
    mut multipart: Multipart,
) -> Result<Json<Attachment>> {
    let conn = connection(&state).await?;
    let task = tasks::get_task(&conn, &task_id)?.ok_or_else(|| not_found("task"))?;
    let mut filename = None;
    let mut content_type = None;
    let mut bytes = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|error| AppError::BadRequest(format!("invalid multipart upload: {error}")))?
    {
        if field.name() != Some("file") {
            continue;
        }
        filename = field.file_name().map(clean_filename).transpose()?;
        content_type = field
            .content_type()
            .map(str::to_string)
            .or(Some("application/octet-stream".into()));
        let data = field
            .bytes()
            .await
            .map_err(|error| AppError::BadRequest(format!("invalid attachment data: {error}")))?;
        bytes = Some(data);
        break;
    }

    let filename = filename.ok_or_else(|| AppError::BadRequest("file field is required".into()))?;
    let bytes = bytes.ok_or_else(|| AppError::BadRequest("file field is required".into()))?;
    if bytes.is_empty() {
        return Err(AppError::BadRequest("attachment cannot be empty".into()));
    }
    if bytes.len() > MAX_ATTACHMENT_BYTES {
        return Err(AppError::BadRequest(
            "attachment exceeds the 20 MiB limit".into(),
        ));
    }

    let id = Uuid::new_v4().to_string();
    let storage_path = format!("attachments/{id}");
    let absolute = attachment_absolute_path(&state.data_dir, &storage_path)
        .ok_or_else(|| AppError::Internal("invalid attachment storage path".into()))?;
    if let Some(parent) = absolute.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|error| AppError::Internal(format!("create attachment directory: {error}")))?;
    }
    tokio::fs::write(&absolute, &bytes)
        .await
        .map_err(|error| AppError::Internal(format!("write attachment: {error}")))?;

    let attachment = match attachments::create_attachment(
        &conn,
        &attachments::NewAttachment {
            id,
            task_id: task_id.clone(),
            filename,
            content_type: content_type.unwrap_or_else(|| "application/octet-stream".into()),
            size_bytes: bytes.len() as i64,
            storage_path,
            uploaded_by: current.0.member_id.clone(),
            external_url: None,
        },
    ) {
        Ok(attachment) => attachment,
        Err(error) => {
            let _ = tokio::fs::remove_file(&absolute).await;
            return Err(error);
        }
    };
    activity::record_activity(
        &conn,
        Some(&task.project_id),
        Some(&task.id),
        current.0.member_id.as_deref(),
        "attachment.created",
        &format!("Attached {} to “{}”", attachment.filename, task.title),
    )?;
    Ok(Json(attachment))
}

pub async fn download(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Response> {
    let conn = connection(&state).await?;
    let attachment =
        attachments::get_attachment(&conn, &id)?.ok_or_else(|| not_found("attachment"))?;
    let path = attachment_absolute_path(&state.data_dir, &attachment.storage_path)
        .ok_or_else(|| AppError::Internal("invalid attachment storage path".into()))?;
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|_| AppError::NotFound("attachment file not found".into()))?;
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&attachment.content_type)
            .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
    );
    let filename = attachment.filename.replace(['"', '\\'], "_");
    if let Ok(value) = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\"")) {
        headers.insert(header::CONTENT_DISPOSITION, value);
    }
    Ok((StatusCode::OK, headers, Body::from(bytes)).into_response())
}

pub async fn remove(
    State(state): State<Arc<AppState>>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<StatusCode> {
    let conn = connection(&state).await?;
    let attachment =
        attachments::get_attachment(&conn, &id)?.ok_or_else(|| not_found("attachment"))?;
    let owner = current.0.member_id.as_deref();
    let is_owner = owner.is_some() && attachment.uploaded_by.as_deref() == owner;
    if current.0.role != "admin" && !is_owner {
        return Err(AppError::Forbidden(
            "only the uploader or an administrator can delete this attachment".into(),
        ));
    }
    let task = tasks::get_task(&conn, &attachment.task_id)?;
    if !attachments::delete_attachment(&conn, &id)? {
        return Err(not_found("attachment"));
    }
    remove_attachment_file(&state.data_dir, &attachment.storage_path).await;
    if let Some(task) = task {
        activity::record_activity(
            &conn,
            Some(&task.project_id),
            Some(&task.id),
            current.0.member_id.as_deref(),
            "attachment.deleted",
            &format!(
                "Removed attachment {} from “{}”",
                attachment.filename, task.title
            ),
        )?;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Project-level attachment browser: every file in the workspace with task
/// and project context, newest first.
pub async fn gallery(
    State(state): State<Arc<AppState>>,
    axum::Extension(workspace): axum::Extension<crate::auth::CurrentWorkspace>,
) -> Result<Json<Vec<serde_json::Value>>> {
    let conn = connection(&state).await?;
    Ok(Json(pm_store::attachments::list_workspace_attachments(
        &conn,
        &workspace.0,
    )?))
}
