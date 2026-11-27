//! Server functions (thin wrappers around `ssr::svc`). Every call resolves the
//! session context on the server; nothing here trusts the client.

#![allow(clippy::too_many_arguments)]

use crate::types::*;
use leptos::prelude::*;
use leptos::server_fn::codec::Json;

#[cfg(feature = "ssr")]
use crate::ssr::{auth::AuthCtx, sfe, svc, AppError};

#[cfg(feature = "ssr")]
fn pc() -> Result<(sqlx::PgPool, AuthCtx), ServerFnError> {
    Ok((crate::ssr::pool()?, crate::ssr::auth()?))
}

#[cfg(feature = "ssr")]
fn opt_id(s: &Option<String>) -> Option<i64> {
    s.as_deref().and_then(|v| v.trim().parse::<i64>().ok())
}

// ---------- account ----------

#[server(prefix = "/api", endpoint = "me")]
pub async fn get_me() -> Result<Option<Me>, ServerFnError> {
    let Some(ctx) = crate::ssr::auth_opt() else {
        return Ok(None);
    };
    let pool = crate::ssr::pool()?;
    svc::account::me(&pool, &ctx).await.map(Some).map_err(sfe)
}

/// Returns the path to open after login.
#[server(prefix = "/api", endpoint = "login")]
pub async fn login(username: String, password: String) -> Result<String, ServerFnError> {
    use crate::ssr::auth::session_cookie;
    let pool = crate::ssr::pool()?;
    let (token, path) = svc::account::login(&pool, &username, &password)
        .await
        .map_err(sfe)?;
    crate::ssr::set_cookie(session_cookie(&token, crate::ssr::cookie_secure()));
    Ok(path)
}

#[server(prefix = "/api", endpoint = "invite_info")]
pub async fn get_invite(code: String) -> Result<InviteInfo, ServerFnError> {
    let pool = crate::ssr::pool()?;
    svc::account::invite_info(&pool, &code).await.map_err(sfe)
}

#[server(prefix = "/api", endpoint = "join")]
pub async fn join(
    code: String,
    full_name: String,
    username: String,
    password: String,
) -> Result<String, ServerFnError> {
    use crate::ssr::auth::session_cookie;
    let pool = crate::ssr::pool()?;
    let (token, path) = svc::account::join(&pool, &code, &full_name, &username, &password)
        .await
        .map_err(sfe)?;
    crate::ssr::set_cookie(session_cookie(&token, crate::ssr::cookie_secure()));
    Ok(path)
}

#[server(prefix = "/api", endpoint = "change_password")]
pub async fn change_password(current: String, new_password: String) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::account::change_password(&pool, &ctx, &current, &new_password)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "set_prefs")]
pub async fn set_prefs(lang: String, theme: String) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::account::set_prefs(&pool, &ctx, &lang, &theme)
        .await
        .map_err(sfe)?;
    let l = if lang == "en" { "en" } else { "az" };
    crate::ssr::set_cookie(format!("lang={l}; Path=/; SameSite=Lax; Max-Age=31536000"));
    Ok(())
}

/// Language for visitors without an account (cookie only).
#[server(prefix = "/api", endpoint = "set_lang")]
pub async fn set_lang(lang: String) -> Result<(), ServerFnError> {
    let l = if lang == "en" { "en" } else { "az" };
    crate::ssr::set_cookie(format!("lang={l}; Path=/; SameSite=Lax; Max-Age=31536000"));
    if let (Some(ctx), Ok(pool)) = (crate::ssr::auth_opt(), crate::ssr::pool()) {
        let theme = ctx.theme.clone();
        svc::account::set_prefs(&pool, &ctx, l, &theme)
            .await
            .map_err(sfe)?;
    }
    Ok(())
}

#[server(prefix = "/api", endpoint = "switch_program")]
pub async fn switch_program(program_id: i64) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::account::switch_program(&pool, &ctx, program_id)
        .await
        .map_err(sfe)
}

// ---------- participant ----------

#[server(prefix = "/api", endpoint = "home")]
pub async fn get_home() -> Result<HomeData, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::learn::home(&pool, &ctx).await.map_err(sfe)
}

