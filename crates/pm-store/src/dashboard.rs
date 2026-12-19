use pm_core::{ActivityQuery, Dashboard, MemberWorkload, ProjectSummary, Result};
use rusqlite::{Connection, params};

use crate::{activity, internal, members, projects};

fn scalar_i64(conn: &Connection, sql: &str) -> Result<i64> {
    conn.query_row(sql, [], |row| row.get(0))
        .map_err(|error| internal("dashboard count", error))
}

fn scalar_f64(conn: &Connection, sql: &str) -> Result<f64> {
    conn.query_row(sql, [], |row| row.get(0))
        .map_err(|error| internal("dashboard total", error))
}

pub fn dashboard(conn: &Connection) -> Result<Dashboard> {
    let mut project_summaries = Vec::new();
    for project in projects::list_projects(conn)? {
        let (task_count, done_count, open_points, overdue_count): (i64, i64, f64, i64) = conn
            .query_row(
                "SELECT COUNT(*),
                        COALESCE(SUM(status = 'done'), 0),
                        COALESCE(SUM(CASE WHEN status NOT IN ('done', 'cancelled') THEN estimate ELSE 0 END), 0),
                        COALESCE(SUM(CASE WHEN status NOT IN ('done', 'cancelled') AND due_date IS NOT NULL AND due_date < date('now') THEN 1 ELSE 0 END), 0)
                 FROM tasks WHERE project_id = ?1",
                params![project.id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .map_err(|error| internal("project summary", error))?;
        project_summaries.push(ProjectSummary {
            project,
            task_count,
            done_count,
            open_points,
            overdue_count,
        });
    }

    let mut workload = Vec::new();
    for member in members::list_members(conn)? {
        let (assigned_count, in_progress_count, open_points, overdue_count): (i64, i64, f64, i64) = conn
            .query_row(
                "SELECT COUNT(*),
                        COALESCE(SUM(status = 'in_progress'), 0),
                        COALESCE(SUM(CASE WHEN status NOT IN ('done', 'cancelled') THEN estimate ELSE 0 END), 0),
                        COALESCE(SUM(CASE WHEN status NOT IN ('done', 'cancelled') AND due_date IS NOT NULL AND due_date < date('now') THEN 1 ELSE 0 END), 0)
                 FROM tasks WHERE assignee_id = ?1 AND status != 'cancelled'",
                params![member.id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .map_err(|error| internal("member workload", error))?;
        workload.push(MemberWorkload {
            member,
            assigned_count,
            in_progress_count,
            open_points,
            overdue_count,
        });
    }

    Ok(Dashboard {
        project_count: scalar_i64(conn, "SELECT COUNT(*) FROM projects")?,
        active_project_count: scalar_i64(
            conn,
            "SELECT COUNT(*) FROM projects WHERE status = 'active'",
        )?,
        task_count: scalar_i64(conn, "SELECT COUNT(*) FROM tasks")?,
        open_task_count: scalar_i64(
            conn,
            "SELECT COUNT(*) FROM tasks WHERE status NOT IN ('done', 'cancelled')",
        )?,
        done_task_count: scalar_i64(conn, "SELECT COUNT(*) FROM tasks WHERE status = 'done'")?,
        overdue_task_count: scalar_i64(
            conn,
            "SELECT COUNT(*) FROM tasks WHERE status NOT IN ('done', 'cancelled') AND due_date IS NOT NULL AND due_date < date('now')",
        )?,
        total_points: scalar_f64(conn, "SELECT COALESCE(SUM(estimate), 0) FROM tasks")?,
        open_points: scalar_f64(
            conn,
            "SELECT COALESCE(SUM(estimate), 0) FROM tasks WHERE status NOT IN ('done', 'cancelled')",
        )?,
        projects: project_summaries,
        workload,
        recent_activity: activity::list_activity(
            conn,
            &ActivityQuery {
                project_id: None,
                limit: Some(12),
            },
        )?,
    })
}
