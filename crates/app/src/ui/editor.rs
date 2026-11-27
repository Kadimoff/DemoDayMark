//! Map editor: drag-and-drop knowledge map (lanes per track, snap to grid,
//! keyboard moves as a fallback), module details, items with a structured quiz
//! editor, prerequisites, skill weights and tracks.

use super::{
    use_lang, ActionError, AppFrame, ConfirmDelete, Empty, ErrorBox, Icon, Loading, PageHead,
};
use crate::api::*;
use crate::i18n::{t, tf, Lang};
use crate::svg::{self, GEO};
use crate::types::*;
use leptos::form::ActionForm;
use leptos::prelude::*;
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Drag {
    id: i64,
    sx: f64,
    sy: f64,
    dx: f64,
    dy: f64,
}

/// All editor actions in one bundle (Copy, cheap to pass around).
#[derive(Clone, Copy)]
struct Acts {
    track: ServerAction<AddTrack>,
    rename: ServerAction<RenameTrack>,
    deltrack: ServerAction<DeleteTrack>,
    movetrack: ServerAction<MoveTrack>,
    module: ServerAction<SaveModule>,
    delmod: ServerAction<DeleteModule>,
    mv: ServerAction<MoveModule>,
    pre: ServerAction<AddPrereq>,
    unpre: ServerAction<RemovePrereq>,
    item: ServerAction<AddItem>,
    upd_item: ServerAction<UpdateItem>,
    mv_item: ServerAction<MoveItem>,
    quiz: ServerAction<SaveQuizItem>,
    unitem: ServerAction<RemoveItem>,
    weight: ServerAction<SetSkillWeight>,
}

#[component]
pub fn MapEditorView() -> impl IntoView {
    let l = use_lang();
    let a = Acts {
        track: ServerAction::new(),
        rename: ServerAction::new(),
        deltrack: ServerAction::new(),
        movetrack: ServerAction::new(),
        module: ServerAction::new(),
        delmod: ServerAction::new(),
        mv: ServerAction::new(),
        pre: ServerAction::new(),
        unpre: ServerAction::new(),
        item: ServerAction::new(),
        upd_item: ServerAction::new(),
        mv_item: ServerAction::new(),
        quiz: ServerAction::new(),
        unitem: ServerAction::new(),
        weight: ServerAction::new(),
    };
    let selected = RwSignal::new(None::<i64>);
    let creating = RwSignal::new(false);
    Effect::new(move |_| {
        if let Some(Ok(id)) = a.module.value().get() {
            if creating.get_untracked() {
                creating.set(false);
                selected.set(Some(id));
            }
        }
    });
    Effect::new(move |_| {
        if matches!(a.delmod.value().get(), Some(Ok(()))) {
            selected.set(None);
        }
    });
    let data = Resource::new(
        move || {
            (
                a.track.version().get(),
                a.rename.version().get(),
                a.deltrack.version().get(),
                a.movetrack.version().get(),
                (
                    a.module.version().get(),
                    a.delmod.version().get(),
                    a.pre.version().get(),
                ),
                a.unpre.version().get(),
                a.item.version().get(),
                a.upd_item.version().get(),
                a.mv_item.version().get(),
                a.quiz.version().get(),
                (
                    a.unitem.version().get(),
                    a.weight.version().get(),
                    a.mv.version().get(),
                ),
            )
        },
        |_| get_map_admin(),
    );
    view! {
        <AppFrame>
            <PageHead title=t(l, "editor.title") sub=t(l, "editor.sub")>
                <a class="btn btn--secondary" href="/map"><Icon name="eye" class="icon--16" />{t(l, "editor.preview")}</a>
                <button class="btn btn--primary" type="button" on:click=move |_| { selected.set(None); creating.set(true); }>
                    <Icon name="plus" class="icon--16" />{t(l, "editor.new_module")}
                </button>
            </PageHead>
            <Transition fallback=|| view! { <Loading /> }>
                {move || Suspend::new(async move {
                    match data.await {
                        Err(e) => view! { <ErrorBox e /> }.into_any(),
                        Ok(d) => editor_body(l, d, a, selected, creating).into_any(),
                    }
                })}
            </Transition>
        </AppFrame>
    }
}