#[server(prefix = "/api", endpoint = "map")]
pub async fn get_map() -> Result<MapData, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::learn::map_data(&pool, &ctx).await.map_err(sfe)
}

#[server(prefix = "/api", endpoint = "module")]
pub async fn get_module(id: i64) -> Result<ModulePage, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::learn::module_page(&pool, &ctx, id).await.map_err(sfe)
}

#[server(prefix = "/api", endpoint = "mark_item")]
pub async fn mark_item(item_id: i64, marked: bool) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::learn::mark_item(&pool, &ctx, item_id, marked)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "complete_module")]
pub async fn complete_module(module_id: i64) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::learn::complete_module(&pool, &ctx, module_id)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "submit_quiz", input = Json)]
pub async fn submit_quiz(
    module_id: i64,
    answers: Vec<Option<usize>>,
) -> Result<f64, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::learn::submit_quiz(&pool, &ctx, module_id, answers)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "submit_practical")]
pub async fn submit_practical(
    module_id: i64,
    text: String,
    url: Option<String>,
) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::learn::submit_practical(&pool, &ctx, module_id, text, url)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "ranking")]
pub async fn get_ranking() -> Result<RankingData, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::learn::ranking(&pool, &ctx).await.map_err(sfe)
}

#[server(prefix = "/api", endpoint = "profile")]
pub async fn get_profile(user_id: Option<i64>) -> Result<ProfileData, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::learn::profile(&pool, &ctx, user_id).await.map_err(sfe)
}

#[server(prefix = "/api", endpoint = "team")]
pub async fn get_team(team_id: Option<i64>) -> Result<TeamPage, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::learn::team_page(&pool, &ctx, team_id)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "approve_gate")]
pub async fn approve_gate(milestone_id: i64, team_id: i64) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::learn::approve_gate(&pool, &ctx, milestone_id, team_id)
        .await
        .map_err(sfe)
}

// ---------- tasks ----------

#[server(prefix = "/api", endpoint = "tasks")]
pub async fn get_my_tasks() -> Result<Vec<TaskRow>, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::tasks::my_tasks(&pool, &ctx).await.map_err(sfe)
}

#[server(prefix = "/api", endpoint = "task")]
pub async fn get_task(id: i64) -> Result<TaskPage, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::tasks::task_page(&pool, &ctx, id).await.map_err(sfe)
}

#[server(prefix = "/api", endpoint = "start_task")]
pub async fn start_task(task_id: i64) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::tasks::start_task(&pool, &ctx, task_id)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "submit_task")]
pub async fn submit_task(
    task_id: i64,
    link: Option<String>,
    body: Option<String>,
) -> Result<i64, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::tasks::create_submission(&pool, &ctx, task_id, link, body, None)
        .await
        .map_err(sfe)
}

// ---------- review ----------

#[server(prefix = "/api", endpoint = "review_queue")]
pub async fn get_review_queue() -> Result<ReviewQueue, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::review::review_queue(&pool, &ctx).await.map_err(sfe)
}

#[server(prefix = "/api", endpoint = "review")]
pub async fn get_review(submission_id: i64) -> Result<ReviewPage, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::review::review_page(&pool, &ctx, submission_id)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "submit_review", input = Json)]
pub async fn submit_review(
    submission_id: i64,
    scores: Vec<ScoreInput>,
    comment: String,
    accept: bool,
) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::review::submit_review(&pool, &ctx, submission_id, scores, comment, accept)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "verify_practical")]
pub async fn verify_practical(
    user_id: i64,
    module_id: i64,
    approve: bool,
) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::review::verify_practical(&pool, &ctx, user_id, module_id, approve)
        .await
        .map_err(sfe)
}

// ---------- coordinator ----------

#[server(prefix = "/api", endpoint = "dashboard")]
pub async fn get_dashboard() -> Result<Dashboard, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::dashboard(&pool, &ctx).await.map_err(sfe)
}

#[server(prefix = "/api", endpoint = "programs")]
pub async fn get_programs() -> Result<ProgramsData, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::programs(&pool, &ctx).await.map_err(sfe)
}

