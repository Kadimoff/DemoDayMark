//! F2 DemoDay (branch f2-demoday): the DemoDay result as a programme ranking
//! component. Teams of the programme that pitched in its DemoDay (linked by
//! `dd_teams.team_id`) get `final / max_total` (0..1); the programme weights
//! decide how much it counts (`weights.demoday`, 0 by default).

use crate::ssr::AppResult;
use domain::demoday::scoring::{self, Criterion, ResultsInput, ScoreJuror, ScoreRow, ScoreTeam};
use sqlx::PgPool;
use std::collections::HashMap;

/// id, F1 team id, name, project, order, active, entry score
type TeamDbRow = (i64, Option<i64>, String, String, i32, bool, Option<f64>);

/// F1 team id -> DemoDay final score as a share of the maximum.
pub async fn scores(pool: &PgPool, program_id: i64) -> AppResult<HashMap<i64, f64>> {
    let ev: Option<(i64, i32, bool, f64)> = sqlx::query_as(
        "select id, min_jurors_for_rank, include_entry, entry_max from dd_events where program_id = $1",
    )
    .bind(program_id)
    .fetch_optional(pool)
    .await?;
    let Some((event, min_j, include_entry, entry_max)) = ev else {
        return Ok(HashMap::new());
    };
    let teams: Vec<TeamDbRow> = sqlx::query_as(
        "select id, team_id, name, project, order_index, active, entry_score from dd_teams where event_id = $1",
    )
    .bind(event)
    .fetch_all(pool)
    .await?;
    if teams.iter().all(|t| t.1.is_none()) {
        return Ok(HashMap::new());
    }
    let jurors: Vec<(i64, String, bool)> =
        sqlx::query_as("select id, display_name, active from dd_jurors where event_id = $1")
            .bind(event)
            .fetch_all(pool)
            .await?;
    let crit: Vec<(i64, String, String, String, i32, i32)> = sqlx::query_as(
        "select id, key, name, description, max_score, order_index from dd_criteria where event_id = $1 order by order_index, id",
    )
    .bind(event)
    .fetch_all(pool)
    .await?;
    let rows: Vec<(i64, i64, serde_json::Value)> =
        sqlx::query_as("select juror_id, team_id, vals from dd_scores where event_id = $1")
            .bind(event)
            .fetch_all(pool)
            .await?;
    let st: Vec<ScoreTeam> = teams
        .iter()
        .map(|t| ScoreTeam {
            id: t.0,
            name: t.2.clone(),
            project: t.3.clone(),
            order_index: t.4 as i64,
            active: t.5,
            entry_score: t.6,
        })
        .collect();
    let sj: Vec<ScoreJuror> = jurors
        .iter()
        .map(|j| ScoreJuror {
            id: j.0,
            name: j.1.clone(),
            active: j.2,
        })
        .collect();
    let criteria: Vec<Criterion> = crit
        .iter()
        .map(|c| Criterion {
            id: c.0,
            key: c.1.clone(),
            name: c.2.clone(),
            description: c.3.clone(),
            max_score: c.4 as i64,
            order_index: c.5 as i64,
        })
        .collect();
    let scores: Vec<ScoreRow> = rows
        .iter()
        .map(|(j, t, v)| ScoreRow {
            juror_id: *j,
            team_id: *t,
            values: v
                .as_object()
                .map(|o| {
                    o.iter()
                        .map(|(k, x)| (k.clone(), x.as_f64().unwrap_or(f64::NAN)))
                        .collect()
                })
                .unwrap_or_default(),
        })
        .collect();
    let r = scoring::compute_results(&ResultsInput {
        teams: &st,
        jurors: &sj,
        criteria: &criteria,
        scores: &scores,
        min_jurors_for_rank: min_j.max(0) as u32,
        include_entry,
        entry_max,
    });
    let link: HashMap<i64, i64> = teams
        .iter()
        .filter_map(|t| t.1.map(|f1| (t.0, f1)))
        .collect();
    let mut out = HashMap::new();
    if r.max_total <= 0.0 {
        return Ok(out);
    }
    for t in &r.ranking {
        if let (Some(f1), Some(score), Some(_)) = (link.get(&t.team_id), t.score, t.rank) {
            out.insert(*f1, (score / r.max_total).clamp(0.0, 1.0));
        }
    }
    Ok(out)
}
