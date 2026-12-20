use pm_core::{
    ActivityQuery, BurndownPoint, Dashboard, MemberWorkload, ProjectSummary, Result, SprintVelocity,
};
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
        velocity: velocity(conn)?,
        burndown: burndown(conn)?,
        avg_cycle_days: avg_cycle_days(conn)?,
    })
}

/// Completed points per sprint, most recently ended first. Only closed/active
/// sprints with completed work appear.
fn velocity(conn: &Connection) -> Result<Vec<SprintVelocity>> {
    let mut statement = conn
        .prepare(
            "SELECT sprints.id, sprints.name, sprints.project_id,
                    COALESCE(SUM(tasks.estimate), 0), COUNT(tasks.id)
             FROM sprints
             JOIN tasks ON tasks.sprint_id = sprints.id AND tasks.status = 'done'
             GROUP BY sprints.id
             ORDER BY sprints.end_date DESC NULLS LAST
             LIMIT 12",
        )
        .map_err(|error| internal("prepare velocity", error))?;
    let rows = statement
        .query_map([], |row| {
            Ok(SprintVelocity {
                sprint_id: row.get(0)?,
                sprint_name: row.get(1)?,
                project_id: row.get(2)?,
                completed_points: row.get(3)?,
                completed_count: row.get(4)?,
            })
        })
        .map_err(|error| internal("query velocity", error))?;
    let mut result = Vec::new();
    for row in rows {
        result.push(row.map_err(|error| internal("read velocity", error))?);
    }
    Ok(result)
}

/// Reconstructs open work over the last 30 days from creation and completion
/// timestamps. Cancellation is approximated as completion for the series.
fn burndown(conn: &Connection) -> Result<Vec<BurndownPoint>> {
    let mut points = Vec::new();
    for days_ago in (0..30).rev() {
        let (open_count, open_points): (i64, f64) = conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(estimate), 0) FROM tasks
                 WHERE date(created_at) <= date('now', ?1)
                   AND (completed_at IS NULL OR date(completed_at) > date('now', ?1))",
                rusqlite::params![format!("-{days_ago} days")],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(|error| internal("burndown", error))?;
        let date: String = conn
            .query_row(
                "SELECT date('now', ?1)",
                rusqlite::params![format!("-{days_ago} days")],
                |row| row.get(0),
            )
            .map_err(|error| internal("burndown date", error))?;
        points.push(BurndownPoint {
            date,
            open_points,
            open_count,
        });
    }
    Ok(points)
}

fn avg_cycle_days(conn: &Connection) -> Result<f64> {
    conn.query_row(
        "SELECT COALESCE(AVG(julianday(completed_at) - julianday(created_at)), 0)
         FROM tasks WHERE completed_at IS NOT NULL AND status = 'done'",
        [],
        |row| row.get(0),
    )
    .map_err(|error| internal("cycle time", error))
}
