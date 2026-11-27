//! SVG builders: the knowledge map (lanes per track, round nodes, gates),
//! the signature ring and the skill radar. Pure string output, identical on
//! server and client, inserted with `inner_html`. Geometry follows the design
//! system's `kmap()`, `ring()` and `radar()` (munsifim-design/src/lib.mjs).

use crate::types::{MapData, SkillScore};
use std::collections::HashMap;
use std::fmt::Write;

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Signature progress ring: starts at 12 o'clock and runs clockwise.
pub fn ring(p: i32, size: u32, stroke: u32, label: bool, time: bool, title: &str) -> String {
    let r = (size as f64 - stroke as f64) / 2.0;
    let c = size as f64 / 2.0;
    let title = if title.is_empty() {
        format!("{p}%")
    } else {
        title.to_string()
    };
    let mut s = format!(
        r#"<svg class="ring{}" style="--size:{size}px" viewBox="0 0 {size} {size}" role="img" aria-label="{}"><circle class="ring__track" cx="{c}" cy="{c}" r="{r}" stroke-width="{stroke}"/><circle class="ring__arc" cx="{c}" cy="{c}" r="{r}" stroke-width="{stroke}" pathLength="100" stroke-dasharray="{p} 100" transform="rotate(-90 {c} {c})"/>"#,
        if time { " ring--time" } else { "" },
        esc(&title)
    );
    if label {
        let _ = write!(
            s,
            r#"<text class="ring__label" x="{c}" y="{c}" text-anchor="middle" dominant-baseline="central">{p}%</text>"#
        );
    }
    s.push_str("</svg>");
    s
}

/// Split a title into at most two lines of about `max` characters.
pub fn wrap2(title: &str, max: usize) -> (String, Option<String>) {
    let mut l1 = String::new();
    let mut rest = Vec::new();
    for w in title.split_whitespace() {
        if rest.is_empty() && l1.chars().count() + w.chars().count() < max {
            if !l1.is_empty() {
                l1.push(' ');
            }
            l1.push_str(w);
        } else {
            rest.push(w);
        }
    }
    if l1.is_empty() && !rest.is_empty() {
        l1 = rest.remove(0).to_string();
    }
    if rest.is_empty() {
        return (l1, None);
    }
    let mut l2 = rest.join(" ");
    if l2.chars().count() > max {
        l2 = l2.chars().take(max.saturating_sub(1)).collect::<String>() + "...";
    }
    (l1, Some(l2))
}

/// Map geometry (px in the SVG viewBox).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geo {
    pub x0: f64,
    pub col_w: f64,
    pub y0: f64,
    pub lane_h: f64,
    pub r: f64,
    pub pad_r: f64,
}

pub const GEO: Geo = Geo {
    x0: 150.0,
    col_w: 168.0,
    y0: 84.0,
    lane_h: 124.0,
    r: 20.0,
    pad_r: 80.0,
};

/// Layout of the map: lanes (track id, name, top y, height), node centres,
/// width and height. Modules sharing a lane and a column stack in sub-rows.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub lanes: Vec<(i64, String, f64, f64)>,
    pub pos: HashMap<i64, (f64, f64)>,
    pub w: f64,
    pub h: f64,
    pub min_col: i32,
    pub max_col: i32,
}

