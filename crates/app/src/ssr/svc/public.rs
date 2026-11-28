//! Public endpoints without a session: the programme leaderboard (only when
//! the coordinator switched it on) and the contact request form of the landing.

use super::facts::Facts;
use super::{fmt_ts, required};
use crate::ssr::{AppError, AppResult, AuthCtx};
use crate::types::{ContactRequestDto, PublicRanking, PublicRow};
use chrono::{DateTime, Utc};
use sqlx::PgPool;

/// Leaderboard of a programme, by organisation slug and programme id.
/// Unknown, inactive or private programmes all answer `NotFound`.
pub async fn ranking(pool: &PgPool, slug: &str, program_id: i64) -> AppResult<PublicRanking> {
    let row: Option<(String, String)> = sqlx::query_as(
        "select o.name, p.name from programs p join orgs o on o.id = p.org_id
          where p.id = $1 and o.slug = $2 and o.active and p.public_leaderboard",
    )
    .bind(program_id)
    .bind(slug.trim().to_lowercase())
    .fetch_optional(pool)
    .await?;
    let (org_name, program_name) = row.ok_or(AppError::NotFound)?;
    let f = Facts::load(pool, program_id).await?;
    let row = |place: usize, name: String, team: Option<String>, b: &domain::ranking::Breakdown| {
        PublicRow {
            place,
            name,
            team,
            score: b.score,
            xp_pts: b.xp_pts,
            quality_pts: b.quality_pts,
            on_time_pts: b.on_time_pts,
        }
    };
    Ok(PublicRanking {
        org_name,
        program_name,
        weights: f.weights.normalized(),
        people: f
            .rank_people()
            .into_iter()
            .map(|r| {
                row(
                    r.place,
                    r.name.clone(),
                    f.user_team_name(r.key),
                    &r.breakdown,
                )
            })
            .collect(),
        teams: f
            .rank_teams()
            .into_iter()
            .map(|r| row(r.place, r.name.clone(), None, &r.breakdown))
            .collect(),
    })
}

fn clip(s: &str, n: usize) -> String {
    s.trim().chars().take(n).collect()
}

/// Store a request from the landing form. `website` is a honeypot field that
/// people never fill; when it has a value the request is silently dropped.
#[allow(clippy::too_many_arguments)]
pub async fn create_request(
    pool: &PgPool,
    name: &str,
    org_name: &str,
    email: &str,
    phone: &str,
    kind: &str,
    message: &str,
    lang: &str,
    website: &str,
) -> AppResult<()> {
    if !website.trim().is_empty() {
        return Ok(());
    }
    let name = required(name, "err.name_required")?;
    let email = clip(email, 200);
    let phone = clip(phone, 60);
    if email.is_empty() && phone.is_empty() {
        return Err(AppError::Bad("err.contact_required"));
    }
    if !email.is_empty() && (!email.contains('@') || email.contains(char::is_whitespace)) {
        return Err(AppError::Bad("err.bad_email"));
    }
    let kind = match kind {
        "incubation" | "acceleration" | "hackathon" | "practicum" | "bootcamp" | "other" => kind,
        _ => "other",
    };
    // a soft flood guard: at most 30 requests per hour platform-wide
    let (recent,): (i64,) = sqlx::query_as(
        "select count(*) from contact_requests where created_at > now() - interval '1 hour'",
    )
    .fetch_one(pool)
    .await?;
    if recent >= 30 {
        return Err(AppError::Bad("err.try_later"));
    }
    sqlx::query(
        "insert into contact_requests (name, org_name, email, phone, kind, message, lang)
         values ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(clip(&name, 200))
    .bind(clip(org_name, 200))
    .bind(email)
    .bind(phone)
    .bind(kind)
    .bind(clip(message, 4000))
    .bind(if lang == "en" { "en" } else { "az" })
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn requests(pool: &PgPool, ctx: &AuthCtx) -> AppResult<Vec<ContactRequestDto>> {
    ctx.require_root()?;
    let rows: Vec<(i64, String, String, String, String, String, String, String, DateTime<Utc>, bool)> =
        sqlx::query_as(
            "select id, name, org_name, email, phone, kind, message, lang, created_at, handled_at is not null
               from contact_requests order by (handled_at is null) desc, created_at desc limit 200",
        )
        .fetch_all(pool)
        .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, name, org_name, email, phone, kind, message, lang, at, handled)| {
                ContactRequestDto {
                    id,
                    name,
                    org_name,
                    email,
                    phone,
                    kind,
                    message,
                    lang,
                    at: fmt_ts(at),
                    handled,
                }
            },
        )
        .collect())
}

pub async fn set_request_handled(
    pool: &PgPool,
    ctx: &AuthCtx,
    id: i64,
    handled: bool,
) -> AppResult<()> {
    ctx.require_root()?;
    let r = sqlx::query(
        "update contact_requests set handled_at = case when $2 then now() else null end,
                handled_by = case when $2 then $3 else null end where id = $1",
    )
    .bind(id)
    .bind(handled)
    .bind(ctx.user_id)
    .execute(pool)
    .await?;
    if r.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}
