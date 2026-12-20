//! Full-text search over the FTS5 index maintained by database triggers.

use pm_core::{Result, SearchResult};
use rusqlite::{Connection, params};

use crate::internal;

/// Searches task titles/descriptions and comment bodies within one workspace.
/// FTS5 MATCH syntax powers prefix and phrase queries; malformed queries fall
/// back to a plain-terms search rather than erroring.
pub fn search(
    conn: &Connection,
    workspace_id: &str,
    query: &str,
    project_id: Option<&str>,
    limit: i64,
) -> Result<Vec<SearchResult>> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let fts_query = escape_fts(trimmed);
    let sql = "SELECT s.entity_id, s.entity_type, s.project_id, s.title,
                      snippet(search_index, 4, '<mark>', '</mark>', '…', 24)
               FROM search_index s
               JOIN projects p ON p.id = s.project_id
               WHERE search_index MATCH ?1 AND p.workspace_id = ?2
               AND (?3 = '' OR s.project_id = ?3)
               ORDER BY rank LIMIT ?4";
    let mut statement = conn
        .prepare(sql)
        .map_err(|error| internal("prepare search", error))?;
    let rows = statement
        .query_map(
            params![
                fts_query,
                workspace_id,
                project_id.unwrap_or(""),
                limit.clamp(1, 100)
            ],
            |row| {
                Ok(SearchResult {
                    entity_id: row.get(0)?,
                    entity_type: row.get(1)?,
                    project_id: row.get(2)?,
                    title: row.get(3)?,
                    snippet: row.get(4)?,
                })
            },
        )
        .map_err(|error| internal("query search", error))?;
    let mut results = Vec::new();
    for row in rows {
        results.push(row.map_err(|error| internal("read search", error))?);
    }
    Ok(results)
}

/// Quotes every term so user input never breaks FTS5 query syntax; trailing
/// asterisk enables prefix matching on the last token.
fn escape_fts(query: &str) -> String {
    let terms: Vec<String> = query
        .split_whitespace()
        .map(|term| {
            let cleaned: String = term
                .chars()
                .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
                .collect();
            format!("\"{cleaned}\"")
        })
        .collect();
    if terms.is_empty() {
        return "\"\"".into();
    }
    let mut joined = terms.join(" ");
    joined.push_str(" OR ");
    joined.push_str(
        &query
            .split_whitespace()
            .filter_map(|term| {
                let cleaned: String = term
                    .chars()
                    .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
                    .collect();
                if cleaned.is_empty() {
                    None
                } else {
                    Some(format!("\"{cleaned}\"*"))
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
    );
    joined
}