#[server(prefix = "/api", endpoint = "create_program")]
pub async fn create_program(
    name: String,
    kind: String,
    starts_on: String,
    ends_on: String,
) -> Result<i64, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::create_program(&pool, &ctx, &name, &kind, &starts_on, &ends_on)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "set_program_status")]
pub async fn set_program_status(program_id: i64, archived: bool) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::set_program_status(&pool, &ctx, program_id, archived)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "set_weights")]
pub async fn set_weights(
    module_xp: f64,
    task_quality: f64,
    on_time: f64,
    demoday: f64,
) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::set_weights(
        &pool,
        &ctx,
        Weights {
            module_xp,
            task_quality,
            on_time,
            demoday,
        },
    )
    .await
    .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "map_admin")]
pub async fn get_map_admin() -> Result<MapAdmin, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::map_admin(&pool, &ctx).await.map_err(sfe)
}

#[server(prefix = "/api", endpoint = "add_track")]
pub async fn add_track(name: String) -> Result<i64, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::add_track(&pool, &ctx, &name).await.map_err(sfe)
}

#[allow(clippy::too_many_arguments)]
#[server(prefix = "/api", endpoint = "save_module")]
pub async fn save_module(
    module_id: Option<String>,
    track_id: i64,
    title: String,
    summary: String,
    xp: i32,
    x: i32,
    y: i32,
    check_kind: String,
) -> Result<i64, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::save_module(
        &pool,
        &ctx,
        opt_id(&module_id),
        track_id,
        &title,
        &summary,
        xp,
        x,
        y,
        &check_kind,
    )
    .await
    .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "add_prereq")]
pub async fn add_prereq(module_id: i64, prereq_id: i64) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::add_prereq(&pool, &ctx, module_id, prereq_id)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "remove_prereq")]
pub async fn remove_prereq(module_id: i64, prereq_id: i64) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::remove_prereq(&pool, &ctx, module_id, prereq_id)
        .await
        .map_err(sfe)
}

#[allow(clippy::too_many_arguments)]
#[server(prefix = "/api", endpoint = "add_item")]
pub async fn add_item(
    module_id: i64,
    kind: String,
    title: String,
    body: Option<String>,
    url: Option<String>,
    options: Option<String>,
    answer: Option<String>,
) -> Result<i64, ServerFnError> {
    let (pool, ctx) = pc()?;
    let answer = answer
        .as_deref()
        .and_then(|a| a.trim().parse::<usize>().ok());
    svc::admin::add_item(
        &pool,
        &ctx,
        module_id,
        &kind,
        &title,
        body.as_deref().unwrap_or(""),
        url,
        options.as_deref().unwrap_or(""),
        answer,
    )
    .await
    .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "remove_item")]
pub async fn remove_item(item_id: i64) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::remove_item(&pool, &ctx, item_id)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "set_skill_weight")]
pub async fn set_skill_weight(
    module_id: i64,
    skill_id: i64,
    weight: String,
) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    let w: f64 = weight
        .replace(',', ".")
        .trim()
        .parse()
        .map_err(|_| sfe(AppError::Bad("err.bad_number")))?;
    svc::admin::set_skill_weight(&pool, &ctx, module_id, skill_id, w)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "tasks_admin")]
pub async fn get_tasks_admin() -> Result<TasksAdmin, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::tasks_admin(&pool, &ctx).await.map_err(sfe)
}

#[server(prefix = "/api", endpoint = "create_rubric")]
pub async fn create_rubric(name: String, criteria: String) -> Result<i64, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::create_rubric(&pool, &ctx, &name, &criteria)
        .await
        .map_err(sfe)
}

#[allow(clippy::too_many_arguments)]
#[server(prefix = "/api", endpoint = "create_task")]
pub async fn create_task(
    title: String,
    description: String,
    assignee: String,
    due: String,
    weight: String,
    rubric_id: Option<String>,
    submission_kind: String,
) -> Result<i64, ServerFnError> {
    let (pool, ctx) = pc()?;
    let w: f64 = weight
        .replace(',', ".")
        .trim()
        .parse()
        .map_err(|_| sfe(AppError::Bad("err.bad_number")))?;
    svc::admin::create_task(
        &pool,
        &ctx,
        &title,
        &description,
        &assignee,
        &due,
        w,
        opt_id(&rubric_id),
        &submission_kind,
    )
    .await
    .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "people")]