fn editor_body(
    l: Lang,
    d: MapAdmin,
    a: Acts,
    selected: RwSignal<Option<i64>>,
    creating: RwSignal<bool>,
) -> impl IntoView {
    let d2 = d.clone();
    let panel = move || {
        if creating.get() {
            return view! {
                <section class="card editor-panel">
                    <div class="card__head"><h2 class="card__title">{t(l, "editor.new_module")}</h2>
                        <button class="btn btn--ghost btn--sm" type="button" on:click=move |_| creating.set(false)>{t(l, "common.cancel")}</button>
                    </div>
                    <ModuleForm action=a.module tracks=d2.tracks.clone() m=None />
                </section>
            }
            .into_any();
        }
        match selected.get().and_then(|id| d2.modules.iter().find(|m| m.id == id).cloned()) {
            Some(m) => module_panel(l, &d2, m, a, selected).into_any(),
            None => view! {
                <section class="card editor-panel">
                    <Empty icon="move" title=t(l, "editor.pick_title") text=t(l, "editor.pick_text") />
                </section>
            }
            .into_any(),
        }
    };
    let errors = view! {
        <ActionError value=a.mv.value() />
        <ActionError value=a.delmod.value() />
        <ActionError value=a.deltrack.value() />
    };
    view! {
        <div class="editor-layout">
            <div class="stack">
                <section class="card map-card editor-card" aria-labelledby="h-canvas">
                    <div class="editor-card__head">
                        <h2 class="card__title" id="h-canvas">{t(l, "editor.canvas")}</h2>
                        <span class="meta">{t(l, "editor.canvas_hint")}</span>
                    </div>
                    {errors}
                    {if d.tracks.is_empty() {
                        view! { <Empty icon="layers" title=t(l, "editor.no_tracks") text=t(l, "editor.no_tracks_text") /> }.into_any()
                    } else {
                        view! { <Canvas d=d.clone() mv=a.mv selected=selected creating=creating /> }.into_any()
                    }}
                </section>
                <TracksCard tracks=d.tracks.clone() modules=d.modules.clone() a=a />
            </div>
            <div class="editor-side">{panel}</div>
        </div>
    }
}

