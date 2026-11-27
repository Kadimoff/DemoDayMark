//! Login, invite registration and the "create a programme" request form.

use super::{hard_go, use_lang, ActionError, Empty, ErrorBox, Icon, Loading, PublicFrame};
use crate::api::{get_invite, Join, Login, SendRequest};
use crate::i18n::t;
use leptos::form::ActionForm;
use leptos::prelude::*;
use leptos_meta::Title;
use leptos_router::hooks::use_params_map;

#[component]
pub fn LoginView() -> impl IntoView {
    let l = use_lang();
    let act = ServerAction::<Login>::new();
    Effect::new(move |_| {
        if let Some(Ok(path)) = act.value().get() {
            hard_go(&path);
        }
    });
    view! {
        <Title text=format!("{} | munsif.im", t(l, "login.title")) />
        <PublicFrame>
            <div class="auth">
                <section class="card auth-card">
                    <h1 class="auth-card__title">{t(l, "login.title")}</h1>
                    <p class="t-2">{t(l, "login.sub")}</p>
                    <ActionForm action=act attr:class="auth-form">
                        <label class="field">
                            <span class="field__label">{t(l, "login.username")}</span>
                            <input class="input" name="username" autocomplete="username" required autocapitalize="none" spellcheck="false" />
                        </label>
                        <label class="field">
                            <span class="field__label">{t(l, "login.password")}</span>
                            <input class="input" name="password" type="password" autocomplete="current-password" required />
                        </label>
                        <ActionError value=act.value() />
                        <button class="btn btn--primary btn--block" type="submit" disabled=move || act.pending().get()>
                            {t(l, "login.submit")}
                        </button>
                    </ActionForm>
                    <hr class="divider" />
                    <p class="meta">{t(l, "login.invite_hint")}</p>
                    <p class="meta">
                        {t(l, "login.new_org")}" "
                        <a class="t-accent" href="/request">{t(l, "login.new_org_link")}</a>
                    </p>
                </section>
            </div>
        </PublicFrame>
    }
}

#[component]
pub fn JoinView() -> impl IntoView {
    let l = use_lang();
    let params = use_params_map();
    let code = move || params.read().get("code").unwrap_or_default();
    let info = Resource::new(code, get_invite);
    let act = ServerAction::<Join>::new();
    Effect::new(move |_| {
        if let Some(Ok(path)) = act.value().get() {
            hard_go(&path);
        }
    });
    view! {
        <Title text=format!("{} | munsif.im", t(l, "join.title")) />
        <PublicFrame>
            <div class="auth">
                <section class="card auth-card">
                    <h1 class="auth-card__title">{t(l, "join.title")}</h1>
                    <Suspense fallback=|| view! { <Loading /> }>
                        {move || Suspend::new(async move {
                            match info.await {
                                Err(e) => view! { <ErrorBox e /> }.into_any(),
                                Ok(i) => {
                                    let role_key = format!("role.{}", i.role);
                                    view! {
                                        <dl class="kv kv--card">
                                            <dt>{t(l, "join.org")}</dt>
                                            <dd>{i.org_name}</dd>
                                            <dt>{t(l, "common.program")}</dt>
                                            <dd>{i.program_name}</dd>
                                            <dt>{t(l, "join.role")}</dt>
                                            <dd>{t(l, &role_key)}</dd>
                                            {i.team.map(|tm| view! { <dt>{t(l, "common.team")}</dt><dd>{tm}</dd> })}
                                        </dl>
                                        <ActionForm action=act attr:class="auth-form">
                                            <input type="hidden" name="code" value=code() />
                                            <label class="field">
                                                <span class="field__label">{t(l, "join.full_name")}</span>
                                                <input class="input" name="full_name" autocomplete="name" required />
                                            </label>
                                            <label class="field">
                                                <span class="field__label">{t(l, "login.username")}</span>
                                                <input class="input" name="username" autocomplete="username" required autocapitalize="none" spellcheck="false" pattern="[A-Za-z0-9._\\-]{3,40}" />
                                                <span class="field__hint">{t(l, "join.username_hint")}</span>
                                            </label>
                                            <label class="field">
                                                <span class="field__label">{t(l, "login.password")}</span>
                                                <input class="input" name="password" type="password" autocomplete="new-password" minlength="8" required />
                                                <span class="field__hint">{t(l, "settings.new_hint")}</span>
                                            </label>
                                            <ActionError value=act.value() />
                                            <button class="btn btn--primary btn--block" type="submit">{t(l, "join.submit")}</button>
                                        </ActionForm>
                                    }
                                        .into_any()
                                }
                            }
                        })}
                    </Suspense>
                </section>
            </div>
        </PublicFrame>
    }
}

