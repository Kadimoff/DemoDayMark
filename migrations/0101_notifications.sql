-- F2-UI: in-app notifications (new task, review result, deadline in 24 h,
-- module approved, gate passed). Additive only.

create table notifications (
    id          bigint generated always as identity primary key,
    user_id     bigint not null references users(id) on delete cascade,
    program_id  bigint references programs(id) on delete cascade,
    kind        text not null,
    subject     text not null default '',
    link        text not null default '',
    -- de-duplication key for generated notices (deadline reminders)
    ref_key     text,
    created_at  timestamptz not null default now(),
    read_at     timestamptz
);
create index notifications_user_time on notifications(user_id, created_at desc);
create unique index notifications_user_ref on notifications(user_id, ref_key) where ref_key is not null;