pub async fn get_people() -> Result<PeopleAdmin, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::people(&pool, &ctx).await.map_err(sfe)
}

#[server(prefix = "/api", endpoint = "create_team")]
pub async fn create_team(name: String) -> Result<i64, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::create_team(&pool, &ctx, &name)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "set_member_team")]
pub async fn set_member_team(user_id: i64, team_id: Option<String>) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::set_member_team(&pool, &ctx, user_id, opt_id(&team_id))
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "assign_mentor")]
pub async fn assign_mentor(
    mentor_id: i64,
    team_id: i64,
    assign: bool,
) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::assign_mentor(&pool, &ctx, mentor_id, team_id, assign)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "create_invite")]
pub async fn create_invite(
    role: String,
    team_id: Option<String>,
    max_uses: Option<String>,
) -> Result<String, ServerFnError> {
    let (pool, ctx) = pc()?;
    let max = max_uses
        .as_deref()
        .and_then(|m| m.trim().parse::<i32>().ok())
        .unwrap_or(50);
    svc::admin::create_invite(&pool, &ctx, &role, opt_id(&team_id), max)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "create_milestone")]
pub async fn create_milestone(
    title: String,
    modules: Option<String>,
    tasks: Option<String>,
) -> Result<i64, ServerFnError> {
    let (pool, ctx) = pc()?;
    let ids = |s: Option<String>| -> Vec<i64> {
        s.unwrap_or_default()
            .split([',', ' '])
            .filter_map(|x| x.trim().parse().ok())
            .collect()
    };
    svc::admin::create_milestone(&pool, &ctx, &title, &ids(modules), &ids(tasks))
        .await
        .map_err(sfe)
}

// ---------- root ----------

#[server(prefix = "/api", endpoint = "root_orgs")]
pub async fn get_root() -> Result<Vec<OrgRow>, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::account::root_orgs(&pool, &ctx).await.map_err(sfe)
}

#[server(prefix = "/api", endpoint = "root_create_org")]
pub async fn root_create_org(
    name: String,
    slug: String,
    coord_name: String,
    coord_username: String,
    coord_password: String,
) -> Result<i64, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::account::root_create_org(
        &pool,
        &ctx,
        &name,
        &slug,
        &coord_name,
        &coord_username,
        &coord_password,
    )
    .await
    .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "root_set_org_active")]
pub async fn root_set_org_active(org_id: i64, active: bool) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::account::root_set_org_active(&pool, &ctx, org_id, active)
        .await
        .map_err(sfe)
}

// ---------- F2: notifications ----------

#[server(prefix = "/api", endpoint = "notifications")]
pub async fn get_notifications() -> Result<Vec<NotificationDto>, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::notify::list(&pool, &ctx).await.map_err(sfe)
}

#[server(prefix = "/api", endpoint = "mark_read")]
pub async fn mark_read(id: Option<i64>) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::notify::mark_read(&pool, &ctx, id).await.map_err(sfe)
}

// ---------- F2: public ----------

#[server(prefix = "/api", endpoint = "public_ranking")]
pub async fn get_public_ranking(
    slug: String,
    program_id: i64,
) -> Result<PublicRanking, ServerFnError> {
    let pool = crate::ssr::pool()?;
    svc::public::ranking(&pool, &slug, program_id)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "contact_request")]
pub async fn send_request(
    name: String,
    org_name: String,
    email: String,
    phone: String,
    kind: String,
    message: String,
    lang: String,
    website: Option<String>,
) -> Result<(), ServerFnError> {
    let pool = crate::ssr::pool()?;
    svc::public::create_request(
        &pool,
        &name,
        &org_name,
        &email,
        &phone,
        &kind,
        &message,
        &lang,
        website.as_deref().unwrap_or(""),
    )
    .await
    .map_err(sfe)
}

// ---------- F2: root ----------

#[server(prefix = "/api", endpoint = "root_data")]
pub async fn get_root_data() -> Result<RootData, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::account::root_data(&pool, &ctx).await.map_err(sfe)
}

#[server(prefix = "/api", endpoint = "root_request_handled")]
pub async fn root_request_handled(id: i64, handled: bool) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::public::set_request_handled(&pool, &ctx, id, handled)
        .await
        .map_err(sfe)
}