#[component]
fn Canvas(
    d: MapAdmin,
    mv: ServerAction<MoveModule>,
    selected: RwSignal<Option<i64>>,
    creating: RwSignal<bool>,
) -> impl IntoView {
    let l = use_lang();
    let g = GEO;
    let tracks: Vec<(i64, String)> = d.tracks.iter().map(|t| (t.id, t.name.clone())).collect();
    let cells = RwSignal::new(
        d.modules
            .iter()
            .map(|m| (m.id, m.track_id, m.x, m.y))
            .collect::<Vec<_>>(),
    );
    let drag = RwSignal::new(None::<Drag>);
    let tracks2 = tracks.clone();
    let lay = Memo::new(move |_| svg::layout(&tracks2, &cells.get(), g));
    let edges = d.edges.clone();
    let gates = d.gates.clone();
    let bg = move || {
        let lay = lay.get();
        let w = lay.w + g.col_w;
        let h = lay.h;
        let mut s = format!(
            r#"<svg class="kmap__svg editor-bg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" aria-hidden="true" xmlns="http://www.w3.org/2000/svg">"#
        );
        for (_, name, top, lh) in &lay.lanes {
            let _ = write!(
                s,
                r#"<rect class="kmap__lane" x="8" y="{top}" width="{}" height="{}" rx="10"/><text class="kmap__lane-label" x="24" y="{}">{}</text>"#,
                w - 16.0,
                lh - 8.0,
                top + 48.0,
                svg::esc(&svg::wrap2(name, 14).0)
            );
        }
        for c in lay.min_col..=lay.max_col + 1 {
            let x = g.x0 + (c - lay.min_col) as f64 * g.col_w;
            let _ = write!(
                s,
                r#"<line class="editor-grid" x1="{x}" y1="28" x2="{x}" y2="{}"/><text class="kmap__gate-label" x="{x}" y="19" text-anchor="middle">{}</text>"#,
                h - 8.0,
                c + 1
            );
        }
        for gt in &gates {
            let x = g.x0 + (gt.at - lay.min_col as f64) * g.col_w;
            let _ = write!(
                s,
                r#"<g class="kmap__gate"><line class="kmap__gate" x1="{x}" y1="22" x2="{x}" y2="{}"/><path class="kmap__gate-flag" d="M{x} 10h9l-3 4 3 4h-9z"/></g>"#,
                h - 12.0
            );
        }
        for (m, p) in &edges {
            if let (Some(a), Some(b)) = (lay.pos.get(p), lay.pos.get(m)) {
                s.push_str(&svg::edge_path(*a, *b, g.r, ""));
            }
        }
        s.push_str("</svg>");
        s
    };
    let size = move || {
        let lay = lay.get();
        format!("width:{}px;height:{}px", lay.w + g.col_w, lay.h)
    };
    let track_ids: Vec<i64> = tracks.iter().map(|t| t.0).collect();
    let save = move |id: i64, track: i64, x: i32, y: i32| {
        cells.update(|v| {
            if let Some(c) = v.iter_mut().find(|c| c.0 == id) {
                c.1 = track;
                c.2 = x;
                c.3 = y;
            }
        });
        mv.dispatch(MoveModule {
            module_id: id,
            track_id: track,
            x,
            y,
        });
    };
    let drop_at = move |id: i64, nx: f64, ny: f64| {
        let lay = lay.get_untracked();
        let col = (((nx - g.x0) / g.col_w).round() as i32 + lay.min_col).clamp(0, 40);
        let mut lane = lay.lanes.first().map(|x| (x.0, x.2)).unwrap_or((0, 0.0));
        for (tid, _, top, h) in &lay.lanes {
            if ny >= *top {
                lane = (*tid, *top);
            }
            if ny < top + h {
                break;
            }
        }
        let sub = (((ny - lane.1) / g.lane_h).floor() as i32).clamp(0, 40);
        save(id, lane.0, col, sub);
    };
    let nodes = d
        .modules
        .iter()
        .map(|m| {
            let id = m.id;
            let title = m.title.clone();
            let xp = m.xp;
            let learners = m.learners;
            let track_ids = track_ids.clone();
            let style = move || {
                let lay = lay.get();
                let (x, y) = lay.pos.get(&id).copied().unwrap_or((0.0, 0.0));
                let (dx, dy) = match drag.get() {
                    Some(dr) if dr.id == id => (dr.dx, dr.dy),
                    _ => (0.0, 0.0),
                };
                format!("left:{}px;top:{}px", x - 60.0 + dx, y - g.r + dy)
            };
            let cls = move || {
                let mut c = String::from("ed-node");
                if selected.get() == Some(id) {
                    c.push_str(" is-selected");
                }
                if drag.get().map(|d| d.id == id && (d.dx.abs() + d.dy.abs()) > 3.0).unwrap_or(false) {
                    c.push_str(" is-dragging");
                }
                c
            };
            let (l1, l2) = svg::wrap2(&title, 22);
            let aria = tf(l, "editor.node_aria", &[&title]);
            view! {
                <button
                    type="button"
                    class=cls
                    style=style
                    data-mid=id.to_string()
                    aria-label=aria
                    aria-pressed=move || (selected.get() == Some(id)).to_string()
                    on:pointerdown=move |ev| {
                        if ev.button() != 0 {
                            return;
                        }
                        #[cfg(feature = "hydrate")]
                        {
                            use leptos::wasm_bindgen::JsCast;
                            if let Some(el) = ev.current_target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) {
                                let _ = el.set_pointer_capture(ev.pointer_id());
                            }
                        }
                        drag.set(Some(Drag { id, sx: ev.client_x() as f64, sy: ev.client_y() as f64, dx: 0.0, dy: 0.0 }));
                    }
                    on:pointermove=move |ev| {
                        if let Some(mut dr) = drag.get_untracked() {
                            if dr.id == id {
                                dr.dx = ev.client_x() as f64 - dr.sx;
                                dr.dy = ev.client_y() as f64 - dr.sy;
                                drag.set(Some(dr));
                            }
                        }
                    }
                    on:pointerup=move |_| {
                        if let Some(dr) = drag.get_untracked() {
                            drag.set(None);
                            if dr.id == id {
                                if dr.dx.abs() + dr.dy.abs() > 6.0 {
                                    let (x, y) = lay.get_untracked().pos.get(&id).copied().unwrap_or((0.0, 0.0));
                                    drop_at(id, x + dr.dx, y + dr.dy);
                                }
                                creating.set(false);
                                selected.set(Some(id));
                            }
                        }
                    }
                    on:pointercancel=move |_| drag.set(None)
                    on:keydown=move |ev| {
                        let key = ev.key();
                        let Some(c) = cells.get_untracked().into_iter().find(|c| c.0 == id) else { return };
                        let ti = track_ids.iter().position(|t| *t == c.1).unwrap_or(0);
                        let next = match key.as_str() {
                            "ArrowLeft" => Some((c.1, (c.2 - 1).max(0), c.3)),
                            "ArrowRight" => Some((c.1, (c.2 + 1).min(40), c.3)),
                            "ArrowUp" if ti > 0 => Some((track_ids[ti - 1], c.2, 0)),
                            "ArrowDown" if ti + 1 < track_ids.len() => Some((track_ids[ti + 1], c.2, 0)),
                            _ => None,
                        };
                        if let Some((tr, x, y)) = next {
                            ev.prevent_default();
                            save(id, tr, x, y);
                            selected.set(Some(id));
                        }
                    }
                >
                    <span class="ed-node__dot" aria-hidden="true">{if learners > 0 { view! { <Icon name="users" class="icon--16" /> }.into_any() } else { view! { <Icon name="grip-vertical" class="icon--16" /> }.into_any() }}</span>
                    <span class="ed-node__title">{l1}{l2.map(|x| view! { <br />{x} })}</span>
                    <span class="ed-node__xp">{format!("{xp} XP")}</span>
                </button>
            }
        })
        .collect_view();
    view! {
        <div class="kmap editor-scroll" tabindex="-1">
            <div class="editor-canvas" style=size>
                <div class="editor-canvas__bg" inner_html=bg></div>
                {nodes}
            </div>
        </div>
        <p class="meta editor-keys">
            <span class="kbd">"←"</span><span class="kbd">"→"</span>" "{t(l, "editor.keys_col")}" "
            <span class="kbd">"↑"</span><span class="kbd">"↓"</span>" "{t(l, "editor.keys_track")}
        </p>
    }
}

