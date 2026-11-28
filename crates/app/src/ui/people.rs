//! Coordinator: people, teams, mentors, invites and milestones (gates).

use super::{
    use_lang, ActionError, AppFrame, Avatar, ConfirmDelete, Empty, ErrorBox, Icon, Loading,
    PageHead,
};
use crate::api::*;
use crate::i18n::{t, tf, Lang};
use crate::types::*;
use leptos::form::ActionForm;
use leptos::prelude::*;

#[derive(Clone, Copy)]
struct PActs {
    team: ServerAction<CreateTeam>,
    rename: ServerAction<RenameTeam>,
    del_team: ServerAction<DeleteTeam>,
    member: ServerAction<SetMemberTeam>,
    mentor: ServerAction<AssignMentor>,
    invite: ServerAction<CreateInvite>,
    del_invite: ServerAction<DeleteInvite>,
    gate: ServerAction<SaveMilestone>,
    del_gate: ServerAction<DeleteMilestone>,
}

#[component]
pub fn PeopleView() -> impl IntoView {
    let l = use_lang();
    let a = PActs {
        team: ServerAction::new(),
        rename: ServerAction::new(),
        del_team: ServerAction::new(),
        member: ServerAction::new(),
        mentor: ServerAction::new(),
        invite: ServerAction::new(),
        del_invite: ServerAction::new(),
        gate: ServerAction::new(),
        del_gate: ServerAction::new(),
    };
    let data = Resource::new(
        move || {
            (
                a.team.version().get(),
                a.rename.version().get(),
                a.del_team.version().get(),
                a.member.version().get(),
                a.mentor.version().get(),
                a.invite.version().get(),
                a.del_invite.version().get(),
                a.gate.version().get(),
                a.del_gate.version().get(),
            )
        },
        |_| get_people(),
    );
    view! {
        <AppFrame>
            <PageHead title=t(l, "people.title") sub=t(l, "people.sub") />
            <Transition fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(d) => body(l, d, a).into_any(),
                    }
                })}
            </Transition>
        </AppFrame>
    }
}

