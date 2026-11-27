//! Login and invite registration.

use super::{hard_go, use_lang, ActionError, AppFrame, ErrorBox, Loading};
use crate::api::{get_invite, Join, Login};
use crate::i18n::t;
use leptos::form::ActionForm;
use leptos::prelude::*;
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
        <AppFrame>
            <section class="card narrow auth">
                <h1>{t(l, "login.title")}</h1>
                <p class="muted">{t(l, "login.sub")}</p>
                <ActionForm action=act attr:class="form">
                    <label class="field">
                        <span>{t(l, "login.username")}</span>
                        <input name="username" autocomplete="username" required autocapitalize="none" />
                    </label>
                    <label class="field">
                        <span>{t(l, "login.password")}</span>
                        <input name="password" type="password" autocomplete="current-password" required />
                    </label>
                    <ActionError value=act.value() />
                    <button class="btn btn-primary" type="submit" disabled=move || act.pending().get()>
                        {t(l, "login.submit")}
                    </button>
                </ActionForm>
                <p class="muted small">{t(l, "login.invite_hint")}</p>
            </section>
        </AppFrame>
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
        <AppFrame>
            <section class="card narrow auth">
                <Suspense fallback=|| view! { <Loading /> }>
                    {move || Suspend::new(async move {
                        match info.await {
                            Err(e) => view! {
                                <h1>{t(l, "join.title")}</h1>
                                <ErrorBox e />
                            }
                                .into_any(),
                            Ok(i) => {
                                let role_key = format!("role.{}", i.role);
                                view! {
                                    <h1>{t(l, "join.title")}</h1>
                                    <dl class="facts">
                                        <dt>{t(l, "join.org")}</dt>
                                        <dd>{i.org_name}</dd>
                                        <dt>{t(l, "common.program")}</dt>
                                        <dd>{i.program_name}</dd>
                                        <dt>{t(l, "join.role")}</dt>
                                        <dd>{t(l, &role_key)}</dd>
                                        {i.team.map(|tm| view! { <dt>{t(l, "common.team")}</dt><dd>{tm}</dd> })}
                                    </dl>
                                    <ActionForm action=act attr:class="form">
                                        <input type="hidden" name="code" value=code() />
                                        <label class="field">
                                            <span>{t(l, "join.full_name")}</span>
                                            <input name="full_name" autocomplete="name" required />
                                        </label>
                                        <label class="field">
                                            <span>{t(l, "login.username")}</span>
                                            <input name="username" autocomplete="username" required autocapitalize="none" pattern="[A-Za-z0-9._\\-]{3,40}" />
                                            <small class="muted">{t(l, "join.username_hint")}</small>
                                        </label>
                                        <label class="field">
                                            <span>{t(l, "login.password")}</span>
                                            <input name="password" type="password" autocomplete="new-password" minlength="8" required />
                                        </label>
                                        <ActionError value=act.value() />
                                        <button class="btn btn-primary" type="submit">{t(l, "join.submit")}</button>
                                    </ActionForm>
                                }
                                    .into_any()
                            }
                        }
                    })}
                </Suspense>
            </section>
        </AppFrame>
    }
}
