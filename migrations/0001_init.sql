-- munsif.im v2 schema, F1. Migrations are additive only.

create table orgs (
    id          bigint generated always as identity primary key,
    slug        text not null unique,
    name        text not null,
    active      boolean not null default true,
    created_at  timestamptz not null default now()
);

create table users (
    id             bigint generated always as identity primary key,
    org_id         bigint references orgs(id),
    username       text not null unique,
    full_name      text not null,
    email          text,
    password_hash  text not null,
    role           text not null check (role in ('root', 'coordinator', 'mentor', 'participant')),
    is_root        boolean not null default false,
    lang           text not null default 'az' check (lang in ('az', 'en')),
    theme          text not null default 'light' check (theme in ('light', 'dark')),
    active         boolean not null default true,
    created_at     timestamptz not null default now(),
    check (is_root or org_id is not null)
);
create index users_org on users(org_id);

create table programs (
    id          bigint generated always as identity primary key,
    org_id      bigint not null references orgs(id),
    name        text not null,
    kind        text not null default 'incubation'
                check (kind in ('incubation', 'acceleration', 'hackathon', 'practicum', 'bootcamp')),
    starts_on   date,
    ends_on     date,
    status      text not null default 'active' check (status in ('active', 'archived')),
    weights     jsonb not null default '{"module_xp":0.4,"task_quality":0.45,"on_time":0.15,"demoday":0}',
    created_at  timestamptz not null default now()
);
create index programs_org on programs(org_id);

create table sessions (
    id            text primary key,              -- sha256(token) hex
    user_id       bigint not null references users(id) on delete cascade,
    program_id    bigint references programs(id),
    created_at    timestamptz not null default now(),
    expires_at    timestamptz not null,
    last_seen_at  timestamptz not null default now()
);
create index sessions_user on sessions(user_id);

create table program_members (
    program_id  bigint not null references programs(id) on delete cascade,
    user_id     bigint not null references users(id) on delete cascade,
    role        text not null check (role in ('participant', 'mentor', 'coordinator')),
    joined_at   timestamptz not null default now(),
    primary key (program_id, user_id)
);

create table teams (
    id          bigint generated always as identity primary key,
    program_id  bigint not null references programs(id) on delete cascade,
    name        text not null,
    created_at  timestamptz not null default now(),
    unique (program_id, name)
);

create table team_members (
    team_id  bigint not null references teams(id) on delete cascade,
    user_id  bigint not null references users(id) on delete cascade,
    primary key (team_id, user_id)
);
create index team_members_user on team_members(user_id);

create table mentor_assignments (
    program_id  bigint not null references programs(id) on delete cascade,
    mentor_id   bigint not null references users(id) on delete cascade,
    team_id     bigint not null references teams(id) on delete cascade,
    primary key (mentor_id, team_id)
);

create table skills (
    id          bigint generated always as identity primary key,
    program_id  bigint not null references programs(id) on delete cascade,
    code        text not null,
    name_az     text not null,
    name_en     text not null,
    position    int not null default 0,
    unique (program_id, code)
);

create table tracks (
    id          bigint generated always as identity primary key,
    program_id  bigint not null references programs(id) on delete cascade,
    name        text not null,
    color       text not null default 'a',
    position    int not null default 0
);

create table modules (
    id          bigint generated always as identity primary key,
    program_id  bigint not null references programs(id) on delete cascade,
    track_id    bigint not null references tracks(id) on delete cascade,
    title       text not null,
    summary     text not null default '',
    pos_x       int not null default 0,
    pos_y       int not null default 0,
    xp          int not null default 100 check (xp >= 0),
    check_kind  text not null default 'none' check (check_kind in ('none', 'quiz', 'practical')),
    created_at  timestamptz not null default now()
);
create index modules_program on modules(program_id);

create table module_prereqs (
    module_id  bigint not null references modules(id) on delete cascade,
    prereq_id  bigint not null references modules(id) on delete cascade,
    primary key (module_id, prereq_id),
    check (module_id <> prereq_id)
);

create table module_items (
    id         bigint generated always as identity primary key,
    module_id  bigint not null references modules(id) on delete cascade,
    kind       text not null check (kind in ('topic', 'material', 'quiz', 'practical')),
    title      text not null,
    body       text not null default '',
    url        text,
    -- quiz: {"options": ["..", ".."], "answer": 1}; the answer never leaves the server
    quiz       jsonb,
    position   int not null default 0
);
create index module_items_module on module_items(module_id);

create table module_item_marks (
    user_id    bigint not null references users(id) on delete cascade,
    item_id    bigint not null references module_items(id) on delete cascade,
    marked_at  timestamptz not null default now(),
    primary key (user_id, item_id)
);

create table module_skill_weights (
    module_id  bigint not null references modules(id) on delete cascade,
    skill_id   bigint not null references skills(id) on delete cascade,
    weight     double precision not null check (weight >= 0),
    primary key (module_id, skill_id)
);

