//! SVG builders for the knowledge map and the skill radar. Pure string output,
//! identical on server and client, inserted with `inner_html`.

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

pub const CELL_W: i32 = 212;
pub const CELL_H: i32 = 96;
pub const NODE_W: i32 = 182;
pub const NODE_H: i32 = 66;
const PAD: i32 = 16;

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

/// Knowledge map: nodes at grid positions, edges from prerequisite to module.
/// `labels` gives the accessible state names (done/open/...).
pub fn map_svg(d: &MapData, labels: &HashMap<String, String>, xp_label: &str) -> String {
    let max_x = d.modules.iter().map(|m| m.x).max().unwrap_or(0);
    let max_y = d.modules.iter().map(|m| m.y).max().unwrap_or(0);
    let w = PAD * 2 + max_x * CELL_W + NODE_W;
    let h = PAD * 2 + max_y * CELL_H + NODE_H;
    let pos: HashMap<i64, (i32, i32)> = d
        .modules
        .iter()
        .map(|m| (m.id, (PAD + m.x * CELL_W, PAD + m.y * CELL_H)))
        .collect();
    let track_idx: HashMap<i64, String> =
        d.tracks.iter().map(|t| (t.id, t.color.clone())).collect();
    let mut s = String::new();
    let _ = write!(
        s,
        r#"<svg class="kmap" viewBox="0 0 {w} {h}" width="{w}" height="{h}" role="img" aria-label="map" xmlns="http://www.w3.org/2000/svg">"#
    );
    s.push_str(r#"<g class="edges">"#);
    for (m, p) in &d.edges {
        if let (Some(a), Some(b)) = (pos.get(p), pos.get(m)) {
            let (x1, y1) = (a.0 + NODE_W, a.1 + NODE_H / 2);
            let (x2, y2) = (b.0, b.1 + NODE_H / 2);
            let (c1, c2) = if x2 > x1 {
                let dx = (x2 - x1) / 2;
                ((x1 + dx, y1), (x2 - dx, y2))
            } else {
                ((x1 + 40, y1), (x2 - 40, y2))
            };
            let done = d.modules.iter().any(|x| x.id == *p && x.state == "done");
            let _ = write!(
                s,
                r#"<path class="edge{}" d="M{x1},{y1} C{},{} {},{} {x2},{y2}"/>"#,
                if done { " edge-done" } else { "" },
                c1.0,
                c1.1,
                c2.0,
                c2.1
            );
        }
    }
    s.push_str("</g>");
    for m in &d.modules {
        let (x, y) = pos[&m.id];
        let (l1, l2) = wrap2(&m.title, 20);
        let color = track_idx
            .get(&m.track_id)
            .cloned()
            .unwrap_or_else(|| "a".into());
        let state_label = labels
            .get(&m.state)
            .cloned()
            .unwrap_or_else(|| m.state.clone());
        let title = format!("{}: {}, {} {}", m.title, state_label, m.xp, xp_label);
        let locked = m.state == "locked";
        if locked {
            let _ = write!(
                s,
                r#"<g class="node st-{} tr-{}" transform="translate({x},{y})">"#,
                m.state,
                esc(&color)
            );
        } else {
            let _ = write!(
                s,
                r#"<a href="/modules/{}" class="node st-{} tr-{}" transform="translate({x},{y})">"#,
                m.id,
                m.state,
                esc(&color)
            );
        }
        let _ = write!(s, "<title>{}</title>", esc(&title));
        let _ = write!(
            s,
            r#"<rect class="nbox" width="{NODE_W}" height="{NODE_H}" rx="10"/>"#
        );
        let _ = write!(
            s,
            r#"<rect class="nbar" width="6" height="{NODE_H}" rx="3"/>"#
        );
        let two = l2.is_some();
        let ty = if two { 22 } else { 28 };
        let _ = write!(s, r#"<text class="nt" x="16" y="{ty}">{}</text>"#, esc(&l1));
        if let Some(l2) = l2 {
            let _ = write!(
                s,
                r#"<text class="nt" x="16" y="{}">{}</text>"#,
                ty + 16,
                esc(&l2)
            );
        }
        let _ = write!(
            s,
            r#"<text class="nx" x="16" y="{}">{} {}</text>"#,
            if two { 56 } else { 48 },
            m.xp,
            esc(xp_label)
        );
        s.push_str(if locked { "</g>" } else { "</a>" });
    }
    s.push_str("</svg>");
    s
}

/// Skill radar: one axis per skill, values 0..=100.
pub fn radar_svg(skills: &[SkillScore]) -> String {
    let n = skills.len();
    let size = 300.0;
    let c = size / 2.0;
    let r = 100.0;
    let mut s = String::new();
    let _ = write!(
        s,
        r#"<svg class="radar" viewBox="0 0 {size} {size}" role="img" aria-label="radar" xmlns="http://www.w3.org/2000/svg">"#
    );
    if n < 3 {
        s.push_str("</svg>");
        return s;
    }
    let pt = |i: usize, v: f64| {
        let a = std::f64::consts::TAU * i as f64 / n as f64 - std::f64::consts::FRAC_PI_2;
        (c + r * v * a.cos(), c + r * v * a.sin())
    };
    for ring in [0.25, 0.5, 0.75, 1.0] {
        let pts: Vec<String> = (0..n)
            .map(|i| pt(i, ring))
            .map(|(x, y)| format!("{x:.1},{y:.1}"))
            .collect();
        let _ = write!(s, r#"<polygon class="ring" points="{}"/>"#, pts.join(" "));
    }
    for i in 0..n {
        let (x, y) = pt(i, 1.0);
        let _ = write!(
            s,
            r#"<line class="axis" x1="{c}" y1="{c}" x2="{x:.1}" y2="{y:.1}"/>"#
        );
    }
    let pts: Vec<String> = skills
        .iter()
        .enumerate()
        .map(|(i, k)| pt(i, (k.value / 100.0).clamp(0.0, 1.0)))
        .map(|(x, y)| format!("{x:.1},{y:.1}"))
        .collect();
    let _ = write!(s, r#"<polygon class="area" points="{}"/>"#, pts.join(" "));
    for (i, k) in skills.iter().enumerate() {
        let (x, y) = pt(i, 1.22);
        let anchor = if (x - c).abs() < 5.0 {
            "middle"
        } else if x > c {
            "start"
        } else {
            "end"
        };
        let _ = write!(
            s,
            r#"<text class="lbl" x="{x:.1}" y="{:.1}" text-anchor="{anchor}">{} {:.0}</text>"#,
            y + 4.0,
            esc(&k.name),
            k.value
        );
    }
    s.push_str("</svg>");
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{MapModule, TrackDto};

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

    #[test]
    fn map_has_links_only_for_unlocked() {
        let m = |id, state: &str, x| MapModule {
            id,
            track_id: 1,
            title: format!("M<{id}>"),
            x,
            y: 0,
            xp: 100,
            state: state.into(),
            check_kind: "none".into(),
        };
        let d = MapData {
            tracks: vec![TrackDto {
                id: 1,
                name: "T".into(),
                color: "a".into(),
                position: 0,
            }],
            modules: vec![m(1, "done", 0), m(2, "locked", 1)],
            edges: vec![(2, 1)],
            personal: true,
            xp: 100,
            xp_total: 200,
        };
        let s = map_svg(&d, &HashMap::new(), "XP");
        assert!(s.contains(r#"href="/modules/1""#));
        assert!(!s.contains(r#"href="/modules/2""#));
        assert!(s.contains("edge-done"));
        assert!(s.contains("M&lt;1&gt;"));
        assert!(!s.contains("M<1>"));
    }

    #[test]
    fn radar_points() {
        let sk: Vec<SkillScore> = (0..6)
            .map(|i| SkillScore {
                name: format!("S{i}"),
                value: 50.0,
            })
            .collect();
        let s = radar_svg(&sk);
        assert_eq!(s.matches("<polygon").count(), 5);
        assert!(s.contains("S5 50"));
        assert!(radar_svg(&sk[..2]).ends_with("</svg>"));
    }
}