#[component]
fn TracksCard(tracks: Vec<TrackDto>, modules: Vec<AdminModule>, a: Acts) -> impl IntoView {
    let l = use_lang();
    let n = tracks.len();
    view! {
        <section class="card" aria-labelledby="h-tracks">
            <div class="card__head"><h2 class="card__title" id="h-tracks">{t(l, "editor.tracks")}</h2><span class="card__sub mono">{n}</span></div>
            <div class="list">
                {tracks.into_iter().enumerate().map(|(i, tr)| {
                    let tid = tr.id;
                    let tname = tr.name.clone();
                    let count = modules.iter().filter(|m| m.track_id == tid).count();
                    view! {
                        <div class="list__row list__row--wrap">
                            <ActionForm action=a.rename attr:class="inline-form grow">
                                <input type="hidden" name="track_id" value=tid.to_string() />
                                <label class="sr-only" for=format!("tr-{tid}")>{t(l, "common.name")}</label>
                                <input class="input input--sm" id=format!("tr-{tid}") name="name" required value=tr.name.clone() />
                                <button class="btn btn--ghost btn--sm" type="submit">{t(l, "common.save")}</button>
                            </ActionForm>
                            <span class="list__end">
                                <span class="meta">{tf(l, "editor.n_modules", &[&count.to_string()])}</span>
                                <button class="btn btn--icon btn--sm" type="button" disabled=i == 0 aria-label=t(l, "common.move_up") on:click=move |_| { a.movetrack.dispatch(MoveTrack { track_id: tid, up: true }); }><Icon name="arrow-up" class="icon--16" /></button>
                                <button class="btn btn--icon btn--sm" type="button" disabled=i + 1 == n aria-label=t(l, "common.move_down") on:click=move |_| { a.movetrack.dispatch(MoveTrack { track_id: tid, up: false }); }><Icon name="arrow-down" class="icon--16" /></button>
                                {(count == 0).then(|| view! { <ConfirmDelete on_confirm=move |_| { a.deltrack.dispatch(DeleteTrack { track_id: tid }); } what=tname.clone() /> })}
                            </span>
                        </div>
                    }
                }).collect_view()}
            </div>
            <ActionError value=a.rename.value() />
            <ActionForm action=a.track attr:class="inline-form mt-4">
                <label class="field grow"><span class="field__label">{t(l, "editor.new_track")}</span><input class="input" name="name" required /></label>
                <button class="btn btn--secondary" type="submit"><Icon name="plus" class="icon--16" />{t(l, "common.add")}</button>
            </ActionForm>
            <ActionError value=a.track.value() />
        </section>
    }
}

