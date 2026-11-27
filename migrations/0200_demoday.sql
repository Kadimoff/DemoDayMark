-- F2 DemoDay (branch f2-demoday): the jury stage of a programme, ported from the
-- Node app (DemoDayMark). One DemoDay per programme; every row carries org_id and
-- event_id. Times are epoch milliseconds (as in the old app, so imports are exact).
-- Additive only.

create table dd_events (
    id                   bigint generated always as identity primary key,
    org_id               bigint not null references orgs(id),
    program_id           bigint not null unique references programs(id) on delete cascade,
    name                 text not null,
    date                 text not null default '',
    current_team_id      bigint,
    timer_visible        boolean not null default false,
    timer_running        boolean not null default false,
    timer_offset_sec     double precision not null default 0,
    timer_anchor_at      bigint,
    pitch_sec            integer not null default 180 check (pitch_sec between 10 and 3600),
    qa_sec               integer not null default 120 check (qa_sec between 0 and 3600),
    locked               boolean not null default false,
    show_juror_total     boolean not null default false,
    include_entry        boolean not null default true,
    entry_max            double precision not null default 50,
    min_jurors_for_rank  integer not null default 3,
    feedback_tags        jsonb not null default '["Güclü texnologiya","Güclü komanda","Yüksək B2B potensialı","Aydın gəlir modeli","GTM strategiyası qeyri-müəyyən","Trakşn aydın deyil","Rəqabət riski"]',
    reveal_enabled       boolean not null default false,
    reveal_step          integer not null default 0,
    reveal_snapshot      jsonb,
    reveal_top           integer not null default 3,
    reveal_batch         integer not null default 1,
    reveal_hide_scores   boolean not null default false,
    final_order          jsonb,
    upload_deadline      bigint,
    jurors_see_materials boolean not null default true,
    stage_mode           text not null default 'auto' check (stage_mode in ('auto', 'timer')),
    stage_slide          integer not null default 1,
    team_slide_control   boolean not null default true,
    last5_fx             boolean not null default true,
    stage_sound          boolean not null default true,
    juror_pick_hash      text unique,
    juror_pick_code      text,
    live_at              bigint,
    created_at           bigint not null
);
create index dd_events_org on dd_events(org_id);

create table dd_criteria (
    id           bigint generated always as identity primary key,
    org_id       bigint not null references orgs(id),
    event_id     bigint not null references dd_events(id) on delete cascade,
    key          text not null,
    name         text not null,
    description  text not null default '',
    max_score    integer not null check (max_score between 1 and 100),
    order_index  integer not null default 0,
    unique (event_id, key)
);

create table dd_teams (
    id            bigint generated always as identity primary key,
    org_id        bigint not null references orgs(id),
    event_id      bigint not null references dd_events(id) on delete cascade,
    team_id       bigint references teams(id) on delete set null,
    name          text not null,
    project       text not null default '',
    order_index   integer not null default 0,
    active        boolean not null default true,
    entry_score   double precision,
    members       jsonb not null default '[]',
    site_url      text not null default '',
    code          text unique,
    code_hash     text unique,
    extend_until  bigint,
    legacy_id     bigint,
    created_at    bigint not null
);
create index dd_teams_event on dd_teams(event_id, order_index);

create table dd_jurors (
    id            bigint generated always as identity primary key,
    org_id        bigint not null references orgs(id),
    event_id      bigint not null references dd_events(id) on delete cascade,
    display_name  text not null,
    active        boolean not null default true,
    claimed_at    bigint,
    legacy_id     bigint,
    legacy_username text,
    created_at    bigint not null
);
create index dd_jurors_event on dd_jurors(event_id);

create table dd_invites (
    id          bigint generated always as identity primary key,
    org_id      bigint not null references orgs(id),
    event_id    bigint not null references dd_events(id) on delete cascade,
    juror_id    bigint not null references dd_jurors(id) on delete cascade,
    token_hash  text not null unique,
    created_at  bigint not null,
    expires_at  bigint not null,
    used_at     bigint,
    revoked_at  bigint
);
create index dd_invites_juror on dd_invites(juror_id);