fn body(l: Lang, d: PeopleAdmin, a: PActs) -> impl IntoView {
    let teams: Vec<(i64, String)> = d.teams.iter().map(|t| (t.id, t.name.clone())).collect();
    let teams2 = teams.clone();
    let editing_team = RwSignal::new(None::<i64>);
    let editing_gate = RwSignal::new(None::<i64>);
    Effect::new(move |_| {
        if matches!(a.rename.value().get(), Some(Ok(()))) {
            editing_team.set(None);
        }
    });
    Effect::new(move |_| {
        if matches!(a.gate.value().get(), Some(Ok(_))) {
            editing_gate.set(None);
        }
    });
    let mentors = d.mentors.clone();
    let mods = d.modules.clone();
    let tasks = d.tasks.clone();
    let mods2 = mods.clone();
    let tasks2 = tasks.clone();
    view! {
        <div class="cols cols--half">
            <div class="stack">
                <section class="card card--flush" id="teams" aria-labelledby="h-teams">
                    <div class="card__head"><h2 class="card__title" id="h-teams">{t(l, "nav.teams")}</h2><span class="card__sub mono">{d.teams.len()}</span></div>
                    {if d.teams.is_empty() {
                        view! { <Empty icon="users" title=t(l, "people.no_teams") /> }.into_any()
                    } else {
                        view! {
                            <div class="list list--pad">
                                {d.teams.iter().map(|tm| {
                                    let tid = tm.id;
                                    let name = tm.name.clone();
                                    let assigned: Vec<i64> = tm.mentors.iter().map(|m| m.0).collect();
                                    let free: Vec<(i64, String)> = mentors.iter().filter(|m| !assigned.contains(&m.0)).cloned().collect();
                                    let empty = tm.members == 0 && tm.tasks == 0;
                                    view! {
                                        <div class="list__row list__row--wrap">
                                            <Avatar name=tm.name.clone() team=true />
                                            <span class="list__main">
                                                <a class="list__title list__title--sm" href=format!("/teams/{tid}")>{tm.name.clone()}</a>
                                                <span class="list__sub">{tf(l, "people.team_sub", &[&tm.members.to_string(), &tm.tasks.to_string()])}</span>
                                            </span>
                                            <span class="list__end list__end--wrap">
                                                <button class="btn btn--ghost btn--sm" type="button" on:click=move |_| editing_team.set(if editing_team.get_untracked() == Some(tid) { None } else { Some(tid) })>
                                                    <Icon name="pencil" class="icon--16" />{t(l, "common.edit")}
                                                </button>
                                                {if empty {
                                                    view! { <ConfirmDelete on_confirm=move |_| { a.del_team.dispatch(DeleteTeam { team_id: tid }); } what=tm.name.clone() /> }.into_any()
                                                } else { ().into_any() }}
                                            </span>
                                            <ul class="chips chips--full">
                                                {tm.mentors.iter().map(|(mid, mn)| {
                                                    let mid = *mid;
                                                    view! {
                                                        <li class="chip"><Icon name="graduation-cap" class="icon--16" />{mn.clone()}
                                                            <button type="button" class="chip__x" aria-label=format!("{}: {mn}", t(l, "people.unassign"))
                                                                on:click=move |_| { a.mentor.dispatch(AssignMentor { mentor_id: mid, team_id: tid, assign: false }); }><Icon name="x" class="icon--16" /></button>
                                                        </li>
                                                    }
                                                }).collect_view()}
                                                {(!free.is_empty()).then(|| view! {
                                                    <li class="chip chip--select">
                                                        <Icon name="plus" class="icon--16" />
                                                        <span class="select-wrap select-wrap--sm">
                                                            <select class="select select--sm" aria-label=t(l, "people.add_mentor") on:change=move |ev| {
                                                                if let Ok(m) = event_target_value(&ev).parse::<i64>() { a.mentor.dispatch(AssignMentor { mentor_id: m, team_id: tid, assign: true }); }
                                                            }>
                                                                <option value="" selected>{t(l, "people.add_mentor")}</option>
                                                                {free.iter().map(|(id, n)| view! { <option value=id.to_string()>{n.clone()}</option> }).collect_view()}
                                                            </select>
                                                        </span>
                                                    </li>
                                                })}
                                            </ul>
                                            {move || { let name = name.clone(); (editing_team.get() == Some(tid)).then(move || view! {
                                                <ActionForm action=a.rename attr:class="inline-form inline-edit">
                                                    <input type="hidden" name="team_id" value=tid.to_string() />
                                                    <label class="field grow"><span class="field__label">{t(l, "common.name")}</span><input class="input" name="name" required value=name.clone() /></label>
                                                    <button class="btn btn--primary btn--sm" type="submit">{t(l, "common.save")}</button>
                                                </ActionForm>
                                            }) }}
                                        </div>
                                    }
                                }).collect_view()}
                            </div>
                        }.into_any()
                    }}
                    <div class="card__pad">
                        <ActionError value=a.rename.value() />
                        <ActionError value=a.del_team.value() />
                        <ActionError value=a.mentor.value() />
                        <ActionForm action=a.team attr:class="inline-form">
                            <label class="field grow"><span class="field__label">{t(l, "people.new_team")}</span><input class="input" name="name" required /></label>
                            <button class="btn btn--secondary" type="submit"><Icon name="plus" class="icon--16" />{t(l, "common.add")}</button>
                        </ActionForm>
                        <ActionError value=a.team.value() />
                    </div>
                </section>
                <section class="card card--flush" aria-labelledby="h-members">
                    <div class="card__head"><h2 class="card__title" id="h-members">{t(l, "people.members")}</h2><span class="card__sub mono">{d.members.len()}</span></div>
                    <div class="table-wrap">
                        <table class="table">
                            <thead><tr><th>{t(l, "common.name")}</th><th>{t(l, "join.role")}</th><th>{t(l, "common.team")}</th></tr></thead>
                            <tbody>
                                {d.members.iter().map(|m| {
                                    let uid = m.id;
                                    let role = format!("role.{}", m.role);
                                    let cur = m.team.clone();
                                    let is_part = m.role == "participant";
                                    view! {
                                        <tr>
                                            <td><span class="who"><Avatar name=m.name.clone() class="avatar--sm" /><span class="min0"><a class="who__name" href=format!("/u/{uid}")>{m.name.clone()}</a><br /><span class="who__sub">{format!("@{}", m.username)}</span></span></span></td>
                                            <td class="t-2">{t(l, &role)}</td>
                                            <td>
                                                {if is_part {
                                                    view! {
                                                        <span class="select-wrap select-wrap--sm">
                                                            <select class="select select--sm" aria-label=tf(l, "people.team_of", &[&m.name]) on:change=move |ev| {
                                                                let v = event_target_value(&ev);
                                                                a.member.dispatch(SetMemberTeam { user_id: uid, team_id: (!v.is_empty()).then_some(v) });
                                                            }>
                                                                <option value="" selected=cur.is_none()>{t(l, "people.no_team")}</option>
                                                                {teams2.iter().map(|(id, n)| view! { <option value=id.to_string() selected=cur.as_deref() == Some(n.as_str())>{n.clone()}</option> }).collect_view()}
                                                            </select>
                                                        </span>
                                                    }.into_any()
                                                } else {
                                                    view! { <span class="meta">{cur.unwrap_or_default()}</span> }.into_any()
                                                }}
                                            </td>
                                        </tr>
                                    }
                                }).collect_view()}
                            </tbody>
                        </table>
                    </div>
                    <div class="card__pad"><ActionError value=a.member.value() /></div>
                </section>
            </div>
            <div class="stack">
                <section class="card" id="invites" aria-labelledby="h-inv">
                    <div class="card__head"><div><h2 class="card__title" id="h-inv">{t(l, "people.invites")}</h2><p class="card__sub">{t(l, "people.invites_hint")}</p></div></div>
                    <ActionForm action=a.invite attr:class="settings">
                        <div class="settings__row settings__row--3">
                            <label class="field"><span class="field__label">{t(l, "join.role")}</span>
                                <span class="select-wrap"><select class="select" name="role">
                                    <option value="participant">{t(l, "role.participant")}</option>
                                    <option value="mentor">{t(l, "role.mentor")}</option>
                                    <option value="coordinator">{t(l, "role.coordinator")}</option>
                                </select><Icon name="chevron-down" class="icon--16" /></span>
                            </label>
                            <label class="field"><span class="field__label">{t(l, "common.team")}</span>
                                <span class="select-wrap"><select class="select" name="team_id">
                                    <option value="">{t(l, "people.no_team")}</option>
                                    {teams.iter().map(|(id, n)| view! { <option value=id.to_string()>{n.clone()}</option> }).collect_view()}
                                </select><Icon name="chevron-down" class="icon--16" /></span>
                            </label>
                            <label class="field"><span class="field__label">{t(l, "people.max_uses")}</span><input class="input" name="max_uses" type="number" min="1" max="1000" value="30" /></label>
                        </div>
                        <ActionError value=a.invite.value() />
                        <div><button class="btn btn--secondary" type="submit"><Icon name="user-plus" class="icon--16" />{t(l, "people.create_invite")}</button></div>
                    </ActionForm>
                    {if d.invites.is_empty() {
                        view! { <p class="meta mt-4">{t(l, "people.no_invites")}</p> }.into_any()
                    } else {
                        view! {
                            <div class="list mt-4">
                                {d.invites.iter().map(|iv| {
                                    let iid = iv.id;
                                    let role = format!("role.{}", iv.role);
                                    let link = format!("/join/{}", iv.code);
                                    view! {
                                        <div class="list__row list__row--compact list__row--wrap">
                                            <span class="list__main">
                                                <a class="list__title list__title--sm mono" href=link.clone()>{link.clone()}</a>
                                                <span class="list__sub">{format!("{}{}, {}", t(l, &role), iv.team.as_ref().map(|t| format!(", {t}")).unwrap_or_default(), tf(l, "people.uses", &[&iv.uses.to_string(), &iv.max_uses.to_string()]))}</span>
                                            </span>
                                            <span class="list__end"><ConfirmDelete on_confirm=move |_| { a.del_invite.dispatch(DeleteInvite { invite_id: iid }); } what=link /></span>
                                        </div>
                                    }
                                }).collect_view()}
                            </div>
                        }.into_any()
                    }}
                    <ActionError value=a.del_invite.value() />
                </section>
                <section class="card" id="gates" aria-labelledby="h-gates">
                    <div class="card__head">
                        <div><h2 class="card__title" id="h-gates">{t(l, "people.gates")}</h2><p class="card__sub">{t(l, "people.gates_hint")}</p></div>
                        <button class="btn btn--secondary btn--sm" type="button" on:click=move |_| editing_gate.set(Some(0))><Icon name="plus" class="icon--16" />{t(l, "common.add")}</button>
                    </div>
                    {move || (editing_gate.get() == Some(0)).then(|| view! { <GateForm g=None mods=mods2.clone() tasks=tasks2.clone() action=a.gate cancel=editing_gate /> })}
                    {if d.milestones.is_empty() {
                        view! { <Empty icon="flag" title=t(l, "team.no_gates") /> }.into_any()
                    } else {
                        view! {
                            <div class="list">
                                {d.milestones.iter().map(|g| {
                                    let gid = g.id;
                                    let g2 = g.clone();
                                    let (m3, t3) = (mods.clone(), tasks.clone());
                                    view! {
                                        <div class="list__row list__row--wrap">
                                            <span class="gate__mark gate__mark--sm"><Icon name="flag" class="icon--16" /></span>
                                            <span class="list__main">
                                                <span class="list__title list__title--sm">{g.title.clone()}</span>
                                                <span class="list__sub">{tf(l, "people.gate_sub", &[&g.modules.len().to_string(), &g.tasks.len().to_string(), &g.passed.to_string()])}</span>
                                            </span>
                                            <span class="list__end list__end--wrap">
                                                <button class="btn btn--ghost btn--sm" type="button" on:click=move |_| editing_gate.set(if editing_gate.get_untracked() == Some(gid) { None } else { Some(gid) })>
                                                    <Icon name="pencil" class="icon--16" />{t(l, "common.edit")}
                                                </button>
                                                {(g.passed == 0).then(|| view! { <ConfirmDelete on_confirm=move |_| { a.del_gate.dispatch(DeleteMilestone { milestone_id: gid }); } what=g.title.clone() /> })}
                                            </span>
                                            {move || (editing_gate.get() == Some(gid)).then(|| view! { <div class="inline-edit"><GateForm g=Some(g2.clone()) mods=m3.clone() tasks=t3.clone() action=a.gate cancel=editing_gate /></div> })}
                                        </div>
                                    }
                                }).collect_view()}
                            </div>
                        }.into_any()
                    }}
                    <ActionError value=a.del_gate.value() />
                </section>
            </div>
        </div>
    }
}