/// Lay out modules: `cells` = (id, track id, column, order within cell).
pub fn layout(tracks: &[(i64, String)], cells: &[(i64, i64, i32, i32)], g: Geo) -> Layout {
    let min_col = cells.iter().map(|c| c.2).min().unwrap_or(0).min(0);
    let max_col = cells
        .iter()
        .map(|c| c.2)
        .max()
        .unwrap_or(0)
        .max(min_col + 2);
    let mut lanes = Vec::new();
    let mut pos = HashMap::new();
    let mut top = g.y0 - 44.0;
    for (tid, name) in tracks {
        let mut mine: Vec<&(i64, i64, i32, i32)> = cells.iter().filter(|c| c.1 == *tid).collect();
        mine.sort_by_key(|c| (c.2, c.3, c.0));
        let mut sub: HashMap<i32, i32> = HashMap::new();
        let mut rows = 1;
        for c in &mine {
            let k = sub.entry(c.2).or_insert(0);
            let x = g.x0 + (c.2 - min_col) as f64 * g.col_w;
            let y = top + 44.0 + *k as f64 * g.lane_h;
            pos.insert(c.0, (x, y));
            *k += 1;
            rows = rows.max(*k);
        }
        let h = rows as f64 * g.lane_h;
        lanes.push((*tid, name.clone(), top, h));
        top += h;
    }
    let w = g.x0 + (max_col - min_col) as f64 * g.col_w + g.pad_r;
    let h = top + 12.0;
    Layout {
        lanes,
        pos,
        w,
        h: h.max(g.y0 + 88.0),
        min_col,
        max_col,
    }
}

/// Labels the map needs in the user's language.
pub struct MapText<'a> {
    pub label: &'a str,
    pub xp: &'a str,
    /// state code -> words for screen readers
    pub states: &'a HashMap<String, String>,
}

/// Map our module states onto the design's node states.
pub fn map_state(s: &str) -> &'static str {
    match s {
        "done" => "done",
        "in_progress" => "current",
        "pending" => "review",
        "locked" => "locked",
        _ => "open",
    }
}