create table dd_juror_sessions (
    id            text primary key,
    juror_id      bigint not null references dd_jurors(id) on delete cascade,
    created_at    bigint not null,
    last_seen_at  bigint not null
);
create index dd_juror_sessions_juror on dd_juror_sessions(juror_id);

create table dd_team_sessions (
    id            text primary key,
    team_id       bigint not null references dd_teams(id) on delete cascade,
    created_at    bigint not null,
    last_seen_at  bigint not null
);
create index dd_team_sessions_team on dd_team_sessions(team_id);

create table dd_scores (
    id          bigint generated always as identity primary key,
    org_id      bigint not null references orgs(id),
    event_id    bigint not null references dd_events(id) on delete cascade,
    juror_id    bigint not null references dd_jurors(id) on delete cascade,
    team_id     bigint not null references dd_teams(id) on delete cascade,
    vals        jsonb not null,
    total       double precision,
    note        text not null default '',
    tags        jsonb not null default '[]',
    created_at  bigint not null,
    updated_at  bigint not null,
    unique (juror_id, team_id)
);
create index dd_scores_event on dd_scores(event_id);

-- permanent scoring history: names and criteria copied in, survives deletions
create table dd_score_history (
    id          bigint generated always as identity primary key,
    org_id      bigint not null references orgs(id),
    event_id    bigint not null references dd_events(id) on delete cascade,
    kind        text not null check (kind in ('submit', 'update', 'wipe', 'team.delete', 'juror.delete')),
    juror_id    bigint,
    juror_name  text not null default '',
    team_id     bigint,
    team_name   text not null default '',
    vals        jsonb not null default '[]',
    total       double precision,
    note        text not null default '',
    tags        jsonb not null default '[]',
    actor_name  text not null default '',
    count       integer,
    created_at  bigint not null
);
create index dd_score_history_event on dd_score_history(event_id, id);

-- idempotent juror ops (phone outbox): an op is applied at most once
create table dd_score_ops (
    id           bigint generated always as identity primary key,
    org_id       bigint not null references orgs(id),
    event_id     bigint not null references dd_events(id) on delete cascade,
    juror_id     bigint not null references dd_jurors(id) on delete cascade,
    op_id        text not null,
    team_id      bigint,
    status       text not null check (status in ('applied', 'rejected')),
    http_status  integer not null default 200,
    error        text not null default '',
    vals         jsonb not null default '{}',
    note         text not null default '',
    tags         jsonb not null default '[]',
    result       jsonb,
    tries        integer not null default 1,
    client_at    bigint,
    created_at   bigint not null,
    updated_at   bigint not null,
    unique (juror_id, op_id)
);

create table dd_team_files (
    id           bigint generated always as identity primary key,
    org_id       bigint not null references orgs(id),
    event_id     bigint not null references dd_events(id) on delete cascade,
    team_id      bigint not null references dd_teams(id) on delete cascade,
    kind         text not null default 'presentation' check (kind in ('presentation', 'logo')),
    path         text not null,
    pdf_path     text,
    orig_name    text not null,
    ext          text not null,
    size         bigint not null,
    pages        integer,
    conv         text,
    active       boolean not null default true,
    uploaded_by  text not null default 'team',
    missing      boolean not null default false,
    created_at   bigint not null
);
create index dd_team_files_team on dd_team_files(team_id, kind, active);

create table dd_notices (
    id          bigint generated always as identity primary key,
    org_id      bigint not null references orgs(id),
    event_id    bigint not null references dd_events(id) on delete cascade,
    target      text not null check (target in ('admin', 'team')),
    team_id     bigint references dd_teams(id) on delete cascade,
    kind        text not null,
    title       text not null,
    body        text not null default '',
    created_at  bigint not null
);
create index dd_notices_event on dd_notices(event_id, target, id);

-- legacy import ledger (munsifim import-legacy): one row per imported source event
create table dd_legacy_imports (
    id               bigint generated always as identity primary key,
    source_sha256    text not null,
    source_file      text not null,
    source_schema    integer not null,
    source_org_id    bigint not null,
    source_event_id  bigint not null,
    org_id           bigint not null references orgs(id),
    program_id       bigint not null references programs(id),
    event_id         bigint not null references dd_events(id),
    stats            jsonb not null default '{}',
    created_at       bigint not null,
    unique (source_sha256, source_org_id, source_event_id)
);