// ---------- F2: coordinator editing ----------

#[server(prefix = "/api", endpoint = "update_program")]
pub async fn update_program(
    program_id: i64,
    name: String,
    kind: String,
    starts_on: String,
    ends_on: String,
    public_leaderboard: Option<String>,
) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::update_program(
        &pool,
        &ctx,
        program_id,
        &name,
        &kind,
        &starts_on,
        &ends_on,
        public_leaderboard.is_some(),
    )
    .await
    .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "rename_track")]
pub async fn rename_track(track_id: i64, name: String) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::rename_track(&pool, &ctx, track_id, &name)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "delete_track")]
pub async fn delete_track(track_id: i64) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::delete_track(&pool, &ctx, track_id)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "move_track")]
pub async fn move_track(track_id: i64, up: bool) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::move_track(&pool, &ctx, track_id, up)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "delete_module")]
pub async fn delete_module(module_id: i64) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::delete_module(&pool, &ctx, module_id)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "move_module")]
pub async fn move_module(
    module_id: i64,
    track_id: i64,
    x: i32,
    y: i32,
) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::move_module(&pool, &ctx, module_id, track_id, x, y)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "update_item")]
pub async fn update_item(
    item_id: i64,
    title: String,
    body: Option<String>,
    url: Option<String>,
) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::update_item(
        &pool,
        &ctx,
        item_id,
        &title,
        body.as_deref().unwrap_or(""),
        url,
    )
    .await
    .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "move_item")]
pub async fn move_item(item_id: i64, up: bool) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::move_item(&pool, &ctx, item_id, up)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "save_quiz_item", input = Json)]
pub async fn save_quiz_item(
    module_id: i64,
    item_id: Option<i64>,
    question: String,
    options: Vec<String>,
    answer: usize,
) -> Result<i64, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::save_quiz_item(&pool, &ctx, module_id, item_id, &question, options, answer)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "save_rubric", input = Json)]
pub async fn save_rubric(
    rubric_id: Option<i64>,
    name: String,
    criteria: Vec<CriterionInput>,
) -> Result<i64, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::save_rubric(&pool, &ctx, rubric_id, &name, criteria)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "delete_rubric")]
pub async fn delete_rubric(rubric_id: i64) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::delete_rubric(&pool, &ctx, rubric_id)
        .await
        .map_err(sfe)
}

#[allow(clippy::too_many_arguments)]
#[server(prefix = "/api", endpoint = "update_task")]
pub async fn update_task(
    task_id: i64,
    title: String,
    description: String,
    assignee: String,
    due: String,
    weight: String,
    rubric_id: Option<String>,
    submission_kind: String,
) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    let w: f64 = weight
        .replace(',', ".")
        .trim()
        .parse()
        .map_err(|_| sfe(AppError::Bad("err.bad_number")))?;
    svc::admin::update_task(
        &pool,
        &ctx,
        task_id,
        &title,
        &description,
        &assignee,
        &due,
        w,
        opt_id(&rubric_id),
        &submission_kind,
    )
    .await
    .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "delete_task")]
pub async fn delete_task(task_id: i64) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::delete_task(&pool, &ctx, task_id)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "rename_team")]
pub async fn rename_team(team_id: i64, name: String) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::rename_team(&pool, &ctx, team_id, &name)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "delete_team")]
pub async fn delete_team(team_id: i64) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::delete_team(&pool, &ctx, team_id)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "delete_invite")]
pub async fn delete_invite(invite_id: i64) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::delete_invite(&pool, &ctx, invite_id)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "save_milestone", input = Json)]
pub async fn save_milestone(
    milestone_id: Option<i64>,
    title: String,
    modules: Vec<i64>,
    tasks: Vec<i64>,
) -> Result<i64, ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::save_milestone(&pool, &ctx, milestone_id, &title, &modules, &tasks)
        .await
        .map_err(sfe)
}

#[server(prefix = "/api", endpoint = "delete_milestone")]
pub async fn delete_milestone(milestone_id: i64) -> Result<(), ServerFnError> {
    let (pool, ctx) = pc()?;
    svc::admin::delete_milestone(&pool, &ctx, milestone_id)
        .await
        .map_err(sfe)
}
