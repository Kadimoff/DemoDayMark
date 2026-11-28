//! Root (platform owner): organisations with counts, platform stats, requests.

use super::{use_lang, ActionError, AppFrame, Avatar, Empty, ErrorBox, Icon, Loading, PageHead};
use crate::api::*;
use crate::i18n::{t, tf};
use leptos::form::ActionForm;
use leptos::prelude::*;

#[component]
pub fn RootView() -> impl IntoView {
    let l = use_lang();
    let create = ServerAction::<RootCreateOrg>::new();
    let active = ServerAction::<RootSetOrgActive>::new();
    let handled = ServerAction::<RootRequestHandled>::new();
    let show_handled = RwSignal::new(false);
    let data = Resource::new(
        move || {
            (
                create.version().get(),
                active.version().get(),
                handled.version().get(),
            )
        },
        |_| get_root_data(),
    );
    view! {
        <AppFrame>
            <PageHead title=t(l, "root.title") sub=t(l, "root.sub") />
            <Transition fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(d) => {
                            let s = d.stats.clone();
                            let reqs = d.requests.clone();
                            let n_open = reqs.iter().filter(|r| !r.handled).count();
                            view! {
                                <div class="stats">
                                    <div class="card stat"><span class="stat__label">{t(l, "root.orgs")}</span><span class="stat__value">{s.orgs}</span><span class="stat__delta">{tf(l, "root.active_n", &[&s.active_orgs.to_string()])}</span></div>
                                    <div class="card stat"><span class="stat__label">{t(l, "root.programs")}</span><span class="stat__value">{s.programs}</span><span class="stat__delta">{tf(l, "root.active_n", &[&s.active_programs.to_string()])}</span></div>
                                    <div class="card stat"><span class="stat__label">{t(l, "root.users")}</span><span class="stat__value">{s.users}</span><span class="stat__delta">{tf(l, "root.participants_n", &[&s.participants.to_string()])}</span></div>
                                    <div class="card stat"><span class="stat__label">{t(l, "root.handins")}</span><span class="stat__value">{s.submissions}</span><span class="stat__delta">{tf(l, "root.reviews_n", &[&s.reviews.to_string(), &s.logins_7d.to_string()])}</span></div>
                                </div>
                                <section class="card card--flush mb-6" aria-labelledby="h-orgs">
                                    <div class="card__head"><h2 class="card__title" id="h-orgs">{t(l, "root.orgs")}</h2><span class="card__sub mono">{d.orgs.len()}</span></div>
                                    {if d.orgs.is_empty() {
                                        view! { <Empty icon="building-2" title=t(l, "root.no_orgs") /> }.into_any()
                                    } else {
                                        view! {
                                            <div class="table-wrap">
                                                <table class="table table--root">
                                                    <thead><tr>
                                                        <th>{t(l, "root.org")}</th>
                                                        <th class="num">{t(l, "root.programs")}</th>
                                                        <th class="num">{t(l, "dash.participants")}</th>
                                                        <th class="num col-wide">{t(l, "nav.teams")}</th>
                                                        <th class="num col-wide">{t(l, "root.mentors")}</th>
                                                        <th class="num col-wide">{t(l, "root.handins")}</th>
                                                        <th class="col-wide">{t(l, "root.last")}</th>
                                                        <th></th>
                                                    </tr></thead>
                                                    <tbody>
                                                        {d.orgs.iter().map(|o| {
                                                            let oid = o.id;
                                                            let is_active = o.active;
                                                            view! {
                                                                <tr>
                                                                    <td>
                                                                        <span class="who">
                                                                            <Avatar name=o.name.clone() team=true class="avatar--sm" />
                                                                            <span class="min0">
                                                                                <span class="who__name">{o.name.clone()}</span>
                                                                                {(!is_active).then(|| view! { " "<span class="badge">{t(l, "root.off")}</span> })}
                                                                                <br /><span class="who__sub">{format!("{}, {}", o.slug, if o.coordinators.is_empty() { t(l, "root.no_coord").to_string() } else { o.coordinators.join(", ") })}</span>
                                                                            </span>
                                                                        </span>
                                                                    </td>
                                                                    <td class="num">{o.programs}</td>
                                                                    <td class="num">{o.participants}</td>
                                                                    <td class="num col-wide">{o.teams}</td>
                                                                    <td class="num col-wide">{o.mentors}</td>
                                                                    <td class="num col-wide">{o.submissions}</td>
                                                                    <td class="col-wide meta">{if o.last_activity.is_empty() { t(l, "risk.never").to_string() } else { o.last_activity.clone() }}</td>
                                                                    <td class="ta-right">
                                                                        <button class="btn btn--ghost btn--sm" type="button" on:click=move |_| { active.dispatch(RootSetOrgActive { org_id: oid, active: !is_active }); }>
                                                                            {if is_active { t(l, "root.disable") } else { t(l, "root.enable") }}
                                                                        </button>
                                                                    </td>
                                                                </tr>
                                                            }
                                                        }).collect_view()}
                                                    </tbody>
                                                </table>
                                            </div>
                                        }.into_any()
                                    }}
                                    <div class="card__pad"><ActionError value=active.value() /></div>
                                </section>
                                <div class="cols cols--half">
                                    <section class="card" aria-labelledby="h-req">
                                        <div class="card__head">
                                            <div><h2 class="card__title" id="h-req">{t(l, "root.requests")}</h2><p class="card__sub">{tf(l, "root.requests_open", &[&n_open.to_string()])}</p></div>
                                            <label class="check check--sm"><input type="checkbox" prop:checked=move || show_handled.get() on:change=move |_| show_handled.update(|v| *v = !*v) /><span>{t(l, "root.show_handled")}</span></label>
                                        </div>
                                        {move || {
                                            let rows: Vec<_> = reqs.iter().filter(|r| show_handled.get() || !r.handled).cloned().collect();
                                            if rows.is_empty() {
                                                view! { <Empty icon="inbox" title=t(l, "root.no_requests") /> }.into_any()
                                            } else {
                                                view! {
                                                    <div class="list">
                                                        {rows.into_iter().map(|r| {
                                                            let rid = r.id;
                                                            let done = r.handled;
                                                            let kind = format!("kind.{}", r.kind);
                                                            let contact = [r.email.clone(), r.phone.clone()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
                                                            view! {
                                                                <div class=if done { "request is-done" } else { "request" }>
                                                                    <div class="request__head">
                                                                        <span class="min0">
                                                                            <span class="t-strong">{r.name.clone()}</span>
                                                                            {(!r.org_name.is_empty()).then(|| format!(", {}", r.org_name))}
                                                                            <br /><span class="meta">{format!("{}, {}, {}", t(l, &kind), r.at, r.lang.to_uppercase())}</span>
                                                                        </span>
                                                                        <button class="btn btn--ghost btn--sm" type="button" on:click=move |_| { handled.dispatch(RootRequestHandled { id: rid, handled: !done }); }>
                                                                            <Icon name=if done { "rotate-ccw" } else { "check" } class="icon--16" />{if done { t(l, "root.reopen") } else { t(l, "root.mark_handled") }}
                                                                        </button>
                                                                    </div>
                                                                    {(!contact.is_empty()).then(|| view! { <p class="mono fs-13 break">{contact}</p> })}
                                                                    {(!r.message.is_empty()).then(|| view! { <p class="pre t-2 fs-14">{r.message.clone()}</p> })}
                                                                </div>
                                                            }
                                                        }).collect_view()}
                                                    </div>
                                                }.into_any()
                                            }
                                        }}
                                        <ActionError value=handled.value() />
                                    </section>
                                    <section class="card" aria-labelledby="h-neworg">
                                        <h2 class="card__title mb-4" id="h-neworg">{t(l, "root.new_org")}</h2>
                                        <ActionForm action=create attr:class="settings">
                                            <div class="settings__row">
                                                <label class="field"><span class="field__label">{t(l, "common.name")}</span><input class="input" name="name" required /></label>
                                                <label class="field"><span class="field__label">{t(l, "root.slug")}</span><input class="input" name="slug" required pattern="[a-z0-9\\-]{2,40}" autocapitalize="none" spellcheck="false" /></label>
                                            </div>
                                            <label class="field"><span class="field__label">{t(l, "root.coord_name")}</span><input class="input" name="coord_name" required /></label>
                                            <div class="settings__row">
                                                <label class="field"><span class="field__label">{t(l, "login.username")}</span><input class="input" name="coord_username" required autocapitalize="none" spellcheck="false" /></label>
                                                <label class="field"><span class="field__label">{t(l, "login.password")}</span><input class="input" name="coord_password" type="password" autocomplete="new-password" minlength="8" required /></label>
                                            </div>
                                            <ActionError value=create.value() />
                                            <div><button class="btn btn--primary" type="submit"><Icon name="plus" class="icon--16" />{t(l, "root.create")}</button></div>
                                        </ActionForm>
                                    </section>
                                </div>
                            }
                                .into_any()
                        }
                    }
                })}
            </Transition>
        </AppFrame>
    }
}