/// Knowledge map. Unlocked nodes are links to the module page (`link`), the
/// selected node gets a second ring. Lanes per track, gates as dashed lines.
pub fn kmap(d: &MapData, txt: &MapText, selected: Option<i64>, link: bool) -> String {
    let g = GEO;
    let tracks: Vec<(i64, String)> = d.tracks.iter().map(|t| (t.id, t.name.clone())).collect();
    let cells: Vec<(i64, i64, i32, i32)> = d
        .modules
        .iter()
        .map(|m| (m.id, m.track_id, m.x, m.y))
        .collect();
    let lay = layout(&tracks, &cells, g);
    let (w, h) = (lay.w, lay.h);
    let st: HashMap<i64, &str> = d
        .modules
        .iter()
        .map(|m| (m.id, map_state(&m.state)))
        .collect();
    let mut s = String::new();
    let _ = write!(
        s,
        r#"<svg class="kmap__svg" viewBox="0 0 {w} {h}" style="min-width:{}px" role="group" aria-label="{}" xmlns="http://www.w3.org/2000/svg">"#,
        (w * 0.82).round(),
        esc(txt.label)
    );
    for (_, name, top, lh) in &lay.lanes {
        let _ = write!(
            s,
            r#"<rect class="kmap__lane" x="8" y="{top}" width="{}" height="{}" rx="10"/><text class="kmap__lane-label" x="24" y="{}">{}</text>"#,
            w - 16.0,
            lh - 8.0,
            top + 48.0,
            esc(&wrap2(name, 14).0)
        );
    }
    for gt in &d.gates {
        if gt.at < lay.min_col as f64 - 0.5 || gt.at > lay.max_col as f64 + 0.6 {
            continue;
        }
        let x = g.x0 + (gt.at - lay.min_col as f64) * g.col_w;
        let end = x + 14.0 + gt.title.chars().count() as f64 * 7.0 > w;
        let _ = write!(
            s,
            r#"<g class="kmap__gate{}"><line class="kmap__gate" x1="{x}" y1="22" x2="{x}" y2="{}"/><path class="kmap__gate-flag" d="M{x} 10h9l-3 4 3 4h-9z"/><text class="kmap__gate-label" x="{}" y="19"{}>{}</text></g>"#,
            if gt.passed { " kmap__gate--passed" } else { "" },
            h - 12.0,
            if end { x - 6.0 } else { x + 14.0 },
            if end { r#" text-anchor="end""# } else { "" },
            esc(&gt.title)
        );
    }
    for (m, p) in &d.edges {
        let (Some(a), Some(b)) = (lay.pos.get(p), lay.pos.get(m)) else {
            continue;
        };
        let (sa, sb) = (
            st.get(p).copied().unwrap_or(""),
            st.get(m).copied().unwrap_or(""),
        );
        let cls = if sa == "done" && (sb == "done" || sb == "current") {
            " kmap__edge--done"
        } else if sb == "locked" {
            " kmap__edge--locked"
        } else {
            ""
        };
        s.push_str(&edge_path(*a, *b, g.r, cls));
    }
    for m in &d.modules {
        let Some(&(x, y)) = lay.pos.get(&m.id) else {
            continue;
        };
        let state = map_state(&m.state);
        let pc = (m.progress * 100.0).round() as i32;
        let words = txt.states.get(&m.state).cloned().unwrap_or_default();
        let aria = if state == "current" {
            format!("{}, {words}, {pc}%", m.title)
        } else {
            format!("{}, {words}", m.title)
        };
        let sel = selected == Some(m.id);
        let sel_attr = if sel { r#" aria-selected="true""# } else { "" };
        if link && state != "locked" {
            let _ = write!(
                s,
                r#"<a class="kmap__node kmap__node--{state}" href="/modules/{}" data-mid="{}" aria-label="{}"{sel_attr}>"#,
                m.id,
                m.id,
                esc(&aria)
            );
        } else {
            let _ = write!(
                s,
                r#"<g class="kmap__node kmap__node--{state}" tabindex="0" role="button" data-mid="{}" aria-label="{}"{sel_attr}>"#,
                m.id,
                esc(&aria)
            );
        }
        s.push_str(&node_body(x, y, g.r, state, pc, sel));
        let (l1, l2) = wrap2(&m.title, 22);
        let ty = y + g.r + 18.0;
        let _ = write!(
            s,
            r#"<text class="kmap__title" x="{x}" y="{ty}" text-anchor="middle">{}</text>"#,
            esc(&l1)
        );
        let mut xy = ty + 15.0;
        if let Some(l2) = l2 {
            let _ = write!(
                s,
                r#"<text class="kmap__title" x="{x}" y="{xy}" text-anchor="middle">{}</text>"#,
                esc(&l2)
            );
            xy += 15.0;
        }
        let _ = write!(
            s,
            r#"<text class="kmap__xp" x="{x}" y="{xy}" text-anchor="middle">{} {}</text>"#,
            m.xp,
            esc(txt.xp)
        );
        s.push_str(if link && state != "locked" {
            "</a>"
        } else {
            "</g>"
        });
    }
    s.push_str("</svg>");
    s
}

/// Curved hairline from a prerequisite (`a`) to a module (`b`).
pub fn edge_path(a: (f64, f64), b: (f64, f64), r: f64, cls: &str) -> String {
    let forward = b.0 > a.0 + 1.0;
    let (x1, x2) = if forward {
        (a.0 + r, b.0 - r)
    } else {
        (a.0 + r, b.0 + r)
    };
    let mx = if forward { (x1 + x2) / 2.0 } else { x1 + 48.0 };
    format!(
        r#"<path class="kmap__edge{cls}" d="M{x1} {}C{mx} {} {mx} {} {x2} {}"/>"#,
        a.1, a.1, b.1, b.1
    )
}

/// Circle, progress arc and glyph of one node.
pub fn node_body(x: f64, y: f64, r: f64, state: &str, pc: i32, sel: bool) -> String {
    let mut s = String::new();
    if sel {
        let _ = write!(
            s,
            r#"<circle class="kmap__sel" cx="{x}" cy="{y}" r="{}"/>"#,
            r + 7.0
        );
    }
    let _ = write!(
        s,
        r#"<circle class="kmap__node-bg" cx="{x}" cy="{y}" r="{r}"/>"#
    );
    match state {
        "current" => {
            let _ = write!(
                s,
                r#"<circle class="kmap__arc" cx="{x}" cy="{y}" r="{r}" pathLength="100" stroke-dasharray="{pc} 100" transform="rotate(-90 {x} {y})"/><text class="kmap__xp kmap__pct" x="{x}" y="{y}" text-anchor="middle" dominant-baseline="central">{pc}%</text>"#
            );
        }
        "done" => {
            let _ = write!(
                s,
                r#"<path class="kmap__glyph" transform="translate({} {}) scale(.6)" stroke-width="3" d="M20 6 9 17l-5-5"/>"#,
                x - 7.2,
                y - 7.2
            );
        }
        "locked" => {
            let _ = write!(
                s,
                r#"<g class="kmap__glyph" transform="translate({} {}) scale(.55)" stroke-width="3"><rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/></g>"#,
                x - 6.6,
                y - 7.0
            );
        }
        "review" => {
            let _ = write!(
                s,
                r#"<g class="kmap__glyph" transform="translate({} {}) scale(.6)" stroke-width="2.6"><circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/></g>"#,
                x - 7.2,
                y - 7.2
            );
        }
        _ => {
            let _ = write!(
                s,
                r#"<path class="kmap__glyph" transform="translate({} {}) scale(.5)" stroke-width="3.2" d="M9 6l6 6-6 6"/>"#,
                x - 6.0,
                y - 6.0
            );
        }
    }
    s
}

/// Skill radar: one axis per skill, values 0..=100, labels in two lines
/// (name, value) outside the web; `reference` is an optional dashed line.
pub fn radar(skills: &[SkillScore], reference: Option<&[f64]>, label: &str) -> String {
    let n = skills.len();
    let rr = 92.0;
    let w = (2.0 * (1.06 * rr + 92.0_f64)).round();
    let h = (2.0 * rr * 1.24 + 56.0_f64).round();
    let (cx, cy) = (w / 2.0, h / 2.0 + 2.0);
    let mut s = String::new();
    let _ = write!(
        s,
        r#"<svg class="radar" viewBox="0 0 {w} {h}" role="img" aria-label="{}" xmlns="http://www.w3.org/2000/svg">"#,
        esc(label)
    );
    if n < 3 {
        s.push_str("</svg>");
        return s;
    }
    let pt = |i: usize, v: f64| {
        let a = -std::f64::consts::FRAC_PI_2 + (i as f64 * std::f64::consts::TAU) / n as f64;
        (
            cx + a.cos() * rr * (v / 100.0),
            cy + a.sin() * rr * (v / 100.0),
        )
    };
    let poly = |vals: &[f64]| {
        vals.iter()
            .enumerate()
            .map(|(i, v)| {
                let (x, y) = pt(i, *v);
                format!("{x:.1},{y:.1}")
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    for lv in [25.0, 50.0, 75.0, 100.0] {
        let _ = write!(
            s,
            r#"<polygon class="radar__grid" points="{}"/>"#,
            poly(&vec![lv; n])
        );
    }
    for i in 0..n {
        let (x, y) = pt(i, 100.0);
        let _ = write!(
            s,
            r#"<line class="radar__axis" x1="{cx}" y1="{cy}" x2="{x:.1}" y2="{y:.1}"/>"#
        );
    }
    if let Some(r) = reference {
        let _ = write!(s, r#"<polygon class="radar__ref" points="{}"/>"#, poly(r));
    }
    let vals: Vec<f64> = skills.iter().map(|k| k.value.clamp(0.0, 100.0)).collect();
    let _ = write!(
        s,
        r#"<polygon class="radar__shape" points="{}"/>"#,
        poly(&vals)
    );
    for v in vals.iter().enumerate() {
        let (x, y) = pt(v.0, *v.1);
        let _ = write!(
            s,
            r#"<circle class="radar__point" cx="{x:.1}" cy="{y:.1}" r="3.5"/>"#
        );
    }
    for (i, k) in skills.iter().enumerate() {
        let (x, y) = pt(i, 116.0);
        let anchor = if (x - cx).abs() < 4.0 {
            "middle"
        } else if x > cx {
            "start"
        } else {
            "end"
        };
        let y0 = if y < cy - rr * 0.9 {
            y - 22.0
        } else if y > cy + rr * 0.9 {
            y + 6.0
        } else {
            y - 8.0
        };
        let _ = write!(
            s,
            r#"<text class="radar__label" x="{x:.1}" y="{y0:.1}" text-anchor="{anchor}" dominant-baseline="hanging">{}<tspan class="radar__value" x="{x:.1}" dy="17">{:.0}</tspan></text>"#,
            esc(&wrap2(&k.name, 16).0),
            k.value
        );
    }
    s.push_str("</svg>");
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{MapGate, MapModule, TrackDto};

    #[test]
    fn escaping() {
        assert_eq!(
            esc("<a href=\"x\">&'"),
            "&lt;a href=&quot;x&quot;&gt;&amp;&#39;"
        );
    }

    #[test]
    fn wrapping() {
        assert_eq!(wrap2("MVP", 20), ("MVP".into(), None));
        let (a, b) = wrap2("Müştəri müsahibələri və problem təsdiqi", 20);
        assert!(a.chars().count() <= 20);
        assert!(b.is_some());
    }

    fn data() -> MapData {
        let m = |id, track_id, state: &str, x, y| MapModule {
            id,
            track_id,
            title: format!("M<{id}>"),
            x,
            y,
            xp: 100,
            state: state.into(),
            check_kind: "none".into(),
            progress: 0.5,
            summary: String::new(),
        };
        MapData {
            tracks: vec![
                TrackDto {
                    id: 1,
                    name: "T1".into(),
                    color: "a".into(),
                    position: 0,
                },
                TrackDto {
                    id: 2,
                    name: "T2".into(),
                    color: "b".into(),
                    position: 1,
                },
            ],
            modules: vec![
                m(1, 1, "done", 0, 0),
                m(2, 1, "locked", 1, 0),
                m(3, 1, "in_progress", 1, 1),
                m(4, 2, "open", 0, 0),
            ],
            edges: vec![(2, 1), (3, 1)],
            gates: vec![MapGate {
                title: "MVP".into(),
                at: 1.5,
                passed: true,
            }],
            personal: true,
            xp: 100,
            xp_total: 400,
        }
    }

    #[test]
    fn map_lanes_links_and_states() {
        let labels = HashMap::new();
        let txt = MapText {
            label: "map",
            xp: "XP",
            states: &labels,
        };
        let s = kmap(&data(), &txt, Some(3), true);
        assert!(s.contains(r#"href="/modules/1""#));
        assert!(!s.contains(r#"href="/modules/2""#));
        assert_eq!(s.matches("class=\"kmap__lane\"").count(), 2);
        assert!(s.contains("kmap__node--current"));
        assert!(s.contains("kmap__edge--done"));
        assert!(s.contains("kmap__gate--passed"));
        assert!(s.contains("kmap__sel"));
        assert!(s.contains("M&lt;1&gt;"));
        assert!(!s.contains("M<1>"));
    }

    #[test]
    fn layout_stacks_shared_cells() {
        let d = data();
        let tracks: Vec<(i64, String)> = d.tracks.iter().map(|t| (t.id, t.name.clone())).collect();
        let cells: Vec<(i64, i64, i32, i32)> = d
            .modules
            .iter()
            .map(|m| (m.id, m.track_id, m.x, m.y))
            .collect();
        let lay = layout(&tracks, &cells, GEO);
        assert_eq!(lay.pos[&2].0, lay.pos[&3].0);
        assert!(lay.pos[&3].1 > lay.pos[&2].1);
        assert_eq!(lay.lanes[0].3, 2.0 * GEO.lane_h);
        assert!(lay.pos[&4].1 > lay.pos[&3].1);
    }

    #[test]
    fn ring_and_radar() {
        let r = ring(60, 56, 5, true, false, "");
        assert!(r.contains("stroke-dasharray=\"60 100\""));
        assert!(r.contains(">60%<"));
        let sk: Vec<SkillScore> = (0..6)
            .map(|i| SkillScore {
                name: format!("S{i}"),
                value: 50.0,
            })
            .collect();
        let s = radar(&sk, Some(&[40.0; 6]), "r");
        assert_eq!(s.matches("<polygon").count(), 6);
        assert!(s.contains("radar__ref"));
        assert!(radar(&sk[..2], None, "r").ends_with("</svg>"));
    }
}
