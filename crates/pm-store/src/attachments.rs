use pm_core::{Attachment, Result};
use rusqlite::{Connection, params};

use crate::{internal, now, write_error};

const COLS: &str =
    "id, task_id, filename, content_type, size_bytes, storage_path, uploaded_by, created_at";

fn row_to_attachment(row: &rusqlite::Row) -> rusqlite::Result<Attachment> {
    Ok(Attachment {
        id: row.get(0)?,
        task_id: row.get(1)?,
        filename: row.get(2)?,
        content_type: row.get(3)?,
        size_bytes: row.get(4)?,
        storage_path: row.get(5)?,
        uploaded_by: row.get(6)?,
        created_at: row.get(7)?,
    })
}

#[derive(Debug, Clone)]
pub struct NewAttachment {
    pub id: String,
    pub task_id: String,
    pub filename: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub storage_path: String,
    pub uploaded_by: Option<String>,
}

pub fn create_attachment(conn: &Connection, new: &NewAttachment) -> Result<Attachment> {
    let attachment = Attachment {
        id: new.id.clone(),
        task_id: new.task_id.clone(),
        filename: new.filename.clone(),
        content_type: new.content_type.clone(),
        size_bytes: new.size_bytes,
        storage_path: new.storage_path.clone(),
        uploaded_by: new.uploaded_by.clone(),
        created_at: now(),
    };
    conn.execute(
        "INSERT INTO attachments (id, task_id, filename, content_type, size_bytes, storage_path, uploaded_by, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            attachment.id,
            attachment.task_id,
            attachment.filename,
            attachment.content_type,
            attachment.size_bytes,
            attachment.storage_path,
            attachment.uploaded_by,
            attachment.created_at
        ],
    )
    .map_err(|error| write_error("create attachment", error))?;
    Ok(attachment)
}

pub fn get_attachment(conn: &Connection, id: &str) -> Result<Option<Attachment>> {
    let mut statement = conn
        .prepare(&format!("SELECT {COLS} FROM attachments WHERE id = ?1"))
        .map_err(|error| internal("prepare attachment", error))?;
    let mut rows = statement
        .query_map(params![id], row_to_attachment)
        .map_err(|error| internal("query attachment", error))?;
    match rows.next() {
        Some(Ok(attachment)) => Ok(Some(attachment)),
        Some(Err(error)) => Err(internal("read attachment", error)),
        None => Ok(None),
    }
}

pub fn list_attachments(conn: &Connection, task_id: &str) -> Result<Vec<Attachment>> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {COLS} FROM attachments WHERE task_id = ?1 ORDER BY created_at"
        ))
        .map_err(|error| internal("prepare attachments", error))?;
    let rows = statement
        .query_map(params![task_id], row_to_attachment)
        .map_err(|error| internal("query attachments", error))?;
    let mut attachments = Vec::new();
    for row in rows {
        attachments.push(row.map_err(|error| internal("read attachments", error))?);
    }
    Ok(attachments)
}

pub fn list_all_attachments(conn: &Connection) -> Result<Vec<Attachment>> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {COLS} FROM attachments ORDER BY created_at"
        ))
        .map_err(|error| internal("prepare all attachments", error))?;
    let rows = statement
        .query_map([], row_to_attachment)
        .map_err(|error| internal("query all attachments", error))?;
    let mut attachments = Vec::new();
    for row in rows {
        attachments.push(row.map_err(|error| internal("read all attachments", error))?);
    }
    Ok(attachments)
}

pub fn delete_attachment(conn: &Connection, id: &str) -> Result<bool> {
    let count = conn
        .execute("DELETE FROM attachments WHERE id = ?1", params![id])
        .map_err(|error| write_error("delete attachment", error))?;
    Ok(count > 0)
}