/// "Create a programme": organisations ask for access, root sees the request.
#[component]
pub fn RequestView() -> impl IntoView {
    let l = use_lang();
    let act = ServerAction::<SendRequest>::new();
    let sent = move || matches!(act.value().get(), Some(Ok(())));
    view! {
        <Title text=format!("{} | munsif.im", t(l, "req.title")) />
        <PublicFrame>
            <div class="auth auth--wide">
                <section class="card auth-card">
                    {move || if sent() {
                        view! {
                            <Empty icon="circle-check-big" title=t(l, "req.sent_title") text=t(l, "req.sent_text") />
                            <p class="actions actions--center"><a class="btn btn--secondary" href="/" rel="external">{t(l, "nf.back")}</a></p>
                        }
                            .into_any()
                    } else {
                        view! {
                            <h1 class="auth-card__title">{t(l, "req.title")}</h1>
                            <p class="t-2">{t(l, "req.sub")}</p>
                            <ActionForm action=act attr:class="auth-form">
                                <input type="hidden" name="lang" value=l.code() />
                                <div class="settings__row">
                                    <label class="field">
                                        <span class="field__label">{t(l, "req.name")}</span>
                                        <input class="input" name="name" autocomplete="name" required maxlength="200" />
                                    </label>
                                    <label class="field">
                                        <span class="field__label">{t(l, "req.org")}</span>
                                        <input class="input" name="org_name" autocomplete="organization" maxlength="200" />
                                    </label>
                                </div>
                                <div class="settings__row">
                                    <label class="field">
                                        <span class="field__label">{t(l, "req.email")}</span>
                                        <input class="input" name="email" type="email" autocomplete="email" maxlength="200" />
                                    </label>
                                    <label class="field">
                                        <span class="field__label">{t(l, "req.phone")}</span>
                                        <input class="input" name="phone" type="tel" autocomplete="tel" maxlength="60" />
                                    </label>
                                </div>
                                <label class="field">
                                    <span class="field__label">{t(l, "req.kind")}</span>
                                    <span class="select-wrap">
                                        <select class="select" name="kind">
                                            {["incubation", "acceleration", "hackathon", "practicum", "bootcamp", "other"].into_iter().map(|k| view! {
                                                <option value=k>{t(l, &format!("kind.{k}"))}</option>
                                            }).collect_view()}
                                        </select>
                                        <Icon name="chevron-down" class="icon--16" />
                                    </span>
                                </label>
                                <label class="field">
                                    <span class="field__label">{t(l, "req.message")}</span>
                                    <textarea class="textarea" name="message" rows="4" maxlength="4000" placeholder=t(l, "req.message_ph")></textarea>
                                </label>
                                <label class="hp" aria-hidden="true">
                                    "website"
                                    <input name="website" tabindex="-1" autocomplete="off" />
                                </label>
                                <p class="field__hint">{t(l, "req.privacy")}</p>
                                <ActionError value=act.value() />
                                <div><button class="btn btn--primary" type="submit" disabled=move || act.pending().get()><Icon name="send" class="icon--16" />{t(l, "req.send")}</button></div>
                            </ActionForm>
                        }
                            .into_any()
                    }}
                </section>
            </div>
        </PublicFrame>
    }
}