fn module_panel(
    l: Lang,
    d: &MapAdmin,
    m: AdminModule,
    a: Acts,
    selected: RwSignal<Option<i64>>,
) -> impl IntoView {
    let mid = m.id;
    let others: Vec<(i64, String)> = d
        .modules
        .iter()
        .filter(|x| x.id != mid && !m.prereqs.iter().any(|p| p.0 == x.id))
        .map(|x| (x.id, x.title.clone()))
        .collect();
    let skills = d.skills.clone();
    let tracks = d.tracks.clone();
    let track_ids: Vec<i64> = tracks.iter().map(|t| t.id).collect();
    let ti = track_ids.iter().position(|t| *t == m.track_id).unwrap_or(0);
    let (mx, mt) = (m.x, m.track_id);
    let up_track = (ti > 0).then(|| track_ids[ti - 1]);
    let down_track = track_ids.get(ti + 1).copied();
    let ck = format!("check.{}", m.check_kind);
    let adding_quiz = RwSignal::new(false);
    let add_kind = RwSignal::new("topic".to_string());
    view! {
        <section class="card editor-panel" aria-labelledby="h-mod">
            <div class="panel-head panel-head--edit">
                <div class="min0">
                    <p class="meta">{format!("{}, {}", m.track, t(l, &ck))}</p>
                    <h2 class="card__title panel-title" id="h-mod">{m.title.clone()}</h2>
                </div>
                <button class="btn btn--icon" type="button" aria-label=t(l, "common.close") on:click=move |_| selected.set(None)><Icon name="x" /></button>
            </div>
            <div class="pos-pad" role="group" aria-label=t(l, "editor.position")>
                <span class="meta">{tf(l, "editor.pos_now", &[&(m.x + 1).to_string(), &m.track])}</span>
                <span class="pos-pad__btns">
                    <button class="btn btn--icon btn--sm" type="button" aria-label=t(l, "editor.move_left") disabled=mx == 0 on:click=move |_| { a.mv.dispatch(MoveModule { module_id: mid, track_id: mt, x: (mx - 1).max(0), y: 0 }); }><Icon name="arrow-left" class="icon--16" /></button>
                    <button class="btn btn--icon btn--sm" type="button" aria-label=t(l, "editor.move_right") on:click=move |_| { a.mv.dispatch(MoveModule { module_id: mid, track_id: mt, x: (mx + 1).min(40), y: 0 }); }><Icon name="arrow-right" class="icon--16" /></button>
                    <button class="btn btn--icon btn--sm" type="button" aria-label=t(l, "editor.move_up") disabled=up_track.is_none() on:click=move |_| { if let Some(tr) = up_track { a.mv.dispatch(MoveModule { module_id: mid, track_id: tr, x: mx, y: 0 }); } }><Icon name="arrow-up" class="icon--16" /></button>
                    <button class="btn btn--icon btn--sm" type="button" aria-label=t(l, "editor.move_down") disabled=down_track.is_none() on:click=move |_| { if let Some(tr) = down_track { a.mv.dispatch(MoveModule { module_id: mid, track_id: tr, x: mx, y: 0 }); } }><Icon name="arrow-down" class="icon--16" /></button>
                </span>
            </div>
            <details class="details" open>
                <summary>{t(l, "editor.details")}<Icon name="chevron-down" class="icon--16" /></summary>
                <ModuleForm action=a.module tracks=tracks.clone() m=Some(m.clone()) />
            </details>
            <details class="details" open>
                <summary>{tf(l, "editor.items_n", &[&m.items.len().to_string()])}<Icon name="chevron-down" class="icon--16" /></summary>
                <ItemsEditor module_id=mid items=m.items.clone() a=a />
                <div class="add-item">
                    <div class="seg seg--wrap" role="group" aria-label=t(l, "editor.item_kind")>
                        {["topic", "material", "practical", "quiz"].into_iter().map(|k| view! {
                            <button class="seg__btn" type="button" aria-pressed=move || (add_kind.get() == k).to_string()
                                on:click=move |_| { add_kind.set(k.to_string()); adding_quiz.set(k == "quiz"); }>{t(l, &format!("item.{k}"))}</button>
                        }).collect_view()}
                    </div>
                    {move || if adding_quiz.get() {
                        view! { <QuizEditor module_id=mid item=None action=a.quiz /> }.into_any()
                    } else {
                        view! {
                            <ActionForm action=a.item attr:class="settings mt-3">
                                <input type="hidden" name="module_id" value=mid.to_string() />
                                <input type="hidden" name="kind" value=add_kind.get() />
                                <label class="field"><span class="field__label">{t(l, "editor.item_title")}</span><input class="input" name="title" required /></label>
                                <label class="field"><span class="field__label">{t(l, "editor.item_body")}</span><textarea class="textarea" name="body" rows="2"></textarea></label>
                                <label class="field"><span class="field__label">{t(l, "editor.item_url")}</span><input class="input" name="url" type="url" inputmode="url" placeholder="https://" /></label>
                                <ActionError value=a.item.value() />
                                <div><button class="btn btn--secondary btn--sm" type="submit"><Icon name="plus" class="icon--16" />{t(l, "editor.add_item")}</button></div>
                            </ActionForm>
                        }.into_any()
                    }}
                </div>
            </details>
            <details class="details">
                <summary>{tf(l, "editor.prereqs_n", &[&m.prereqs.len().to_string()])}<Icon name="chevron-down" class="icon--16" /></summary>
                <ul class="chips">
                    {m.prereqs.iter().map(|(pid, title)| {
                        let pid = *pid;
                        view! {
                            <li class="chip">{title.clone()}
                                <button type="button" class="chip__x" aria-label=format!("{}: {title}", t(l, "common.remove"))
                                    on:click=move |_| { a.unpre.dispatch(RemovePrereq { module_id: mid, prereq_id: pid }); }><Icon name="x" class="icon--16" /></button>
                            </li>
                        }
                    }).collect_view()}
                </ul>
                <ActionForm action=a.pre attr:class="inline-form mt-3">
                    <input type="hidden" name="module_id" value=mid.to_string() />
                    <label class="field grow"><span class="field__label">{t(l, "editor.add_prereq")}</span>
                        <span class="select-wrap">
                            <select class="select" name="prereq_id">
                                {others.into_iter().map(|(id, title)| view! { <option value=id.to_string()>{title}</option> }).collect_view()}
                            </select>
                            <Icon name="chevron-down" class="icon--16" />
                        </span>
                    </label>
                    <button class="btn btn--secondary" type="submit">{t(l, "common.add")}</button>
                </ActionForm>
                <ActionError value=a.pre.value() />
            </details>
            <details class="details">
                <summary>{t(l, "editor.skill_weights")}<Icon name="chevron-down" class="icon--16" /></summary>
                <ul class="skill-weights skill-weights--edit">
                    {skills.into_iter().map(|s| {
                        let sid = s.id;
                        let cur = m.skill_weights.iter().find(|w| w.0 == sid).map(|w| w.2).unwrap_or(0.0);
                        view! {
                            <li>
                                <span>{s.name.clone()}</span>
                                <span class="progress progress--thin"><span class="progress__fill" style=format!("--p:{:.0}", cur * 100.0)></span></span>
                                <span class="select-wrap select-wrap--sm">
                                    <select class="select select--sm" aria-label=s.name.clone() on:change=move |ev| {
                                        a.weight.dispatch(SetSkillWeight { module_id: mid, skill_id: sid, weight: event_target_value(&ev) });
                                    }>
                                        {[0.0, 0.1, 0.2, 0.25, 0.3, 0.4, 0.5, 0.6, 0.7, 0.75, 0.8, 0.9, 1.0].into_iter().map(|v| view! {
                                            <option value=format!("{v}") selected=(cur - v).abs() < 0.001>{format!("{:.0}%", v * 100.0)}</option>
                                        }).collect_view()}
                                    </select>
                                </span>
                            </li>
                        }
                    }).collect_view()}
                </ul>
                <ActionError value=a.weight.value() />
            </details>
            <div class="danger-zone">
                {if m.learners > 0 {
                    view! { <p class="meta">{tf(l, "editor.in_use", &[&m.learners.to_string()])}</p> }.into_any()
                } else {
                    view! { <ConfirmDelete on_confirm=move |_| { a.delmod.dispatch(DeleteModule { module_id: mid }); } label_key="editor.delete_module" what=m.title.clone() /> }.into_any()
                }}
            </div>
        </section>
    }
}

