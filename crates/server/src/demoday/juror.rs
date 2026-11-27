//! Jurors: one-time QR invites (`/j/<code>`), the shared juror QR
//! (`/jp/<code>`), the phone panel state and idempotent score ops.
//!
//! Every score the phone sends carries a client-generated op id. An op is
//! applied at most once: a retry of an applied op returns the stored result
//! and changes nothing; refused ops (scoring closed, invalid input) are kept
//! with their values in `dd_score_ops`, so nothing a juror entered is lost.

use super::hub::{Aud, Hub};
use super::repo::{self, now_ms, EventRow};
use super::{ok, set_cookie, ApiErr, ApiResult, JurorS, JUROR_COOKIE, SESSION_MS};
use app::ssr::auth::{random_token, token_hash};
use app::ssr::{cookie_from_headers, AppState};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::{Extension, Json};
use domain::demoday::api::*;
use domain::demoday::scoring::{self, Values, MIN_POINTS};
use serde::Deserialize;
use serde_json::json;
use sqlx::PgPool;

fn valid_op_id(s: &str) -> bool {
    (8..=64).contains(&s.len())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

async fn invite_row(
    pool: &PgPool,
    code: &str,
) -> ApiResult<Option<(i64, i64, i64, i64, Option<i64>, Option<i64>)>> {
    Ok(sqlx::query_as(
        "select id, juror_id, event_id, expires_at, used_at, revoked_at from dd_invites where token_hash = $1",
    )
    .bind(token_hash(code.trim()))
    .fetch_optional(pool)
    .await?)
}

fn clean_code(s: &str) -> String {
    s.trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(80)
        .collect()
}

pub async fn invite_info(
    State(st): State<AppState>,
    Path(code): Path<String>,
) -> ApiResult<Response> {
    let code = clean_code(&code);
    let row = invite_row(&st.pool, &code).await?;
    let Some((_, _, event, exp, used, revoked)) = row else {
        return Ok(ok(JoinInfo {
            valid: false,
            event_name: String::new(),
            reason: "dd.join.invalid".into(),
        }));
    };
    let ev = repo::event_by_id(&st.pool, event).await?;
    let name = ev.as_ref().map(|e| e.name.clone()).unwrap_or_default();
    let reason = if used.is_some() {
        "dd.join.used"
    } else if revoked.is_some() {
        "dd.join.revoked"
    } else if exp <= now_ms() {
        "dd.join.expired"
    } else if !ev.map(|e| e.usable()).unwrap_or(false) {
        "dd.join.closed"
    } else {
        ""
    };
    Ok(ok(JoinInfo {
        valid: reason.is_empty(),
        event_name: name,
        reason: reason.into(),
    }))
}

#[derive(Deserialize)]
pub struct RedeemIn {
    pub code: String,
    #[serde(default)]
    pub name: String,
}

fn clean_name(s: &str) -> Option<String> {
    let n: String = s
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(80)
        .collect();
    (n.chars().count() >= 2).then_some(n)
}

async fn start_session(pool: &PgPool, juror: i64) -> ApiResult<String> {
    let token = random_token(32);
    let now = now_ms();
    sqlx::query("insert into dd_juror_sessions (id, juror_id, created_at, last_seen_at) values ($1, $2, $3, $3)")
        .bind(token_hash(&token))
        .bind(juror)
        .bind(now)
        .execute(pool)
        .await?;
    Ok(token)
}

pub async fn redeem(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    Json(b): Json<RedeemIn>,
) -> ApiResult<Response> {
    let code = clean_code(&b.code);
    let name = clean_name(&b.name).ok_or_else(|| ApiErr::bad("dd.err.juror_name"))?;
    let (inv, juror, event, _, _, _) = invite_row(&st.pool, &code)
        .await?
        .ok_or_else(|| ApiErr::new(StatusCode::NOT_FOUND, "dd.join.invalid"))?;
    let ev = repo::event_by_id(&st.pool, event)
        .await?
        .filter(|e| e.usable())
        .ok_or_else(|| ApiErr::new(StatusCode::GONE, "dd.join.closed"))?;
    let now = now_ms();
    // one-time: only the first scan gets in
    let r = sqlx::query(
        "update dd_invites set used_at = $2 where id = $1 and used_at is null and revoked_at is null and expires_at > $2",
    )
    .bind(inv)
    .bind(now)
    .execute(&st.pool)
    .await?;
    if r.rows_affected() == 0 {
        return Err(ApiErr::new(StatusCode::GONE, "dd.join.used"));
    }
    sqlx::query(
        "update dd_jurors set display_name = $2, claimed_at = coalesce(claimed_at, $3) where id = $1 and active",
    )
    .bind(juror)
    .bind(&name)
    .bind(now)
    .execute(&st.pool)
    .await?;
    let token = start_session(&st.pool, juror).await?;
    hub.send(ev.id, Aud::Admin, &WsMsg::Config);
    let mut res = ok(json!({"ok": true, "juror_id": juror}));
    set_cookie(&mut res, JUROR_COOKIE, &token, SESSION_MS / 1000);
    Ok(res)
}

async fn pick_event(pool: &PgPool, code: &str) -> ApiResult<Option<EventRow>> {
    let row: Option<(i64,)> = sqlx::query_as("select id from dd_events where juror_pick_hash = $1")
        .bind(repo::juror_pick_hash(code))
        .fetch_optional(pool)
        .await?;
    match row {
        Some((id,)) => Ok(repo::event_by_id(pool, id).await?),
        None => Ok(None),
    }
}

pub async fn pick_info(
    State(st): State<AppState>,
    Path(code): Path<String>,
) -> ApiResult<Response> {
    let code = clean_code(&code).to_uppercase();
    let ev = pick_event(&st.pool, &code).await?;
    let (valid, name, reason) = match ev {
        Some(e) if e.usable() => {
            let (free,): (i64,) = sqlx::query_as(
                "select count(*) from dd_jurors where event_id = $1 and active and claimed_at is null",
            )
            .bind(e.id)
            .fetch_one(&st.pool)
            .await?;
            if free > 0 {
                (true, e.name, "")
            } else {
                (false, e.name, "dd.join.full")
            }
        }
        Some(e) => (false, e.name, "dd.join.closed"),
        None => (false, String::new(), "dd.join.invalid"),
    };
    Ok(ok(JoinInfo {
        valid,
        event_name: name,
        reason: reason.into(),
    }))
}

pub async fn pick_redeem(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    Json(b): Json<RedeemIn>,
) -> ApiResult<Response> {
    let code = clean_code(&b.code).to_uppercase();
    let name = clean_name(&b.name).ok_or_else(|| ApiErr::bad("dd.err.juror_name"))?;
    let ev = pick_event(&st.pool, &code)
        .await?
        .filter(|e| e.usable())
        .ok_or_else(|| ApiErr::new(StatusCode::NOT_FOUND, "dd.join.invalid"))?;
    let now = now_ms();
    // the next seat the coordinator created that nobody has taken (skip locked: two phones at once)
    let row: Option<(i64,)> = sqlx::query_as(
        "update dd_jurors set display_name = $2, claimed_at = $3
          where id = (select id from dd_jurors where event_id = $1 and active and claimed_at is null
                       order by id limit 1 for update skip locked)
          returning id",
    )
    .bind(ev.id)
    .bind(&name)
    .bind(now)
    .fetch_optional(&st.pool)
    .await?;
    let (juror,) = row.ok_or_else(|| ApiErr::new(StatusCode::CONFLICT, "dd.join.full"))?;
    let token = start_session(&st.pool, juror).await?;
    hub.send(ev.id, Aud::Admin, &WsMsg::Config);
    let mut res = ok(json!({"ok": true, "juror_id": juror}));
    set_cookie(&mut res, JUROR_COOKIE, &token, SESSION_MS / 1000);
    Ok(res)
}

pub async fn state(State(st): State<AppState>, j: JurorS) -> ApiResult<Response> {
    let pool = &st.pool;
    let ev = &j.ev;
    let teams: Vec<_> = repo::teams(pool, ev.id)
        .await?
        .into_iter()
        .filter(|t| t.active)
        .collect();
    let criteria = repo::criteria(pool, ev.id).await?;
    let mine = repo::scores(pool, ev.id, Some(j.juror_id)).await?;
    let materials = if ev.jurors_see_materials {
        let mut v = Vec::new();
        for t in &teams {
            let p = repo::active_presentation(pool, t.id).await?;
            v.push(JurorMaterial {
                team_id: t.id,
                pres_url: p
                    .filter(|f| f.viewable().is_some())
                    .map(|f| repo::pres_url(&ev.org_slug, f.id)),
                site_url: t.site_url.clone(),
            });
        }
        Some(v)
    } else {
        None
    };
    // privacy: only this juror's own rows; no results, no other jurors
    Ok(ok(JurorState {
        me_id: j.juror_id,
        me_name: j.name.clone(),
        locked: ev.locked,
        show_total: ev.show_juror_total,
        stage: repo::stage(pool, ev).await?,
        teams: teams.iter().map(|t| t.public()).collect(),
        include_entry: ev.include_entry,
        entry_max: ev.entry_max,
        feedback_tags: ev.tags(),
        my_scores: mine
            .into_iter()
            .map(|s| MyScore {
                team_id: s.team_id,
                total: if ev.show_juror_total {
                    scoring::juror_total(&s.values, &criteria)
                } else {
                    None
                },
                values: s.values,
                note: s.note,
                tags: s.tags,
                updated_at: s.updated_at,
            })
            .collect(),
        criteria,
        materials,
        slug: ev.org_slug.clone(),
    }))
}

/// One score op in its own transaction: the score, its history row and the op
/// record are all there or none is. Returns the result and whether it changed anything.
pub async fn apply_score(
    pool: &PgPool,
    ev: &EventRow,
    juror_id: i64,
    juror_name: &str,
    b: &ScoreSubmit,
) -> ApiResult<(ScoreResult, bool)> {
    let op = b
        .op_id
        .as_deref()
        .filter(|s| valid_op_id(s))
        .map(|s| s.to_string());
    // read before the transaction: a transaction holds a pool connection
    let team = repo::team(pool, ev.id, b.team_id).await?;
    let criteria = repo::criteria(pool, ev.id).await?;
    let mut tx = pool.begin().await?;
    // one juror's ops are serialised (a retry racing its original)
    sqlx::query("select pg_advisory_xact_lock(7701, ($1 % 2000000000)::int)")
        .bind(juror_id)
        .execute(&mut *tx)
        .await?;
    if let Some(op) = &op {
        let prev: Option<(String, Option<serde_json::Value>)> = sqlx::query_as(
            "select status, result from dd_score_ops where juror_id = $1 and op_id = $2",
        )
        .bind(juror_id)
        .bind(op)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some((status, Some(result))) = prev {
            if status == "applied" {
                if let Ok(mut r) = serde_json::from_value::<ScoreResult>(result) {
                    tx.commit().await?;
                    r.duplicate = true;
                    r.op_id = Some(op.clone());
                    return Ok((r, false));
                }
            }
        }
    }
    let note: String = b.note.trim().to_string();
    let (locked,): (bool,) = sqlx::query_as("select locked from dd_events where id = $1")
        .bind(ev.id)
        .fetch_one(&mut *tx)
        .await?;
    let check: Result<(), ApiErr> = (|| {
        if locked {
            return Err(ApiErr::new(StatusCode::LOCKED, "dd.err.locked"));
        }
        match &team {
            Some(t) if t.active => {}
            _ => return Err(ApiErr::new(StatusCode::NOT_FOUND, "dd.err.team")),
        }
        if note.chars().count() > 2000
            || b.tags.len() > 30
            || b.tags.iter().any(|t| t.chars().count() > 80)
        {
            return Err(ApiErr::bad("dd.err.values"));
        }
        if b.values
            .values()
            .any(|v| !v.is_finite() || v.fract() != 0.0 || *v < MIN_POINTS as f64 || *v > 100.0)
        {
            return Err(ApiErr::bad("dd.err.values"));
        }
        for c in &criteria {
            match b.values.get(&c.key) {
                None => {
                    return Err(ApiErr::msg(
                        StatusCode::BAD_REQUEST,
                        "dd.err.missing",
                        c.name.clone(),
                    ))
                }
                Some(v) if *v > c.max_score as f64 => {
                    return Err(ApiErr::msg(
                        StatusCode::BAD_REQUEST,
                        "dd.err.range",
                        format!("{} (1..{})", c.name, c.max_score),
                    ))
                }
                _ => {}
            }
        }
        Ok(())
    })();
    if let Err(e) = check {
        if let Some(op) = &op {
            sqlx::query(
                "insert into dd_score_ops (org_id, event_id, juror_id, op_id, team_id, status, http_status, error, vals, note, tags, client_at, created_at, updated_at)
                 values ($1, $2, $3, $4, $5, 'rejected', $6, $7, $8, $9, $10, $11, $12, $12)
                 on conflict (juror_id, op_id) do update set status = excluded.status, http_status = excluded.http_status,
                    error = excluded.error, tries = dd_score_ops.tries + 1, updated_at = excluded.updated_at
                  where dd_score_ops.status <> 'applied'",
            )
            .bind(ev.org_id)
            .bind(ev.id)
            .bind(juror_id)
            .bind(op)
            .bind(b.team_id)
            .bind(e.0.as_u16() as i32)
            .bind(&e.1)
            .bind(repo::values_json(&b.values))
            .bind(note.chars().take(2000).collect::<String>())
            .bind(json!(b.tags))
            .bind(b.client_at)
            .bind(now_ms())
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
        }
        return Err(e);
    }
    let team = team.ok_or_else(ApiErr::not_found)?;
    let values: Values = criteria
        .iter()
        .map(|c| (c.key.clone(), b.values[&c.key]))
        .collect();
    let feedback = ev.tags();
    let tags: Vec<String> = feedback
        .into_iter()
        .filter(|t| b.tags.contains(t))
        .collect();
    let total = scoring::juror_total(&values, &criteria);
    let now = now_ms();
    let (created,): (bool,) = sqlx::query_as(
        "insert into dd_scores (org_id, event_id, juror_id, team_id, vals, total, note, tags, created_at, updated_at)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $9)
         on conflict (juror_id, team_id) do update set vals = excluded.vals, total = excluded.total,
            note = excluded.note, tags = excluded.tags, updated_at = excluded.updated_at
         returning (xmax = 0)",
    )
    .bind(ev.org_id)
    .bind(ev.id)
    .bind(juror_id)
    .bind(team.id)
    .bind(repo::values_json(&values))
    .bind(total)
    .bind(&note)
    .bind(json!(tags))
    .bind(now)
    .fetch_one(&mut *tx)
    .await?;
    let snap: Vec<serde_json::Value> = criteria
        .iter()
        .map(|c| json!({"key": c.key, "name": c.name, "max": c.max_score, "v": values[&c.key] as i64}))
        .collect();
    sqlx::query(
        "insert into dd_score_history (org_id, event_id, kind, juror_id, juror_name, team_id, team_name, vals, total, note, tags, actor_name, created_at)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $5, $12)",
    )
    .bind(ev.org_id)
    .bind(ev.id)
    .bind(if created { "submit" } else { "update" })
    .bind(juror_id)
    .bind(juror_name)
    .bind(team.id)
    .bind(&team.name)
    .bind(json!(snap))
    .bind(total)
    .bind(&note)
    .bind(json!(tags))
    .bind(now)
    .execute(&mut *tx)
    .await?;
    let result = ScoreResult {
        team_id: team.id,
        values: values.clone(),
        note: note.clone(),
        tags: tags.clone(),
        updated_at: now,
        total: if ev.show_juror_total { total } else { None },
        op_id: op.clone(),
        duplicate: false,
    };
    if let Some(op) = &op {
        sqlx::query(
            "insert into dd_score_ops (org_id, event_id, juror_id, op_id, team_id, status, http_status, vals, note, tags, result, client_at, created_at, updated_at)
             values ($1, $2, $3, $4, $5, 'applied', 200, $6, $7, $8, $9, $10, $11, $11)
             on conflict (juror_id, op_id) do update set status = 'applied', http_status = 200, error = '',
                result = excluded.result, tries = dd_score_ops.tries + 1, updated_at = excluded.updated_at
              where dd_score_ops.status <> 'applied'",
        )
        .bind(ev.org_id)
        .bind(ev.id)
        .bind(juror_id)
        .bind(op)
        .bind(team.id)
        .bind(repo::values_json(&values))
        .bind(&note)
        .bind(json!(tags))
        .bind(serde_json::to_value(&result).unwrap_or_default())
        .bind(b.client_at)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok((result, true))
}

pub async fn score(
    State(st): State<AppState>,
    Extension(hub): Extension<Hub>,
    j: JurorS,
    Json(b): Json<ScoreSubmit>,
) -> ApiResult<Response> {
    let (r, changed) = apply_score(&st.pool, &j.ev, j.juror_id, &j.name, &b).await?;
    if changed {
        hub.set_progress(j.ev.id, r.team_id, j.juror_id, 0);
        hub.send(j.ev.id, Aud::Admin, &WsMsg::Results);
    }
    Ok(ok(r))
}

pub async fn logout(State(st): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    if let Some(tok) = cookie_from_headers(&headers, JUROR_COOKIE) {
        sqlx::query("delete from dd_juror_sessions where id = $1")
            .bind(token_hash(&tok))
            .execute(&st.pool)
            .await?;
    }
    let mut res = ok(json!({"ok": true}));
    set_cookie(&mut res, JUROR_COOKIE, "", 0);
    Ok(res)
}

#[cfg(test)]
mod tests {
    #[test]
    fn op_ids() {
        assert!(super::valid_op_id("abcDEF12-_"));
        assert!(!super::valid_op_id("short"));
        assert!(!super::valid_op_id("has space 123"));
        assert_eq!(
            super::clean_name(" Əli Məmmədov ").as_deref(),
            Some("Əli Məmmədov")
        );
        assert_eq!(super::clean_name("A"), None);
    }
}