#[component]
fn GateForm(
    g: Option<MilestoneAdmin>,
    mods: Vec<(i64, String)>,
    tasks: Vec<(i64, String)>,
    action: ServerAction<SaveMilestone>,
    cancel: RwSignal<Option<i64>>,
) -> impl IntoView {
    let l = use_lang();
    let gid = g.as_ref().map(|g| g.id);
    let title = RwSignal::new(g.as_ref().map(|g| g.title.clone()).unwrap_or_default());
    let sel_m = RwSignal::new(g.as_ref().map(|g| g.modules.clone()).unwrap_or_default());
    let sel_t = RwSignal::new(g.as_ref().map(|g| g.tasks.clone()).unwrap_or_default());
    let toggle = |s: RwSignal<Vec<i64>>, id: i64| {
        s.update(|v| {
            if let Some(i) = v.iter().position(|x| *x == id) {
                v.remove(i);
            } else {
                v.push(id);
            }
        })
    };
    view! {
        <div class="settings gate-form">
            <label class="field"><span class="field__label">{t(l, "people.gate_title")}</span>
                <input class="input" prop:value=move || title.get() on:input=move |ev| title.set(event_target_value(&ev)) />
            </label>
            <fieldset class="checks">
                <legend class="field__label">{t(l, "people.gate_modules")}</legend>
                {mods.into_iter().map(|(id, n)| view! {
                    <label class="check"><input type="checkbox" prop:checked=move || sel_m.get().contains(&id) on:change=move |_| toggle(sel_m, id) /><span>{n}</span></label>
                }).collect_view()}
            </fieldset>
            <fieldset class="checks">
                <legend class="field__label">{t(l, "people.gate_tasks")}</legend>
                {tasks.into_iter().map(|(id, n)| view! {
                    <label class="check"><input type="checkbox" prop:checked=move || sel_t.get().contains(&id) on:change=move |_| toggle(sel_t, id) /><span>{n}</span></label>
                }).collect_view()}
            </fieldset>
            <ActionError value=action.value() />
            <div class="actions">
                <button class="btn btn--primary btn--sm" type="button" on:click=move |_| {
                    action.dispatch(SaveMilestone { milestone_id: gid, title: title.get_untracked(), modules: sel_m.get_untracked(), tasks: sel_t.get_untracked() });
                }>{t(l, "common.save")}</button>
                <button class="btn btn--ghost btn--sm" type="button" on:click=move |_| cancel.set(None)>{t(l, "common.cancel")}</button>
            </div>
        </div>
    }
}