#[component]
fn ItemsEditor(module_id: i64, items: Vec<AdminItem>, a: Acts) -> impl IntoView {
    let l = use_lang();
    let n = items.len();
    let editing = RwSignal::new(None::<i64>);
    if items.is_empty() {
        return view! { <p class="meta">{t(l, "editor.no_items")}</p> }.into_any();
    }
    view! {
        <ol class="items-edit">
            {items.into_iter().enumerate().map(|(i, it)| {
                let iid = it.id;
                let kind_key = format!("item.{}", it.kind);
                let it2 = it.clone();
                view! {
                    <li class="items-edit__row">
                        <div class="items-edit__line">
                            <span class="badge">{t(l, &kind_key)}</span>
                            <span class="items-edit__title">{it.title.clone()}</span>
                            <span class="items-edit__btns">
                                <button class="btn btn--icon btn--sm" type="button" disabled=i == 0 aria-label=t(l, "common.move_up") on:click=move |_| { a.mv_item.dispatch(MoveItem { item_id: iid, up: true }); }><Icon name="arrow-up" class="icon--16" /></button>
                                <button class="btn btn--icon btn--sm" type="button" disabled=i + 1 == n aria-label=t(l, "common.move_down") on:click=move |_| { a.mv_item.dispatch(MoveItem { item_id: iid, up: false }); }><Icon name="arrow-down" class="icon--16" /></button>
                                <button class="btn btn--icon btn--sm" type="button" aria-label=t(l, "common.edit") aria-expanded=move || (editing.get() == Some(iid)).to_string()
                                    on:click=move |_| editing.set(if editing.get_untracked() == Some(iid) { None } else { Some(iid) })><Icon name="pencil" class="icon--16" /></button>
                                <ConfirmDelete on_confirm=move |_| { a.unitem.dispatch(RemoveItem { item_id: iid }); } what=it.title.clone() />
                            </span>
                        </div>
                        {move || (editing.get() == Some(iid)).then(|| {
                            let it = it2.clone();
                            if it.kind == "quiz" {
                                view! { <QuizEditor module_id=module_id item=Some(it) action=a.quiz /> }.into_any()
                            } else {
                                view! {
                                    <ActionForm action=a.upd_item attr:class="settings mt-3">
                                        <input type="hidden" name="item_id" value=iid.to_string() />
                                        <label class="field"><span class="field__label">{t(l, "editor.item_title")}</span><input class="input" name="title" required value=it.title.clone() /></label>
                                        <label class="field"><span class="field__label">{t(l, "editor.item_body")}</span><textarea class="textarea" name="body" rows="3">{it.body.clone()}</textarea></label>
                                        <label class="field"><span class="field__label">{t(l, "editor.item_url")}</span><input class="input" name="url" type="url" placeholder="https://" value=it.url.clone().unwrap_or_default() /></label>
                                        <ActionError value=a.upd_item.value() />
                                        <div><button class="btn btn--primary btn--sm" type="submit">{t(l, "common.save")}</button></div>
                                    </ActionForm>
                                }.into_any()
                            }
                        })}
                    </li>
                }
            }).collect_view()}
        </ol>
        <ActionError value=a.unitem.value() />
        <ActionError value=a.mv_item.value() />
    }
    .into_any()
}