create table module_progress (
    user_id         bigint not null references users(id) on delete cascade,
    module_id       bigint not null references modules(id) on delete cascade,
    status          text not null check (status in ('in_progress', 'pending', 'done')),
    started_at      timestamptz not null default now(),
    completed_at    timestamptz,
    verified_by     bigint references users(id),
    quiz_score      double precision,
    practical_text  text,
    practical_url   text,
    primary key (user_id, module_id)
);

create table rubrics (
    id          bigint generated always as identity primary key,
    program_id  bigint not null references programs(id) on delete cascade,
    name        text not null,
    created_at  timestamptz not null default now()
);

create table rubric_criteria (
    id         bigint generated always as identity primary key,
    rubric_id  bigint not null references rubrics(id) on delete cascade,
    title      text not null,
    max_score  int not null default 5 check (max_score > 0),
    weight     double precision not null default 1 check (weight >= 0),
    position   int not null default 0
);

create table tasks (
    id               bigint generated always as identity primary key,
    program_id       bigint not null references programs(id) on delete cascade,
    title            text not null,
    description      text not null default '',
    assignee_kind    text not null check (assignee_kind in ('team', 'user', 'all')),
    team_id          bigint references teams(id) on delete cascade,
    user_id          bigint references users(id) on delete cascade,
    due_at           timestamptz,
    weight           double precision not null default 1 check (weight >= 0),
    rubric_id        bigint references rubrics(id),
    submission_kind  text not null default 'any' check (submission_kind in ('link', 'text', 'file', 'any')),
    created_by       bigint references users(id),
    created_at       timestamptz not null default now(),
    check ((assignee_kind = 'team') = (team_id is not null)),
    check ((assignee_kind = 'user') = (user_id is not null))
);
create index tasks_program on tasks(program_id);

create table task_skill_weights (
    task_id   bigint not null references tasks(id) on delete cascade,
    skill_id  bigint not null references skills(id) on delete cascade,
    weight    double precision not null check (weight >= 0),
    primary key (task_id, skill_id)
);

-- "in progress" marker per owner (team or user)
create table task_starts (
    task_id        bigint not null references tasks(id) on delete cascade,
    owner_team_id  bigint references teams(id) on delete cascade,
    owner_user_id  bigint references users(id) on delete cascade,
    started_by     bigint not null references users(id),
    started_at     timestamptz not null default now(),
    check ((owner_team_id is null) <> (owner_user_id is null))
);
create unique index task_starts_owner on task_starts(task_id, coalesce(owner_team_id, 0), coalesce(owner_user_id, 0));

create table submissions (
    id             bigint generated always as identity primary key,
    task_id        bigint not null references tasks(id) on delete cascade,
    owner_team_id  bigint references teams(id) on delete cascade,
    owner_user_id  bigint references users(id) on delete cascade,
    submitted_by   bigint not null references users(id),
    version        int not null,
    link           text,
    body           text,
    file_name      text,
    file_path      text,
    file_size      bigint,
    file_mime      text,
    submitted_at   timestamptz not null default now(),
    check ((owner_team_id is null) <> (owner_user_id is null))
);
create unique index submissions_version on submissions(task_id, coalesce(owner_team_id, 0), coalesce(owner_user_id, 0), version);

create table reviews (
    id             bigint generated always as identity primary key,
    submission_id  bigint not null references submissions(id) on delete cascade,
    reviewer_id    bigint not null references users(id),
    scores         jsonb not null default '{}',
    total          double precision,
    comment        text not null default '',
    decision       text not null check (decision in ('accepted', 'revise')),
    created_at     timestamptz not null default now()
);
create index reviews_submission on reviews(submission_id);

create table milestones (
    id          bigint generated always as identity primary key,
    program_id  bigint not null references programs(id) on delete cascade,
    title       text not null,
    position    int not null default 0
);

create table milestone_requirements (
    id            bigint generated always as identity primary key,
    milestone_id  bigint not null references milestones(id) on delete cascade,
    module_id     bigint references modules(id) on delete cascade,
    task_id       bigint references tasks(id) on delete cascade,
    check ((module_id is null) <> (task_id is null))
);

create table milestone_status (
    milestone_id  bigint not null references milestones(id) on delete cascade,
    team_id       bigint not null references teams(id) on delete cascade,
    status        text not null default 'approved' check (status in ('approved')),
    approved_by   bigint references users(id),
    approved_at   timestamptz not null default now(),
    primary key (milestone_id, team_id)
);

create table invites (
    id          bigint generated always as identity primary key,
    program_id  bigint not null references programs(id) on delete cascade,
    code        text not null unique,
    role        text not null check (role in ('participant', 'mentor')),
    team_id     bigint references teams(id) on delete set null,
    max_uses    int not null default 50,
    uses        int not null default 0,
    expires_at  timestamptz,
    created_by  bigint references users(id),
    created_at  timestamptz not null default now()
);

create table activity_log (
    id          bigint generated always as identity primary key,
    org_id      bigint references orgs(id),
    program_id  bigint references programs(id) on delete cascade,
    user_id     bigint references users(id) on delete set null,
    kind        text not null,
    subject     text not null default '',
    meta        jsonb not null default '{}',
    created_at  timestamptz not null default now()
);
create index activity_program_time on activity_log(program_id, created_at desc);
create index activity_user_time on activity_log(user_id, created_at desc);
