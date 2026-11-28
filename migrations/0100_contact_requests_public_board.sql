-- F2-UI: contact requests from the landing, public leaderboard switch.
-- Additive only.

create table contact_requests (
    id          bigint generated always as identity primary key,
    name        text not null,
    org_name    text not null default '',
    email       text not null default '',
    phone       text not null default '',
    kind        text not null default 'incubation',
    message     text not null default '',
    lang        text not null default 'az',
    created_at  timestamptz not null default now(),
    handled_at  timestamptz,
    handled_by  bigint references users(id) on delete set null
);
create index contact_requests_time on contact_requests(created_at desc);

alter table programs add column public_leaderboard boolean not null default false;