/// Quiz question editor: question, options (add, remove, reorder) and the
/// right answer marked with a radio button. Saved as JSON.
#[component]
fn QuizEditor(
    module_id: i64,
    item: Option<AdminItem>,
    action: ServerAction<SaveQuizItem>,
) -> impl IntoView {
    let l = use_lang();
    let item_id = item.as_ref().map(|i| i.id);
    let question = RwSignal::new(item.as_ref().map(|i| i.title.clone()).unwrap_or_default());
    let start_opts = item
        .as_ref()
        .map(|i| i.options.clone())
        .filter(|o| o.len() >= 2)
        .unwrap_or_else(|| vec![String::new(), String::new()]);
    // options carry a stable key so inputs keep focus while editing
    let opts = RwSignal::new(
        start_opts
            .into_iter()
            .enumerate()
            .map(|(i, o)| (i as u32, o))
            .collect::<Vec<_>>(),
    );
    let next_key = RwSignal::new(100u32);
    let answer = RwSignal::new(item.as_ref().and_then(|i| i.answer).unwrap_or(0));
    let group = format!("ans-{}-{}", module_id, item_id.unwrap_or(0));
    let save = move |_| {
        action.dispatch(SaveQuizItem {
            module_id,
            item_id,
            question: question.get_untracked(),
            options: opts.get_untracked().into_iter().map(|o| o.1).collect(),
            answer: answer.get_untracked(),
        });
    };
    view! {
        <div class="quiz-editor">
            <label class="field">
                <span class="field__label">{t(l, "quiz.question")}</span>
                <input class="input" prop:value=move || question.get() on:input=move |ev| question.set(event_target_value(&ev)) />
            </label>
            <fieldset class="quiz-editor__opts">
                <legend class="field__label">{t(l, "quiz.options")}</legend>
                <For
                    each={move || opts.get().into_iter().enumerate().collect::<Vec<_>>()}
                    key={|(i, o)| (*i, o.0)}
                    children=move |(i, (k, text))| {
                        let group = group.clone();
                        view! {
                            <div class="quiz-opt">
                                <label class="quiz-opt__right" title=t(l, "quiz.mark_right")>
                                    <input type="radio" name=group checked=move || answer.get() == i on:change=move |_| answer.set(i) />
                                    <span class="sr-only">{tf(l, "quiz.right_n", &[&(i + 1).to_string()])}</span>
                                </label>
                                <input class="input input--sm" aria-label=tf(l, "quiz.option_n", &[&(i + 1).to_string()]) value=text
                                    on:input=move |ev| { let v = event_target_value(&ev); opts.update(|o| { if let Some(x) = o.iter_mut().find(|x| x.0 == k) { x.1 = v; } }); } />
                                <button class="btn btn--icon btn--sm" type="button" aria-label=t(l, "common.move_up") disabled=move || i == 0
                                    on:click=move |_| { opts.update(|o| { if i > 0 { o.swap(i, i - 1); } }); answer.update(|a| { if *a == i { *a = i - 1 } else if *a == i - 1 { *a = i } }); }><Icon name="arrow-up" class="icon--16" /></button>
                                <button class="btn btn--icon btn--sm" type="button" aria-label=t(l, "common.move_down") disabled={move || i + 1 >= opts.get().len()}
                                    on:click=move |_| { let n = opts.get_untracked().len(); if i + 1 < n { opts.update(|o| o.swap(i, i + 1)); answer.update(|a| { if *a == i { *a = i + 1 } else if *a == i + 1 { *a = i } }); } }><Icon name="arrow-down" class="icon--16" /></button>
                                <button class="btn btn--icon btn--sm" type="button" aria-label=t(l, "common.remove") disabled={move || opts.get().len() <= 2}
                                    on:click=move |_| { opts.update(|o| { if o.len() > 2 { o.remove(i); } }); answer.update(|a| { if *a >= i && *a > 0 { *a -= 1 } }); }><Icon name="x" class="icon--16" /></button>
                            </div>
                        }
                    }
                />
            </fieldset>
            <p class="field__hint">{t(l, "quiz.hint")}</p>
            <div class="actions mt-3">
                <button class="btn btn--ghost btn--sm" type="button" disabled={move || opts.get().len() >= 10}
                    on:click=move |_| { let k = next_key.get_untracked(); next_key.set(k + 1); opts.update(|o| o.push((k, String::new()))); }>
                    <Icon name="plus" class="icon--16" />{t(l, "quiz.add_option")}
                </button>
                <button class="btn btn--primary btn--sm" type="button" on:click=save>{t(l, "quiz.save")}</button>
            </div>
            <ActionError value=action.value() />
        </div>
    }
}

