//! Project health reports: progress, overdue ratio and a weekly completed
//! points trend, plus CSV serialization for export.

use pm_core::{PointsTrendPoint, ProjectHealth, Result};
use rusqlite::{Connection, params};

use crate::internal;
use crate::projects;

pub fn project_health(conn: &Connection, project_id: &str) -> Result<Option<ProjectHealth>> {
    let Some(project) = projects::get_project(conn, project_id)? else {
        return Ok(None);
    };
    let (task_count, done_count, overdue_count, open_points, total_points): (
        i64,
        i64,
        i64,
        f64,
        f64,
    ) = conn
        .query_row(
            "SELECT COUNT(*),
                    COALESCE(SUM(status = 'done'), 0),
                    COALESCE(SUM(due_date < date('now') AND status NOT IN ('done', 'cancelled')), 0),
                    COALESCE(SUM(CASE WHEN status NOT IN ('done', 'cancelled') THEN estimate ELSE 0 END), 0),
                    COALESCE(SUM(estimate), 0)
             FROM tasks WHERE project_id = ?1",
            params![project_id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )
        .map_err(|error| internal("project health stats", error))?;
    let progress = if task_count > 0 {
        done_count as f64 / task_count as f64
    } else {
        0.0
    };
    let open_count = task_count - done_count;
    let overdue_ratio = if open_count > 0 {
        overdue_count as f64 / open_count as f64
    } else {
        0.0
    };
    // Weekly completed points over the last 12 weeks, oldest first.
    let mut statement = conn
        .prepare(
            "SELECT strftime('%Y-W%W', completed_at) AS week, COALESCE(SUM(estimate), 0)
             FROM tasks
             WHERE project_id = ?1 AND completed_at IS NOT NULL
               AND completed_at >= datetime('now', '-84 days')
             GROUP BY week ORDER BY week",
        )
        .map_err(|error| internal("prepare points trend", error))?;
    let rows = statement
        .query_map(params![project_id], |row| {
            Ok(PointsTrendPoint {
                week: row.get(0)?,
                completed_points: row.get(1)?,
            })
        })
        .map_err(|error| internal("query points trend", error))?;
    let mut points_trend = Vec::new();
    for row in rows {
        points_trend.push(row.map_err(|error| internal("read points trend", error))?);
    }
    Ok(Some(ProjectHealth {
        project,
        task_count,
        done_count,
        overdue_count,
        open_points,
        total_points,
        progress,
        overdue_ratio,
        points_trend,
        generated_at: crate::now(),
    }))
}

/// Renders the health report as CSV for spreadsheet import.
pub fn health_csv(health: &ProjectHealth) -> String {
    let mut out = String::from("metric,value\n");
    out.push_str(&format!("project,{}\n", csv_cell(&health.project.name)));
    out.push_str(&format!("key,{}\n", csv_cell(&health.project.key)));
    out.push_str(&format!("generated_at,{}\n", health.generated_at));
    out.push_str(&format!("task_count,{}\n", health.task_count));
    out.push_str(&format!("done_count,{}\n", health.done_count));
    out.push_str(&format!("overdue_count,{}\n", health.overdue_count));
    out.push_str(&format!("open_points,{}\n", health.open_points));
    out.push_str(&format!("total_points,{}\n", health.total_points));
    out.push_str(&format!("progress,{:.3}\n", health.progress));
    out.push_str(&format!("overdue_ratio,{:.3}\n", health.overdue_ratio));
    out.push_str("\nweek,completed_points\n");
    for point in &health.points_trend {
        out.push_str(&format!("{},{}\n", point.week, point.completed_points));
    }
    out
}

fn csv_cell(value: &str) -> String {
    if value.contains([',', '"', '\n']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}