#[component]
fn ModuleForm(
    action: ServerAction<SaveModule>,
    tracks: Vec<TrackDto>,
    m: Option<AdminModule>,
) -> impl IntoView {
    let l = use_lang();
    let id = m.as_ref().map(|m| m.id.to_string()).unwrap_or_default();
    let cur_track = m.as_ref().map(|m| m.track_id).unwrap_or(0);
    let check = m
        .as_ref()
        .map(|m| m.check_kind.clone())
        .unwrap_or_else(|| "none".into());
    view! {
        <ActionForm action=action attr:class="settings mt-3">
            <input type="hidden" name="module_id" value=id />
            <label class="field"><span class="field__label">{t(l, "editor.title_f")}</span><input class="input" name="title" required value=m.as_ref().map(|m| m.title.clone()).unwrap_or_default() /></label>
            <label class="field"><span class="field__label">{t(l, "editor.summary")}</span><textarea class="textarea" name="summary" rows="2">{m.as_ref().map(|m| m.summary.clone()).unwrap_or_default()}</textarea></label>
            <div class="settings__row">
                <label class="field"><span class="field__label">{t(l, "editor.track")}</span>
                    <span class="select-wrap">
                        <select class="select" name="track_id">
                            {tracks.into_iter().map(|tr| view! { <option value=tr.id.to_string() selected=tr.id == cur_track>{tr.name}</option> }).collect_view()}
                        </select>
                        <Icon name="chevron-down" class="icon--16" />
                    </span>
                </label>
                <label class="field"><span class="field__label">{t(l, "editor.check")}</span>
                    <span class="select-wrap">
                        <select class="select" name="check_kind">
                            {["none", "quiz", "practical"].into_iter().map(|k| view! { <option value=k selected=check == k>{t(l, &format!("check.{k}"))}</option> }).collect_view()}
                        </select>
                        <Icon name="chevron-down" class="icon--16" />
                    </span>
                </label>
            </div>
            <div class="settings__row settings__row--3">
                <label class="field"><span class="field__label">"XP"</span><input class="input" name="xp" type="number" min="0" max="10000" value=m.as_ref().map(|m| m.xp).unwrap_or(100).to_string() /></label>
                <label class="field"><span class="field__label">{t(l, "editor.col")}</span><input class="input" name="x" type="number" min="0" max="40" value=m.as_ref().map(|m| m.x).unwrap_or(0).to_string() /></label>
                <label class="field"><span class="field__label">{t(l, "editor.row")}</span><input class="input" name="y" type="number" min="0" max="40" value=m.as_ref().map(|m| m.y).unwrap_or(0).to_string() /></label>
            </div>
            <ActionError value=action.value() />
            <div><button class="btn btn--primary btn--sm" type="submit">{t(l, "common.save")}</button></div>
        </ActionForm>
    }
}
