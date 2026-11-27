//! Exports: results and scoring history as XLSX (rust_xlsxwriter, pure Rust)
//! and a printable A4 results page (HTML; the browser prints it to PDF).

use super::admin::{history_rows, HistoryQ};
use super::repo::{self, EventRow};
use super::{ApiErr, ApiResult, Coord};
use app::ssr::AppState;
use axum::body::Body;
use axum::extract::State;
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::Response;
use domain::demoday::scoring::{fmt2, Criterion, Results};
use rust_xlsxwriter::{Format, Workbook, XlsxError};

fn xerr(e: XlsxError) -> ApiErr {
    tracing::error!("xlsx: {e}");
    ApiErr::new(StatusCode::INTERNAL_SERVER_ERROR, "err.internal")
}

fn file_name(ev: &EventRow, what: &str) -> String {
    let base: String = ev
        .name
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect();
    format!("{}-{what}", base.trim_matches('_'))
}

fn attachment(bytes: Vec<u8>, mime: &'static str, name: &str, ext: &str) -> Response {
    let mut res = Response::new(Body::from(bytes));
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(mime));
    let ascii: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let disp = format!("attachment; filename=\"{ascii}.{ext}\"");
    if let Ok(v) = HeaderValue::from_str(&disp) {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    res
}

struct Data {
    results: Results,
    criteria: Vec<Criterion>,
    jurors: Vec<repo::JurorRow>,
    teams: Vec<repo::TeamRow>,
    scores: Vec<repo::ScoreDb>,
}

async fn load(st: &AppState, ev: &EventRow) -> ApiResult<Data> {
    let teams = repo::teams(&st.pool, ev.id).await?;
    let criteria = repo::criteria(&st.pool, ev.id).await?;
    let jurors = repo::jurors(&st.pool, ev.id).await?;
    let scores = repo::scores(&st.pool, ev.id, None).await?;
    let results = repo::compute(ev, &teams, &jurors, &criteria, &scores);
    Ok(Data {
        results,
        criteria,
        jurors,
        teams,
        scores,
    })
}

pub async fn results_xlsx(State(st): State<AppState>, c: Coord) -> ApiResult<Response> {
    let d = load(&st, &c.ev).await?;
    let bytes = build_results(&c.ev, &d).map_err(xerr)?;
    Ok(attachment(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &file_name(&c.ev, "neticeler"),
        "xlsx",
    ))
}

fn build_results(ev: &EventRow, d: &Data) -> Result<Vec<u8>, XlsxError> {
    let mut wb = Workbook::new();
    let bold = Format::new().set_bold();
    let num = Format::new().set_num_format("0.00");
    {
        let ws = wb.add_worksheet();
        ws.set_name("Nəticələr")?;
        ws.write_string_with_format(0, 0, &ev.name, &bold)?;
        let mut head = vec!["Yer".to_string(), "Komanda".into(), "Layihə".into()];
        if d.results.include_entry {
            head.push(format!("Giriş balı ({})", d.results.entry_max));
        }
        head.push(format!("DemoDay balı ({})", d.results.demo_max));
        head.push(format!("Yekun ({})", d.results.max_total));
        head.push("Münsif sayı".into());
        head.push("Min".into());
        head.push("Maks".into());
        for c in &d.criteria {
            head.push(format!("{} ({})", c.name, c.max_score));
        }
        for (i, h) in head.iter().enumerate() {
            ws.write_string_with_format(2, i as u16, h, &bold)?;
        }
        for (r, t) in d.results.ranking.iter().enumerate() {
            let row = 3 + r as u32;
            let mut col = 0u16;
            match t.rank {
                Some(k) => ws.write_number(row, col, k as f64)?,
                None => ws.write_string(row, col, "-")?,
            };
            col += 1;
            ws.write_string(row, col, &t.name)?;
            col += 1;
            ws.write_string(row, col, &t.project)?;
            col += 1;
            let opt = |ws: &mut rust_xlsxwriter::Worksheet,
                       col: u16,
                       v: Option<f64>|
             -> Result<(), XlsxError> {
                match v {
                    Some(x) => ws.write_number_with_format(row, col, x, &num).map(|_| ()),
                    None => ws.write_string(row, col, "-").map(|_| ()),
                }
            };
            if d.results.include_entry {
                opt(ws, col, t.entry)?;
                col += 1;
            }
            opt(ws, col, t.demo)?;
            col += 1;
            opt(ws, col, t.score)?;
            col += 1;
            ws.write_number(row, col, t.n as f64)?;
            col += 1;
            opt(ws, col, t.min)?;
            col += 1;
            opt(ws, col, t.max)?;
            col += 1;
            for c in &d.criteria {
                opt(ws, col, t.per_criterion.get(&c.key).copied().flatten())?;
                col += 1;
            }
        }
        ws.set_column_width(1, 26)?;
        ws.set_column_width(2, 30)?;
    }
    {
        let ws = wb.add_worksheet();
        ws.set_name("Matris")?;
        ws.write_string_with_format(0, 0, "Komanda", &bold)?;
        for (i, j) in d.jurors.iter().enumerate() {
            ws.write_string_with_format(0, 1 + i as u16, &j.display_name, &bold)?;
        }
        for (r, t) in d.results.ranking.iter().enumerate() {
            ws.write_string(1 + r as u32, 0, &t.name)?;
            for (i, j) in d.jurors.iter().enumerate() {
                match d
                    .results
                    .matrix
                    .get(&t.team_id)
                    .and_then(|m| m.get(&j.id))
                    .copied()
                    .flatten()
                {
                    Some(v) => ws.write_number(1 + r as u32, 1 + i as u16, v)?,
                    None => ws.write_string(1 + r as u32, 1 + i as u16, "-")?,
                };
            }
        }
        ws.set_column_width(0, 26)?;
    }
    {
        let ws = wb.add_worksheet();
        ws.set_name("Ballar")?;
        let mut head = vec!["Münsif".to_string(), "Komanda".into()];
        for c in &d.criteria {
            head.push(format!("{} ({})", c.name, c.max_score));
        }
        head.extend([
            "Cəm".into(),
            "Qeyd".into(),
            "Rəy etiketləri".into(),
            "Vaxt (UTC)".into(),
        ]);
        for (i, h) in head.iter().enumerate() {
            ws.write_string_with_format(0, i as u16, h, &bold)?;
        }
        for (r, s) in d.scores.iter().enumerate() {
            let row = 1 + r as u32;
            let jn = d
                .jurors
                .iter()
                .find(|j| j.id == s.juror_id)
                .map(|j| j.display_name.as_str())
                .unwrap_or("");
            let tn = d
                .teams
                .iter()
                .find(|t| t.id == s.team_id)
                .map(|t| t.name.as_str())
                .unwrap_or("");
            ws.write_string(row, 0, jn)?;
            ws.write_string(row, 1, tn)?;
            let mut col = 2u16;
            for c in &d.criteria {
                match s.values.get(&c.key) {
                    Some(v) if v.is_finite() => ws.write_number(row, col, *v)?,
                    _ => ws.write_string(row, col, "-")?,
                };
                col += 1;
            }
            match domain::demoday::scoring::juror_total(&s.values, &d.criteria) {
                Some(t) => ws.write_number(row, col, t)?,
                None => ws.write_string(row, col, "-")?,
            };
            ws.write_string(row, col + 1, &s.note)?;
            ws.write_string(row, col + 2, s.tags.join(", "))?;
            ws.write_string(row, col + 3, fmt_time(s.updated_at))?;
        }
    }
    wb.save_to_buffer()
}

pub fn fmt_time(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_default()
}

pub async fn history_xlsx(State(st): State<AppState>, c: Coord) -> ApiResult<Response> {
    let rows = history_rows(
        &st.pool,
        c.ev.id,
        &HistoryQ {
            limit: Some(20000),
            ..Default::default()
        },
    )
    .await?;
    let build = || -> Result<Vec<u8>, XlsxError> {
        let mut wb = Workbook::new();
        let bold = Format::new().set_bold();
        let ws = wb.add_worksheet();
        ws.set_name("Tarixçə")?;
        let head = [
            "Vaxt (UTC)",
            "Münsif",
            "Komanda",
            "Növ",
            "Meyar",
            "Köhnə",
            "Yeni",
            "Cəm",
            "Qeyd",
            "Kim",
        ];
        for (i, h) in head.iter().enumerate() {
            ws.write_string_with_format(0, i as u16, *h, &bold)?;
        }
        let mut row = 1u32;
        for r in rows.iter().rev() {
            let kind = match r.kind.as_str() {
                "submit" => "Göndərildi",
                "update" => "Dəyişdirildi",
                "wipe" => "Ballar silindi",
                "team.delete" => "Komanda silindi",
                "juror.delete" => "Münsif silindi",
                k => k,
            };
            let lines: Vec<Option<&domain::demoday::api::HistoryValue>> = if r.values.is_empty() {
                vec![None]
            } else {
                r.values.iter().map(Some).collect()
            };
            for v in lines {
                ws.write_string(row, 0, fmt_time(r.at))?;
                ws.write_string(row, 1, &r.juror_name)?;
                ws.write_string(row, 2, &r.team_name)?;
                ws.write_string(row, 3, kind)?;
                if let Some(v) = v {
                    ws.write_string(row, 4, &v.name)?;
                    if let Some(p) = v.prev {
                        ws.write_number(row, 5, p)?;
                    }
                    ws.write_number(row, 6, v.v)?;
                } else if let Some(n) = r.count {
                    ws.write_string(row, 4, format!("{n} bal"))?;
                }
                if let Some(t) = r.total {
                    ws.write_number(row, 7, t)?;
                }
                ws.write_string(row, 8, &r.note)?;
                ws.write_string(row, 9, &r.actor_name)?;
                row += 1;
            }
        }
        ws.set_column_width(0, 20)?;
        ws.set_column_width(1, 22)?;
        ws.set_column_width(2, 22)?;
        ws.set_column_width(4, 26)?;
        wb.save_to_buffer()
    };
    let bytes = build().map_err(xerr)?;
    Ok(attachment(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &file_name(&c.ev, "tarixce"),
        "xlsx",
    ))
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// A4 results sheet for printing / "Save as PDF" (with signature lines for jurors).
pub async fn results_html(State(st): State<AppState>, c: Coord) -> ApiResult<Response> {
    let d = load(&st, &c.ev).await?;
    let r = &d.results;
    let mut rows = String::new();
    for t in &r.ranking {
        rows.push_str(&format!(
            "<tr><td>{}</td><td><b>{}</b><br><small>{}</small></td>{}<td>{}</td><td><b>{}</b></td><td>{}</td></tr>",
            t.rank.map(|k| k.to_string()).unwrap_or_else(|| "-".into()),
            esc(&t.name),
            esc(&t.project),
            if r.include_entry {
                format!("<td>{}</td>", fmt2(t.entry))
            } else {
                String::new()
            },
            fmt2(t.demo),
            fmt2(t.score),
            t.n
        ));
    }
    let mut matrix = String::from("<tr><th>Komanda</th>");
    for j in &d.jurors {
        matrix.push_str(&format!("<th>{}</th>", esc(&j.display_name)));
    }
    matrix.push_str("</tr>");
    for t in &r.ranking {
        matrix.push_str(&format!("<tr><td>{}</td>", esc(&t.name)));
        for j in &d.jurors {
            let v = r
                .matrix
                .get(&t.team_id)
                .and_then(|m| m.get(&j.id))
                .copied()
                .flatten();
            matrix.push_str(&format!(
                "<td>{}</td>",
                v.map(|x| format!("{x:.0}")).unwrap_or_else(|| "-".into())
            ));
        }
        matrix.push_str("</tr>");
    }
    let sigs: String = d
        .jurors
        .iter()
        .filter(|j| j.active)
        .map(|j| {
            format!(
                "<div class=\"sig\"><span>{}</span></div>",
                esc(&j.display_name)
            )
        })
        .collect();
    let crit: String = d
        .criteria
        .iter()
        .map(|c| format!("<li>{} ({})</li>", esc(&c.name), c.max_score))
        .collect();
    let html = format!(
        r#"<!DOCTYPE html><html lang="az"><head><meta charset="utf-8"><title>{name}</title>
<link rel="icon" href="/brand/munsif-favicon.svg" type="image/svg+xml"><link rel="stylesheet" href="/style/tokens.css"><style>
@page {{ size: A4; margin: 14mm; }}
body {{ font-family: var(--font-ui); color: #1a1a1f; background: #fff; margin: 0 auto; max-width: 182mm; font-size: 12px; }}
h1 {{ font-size: 20px; margin: 0 0 4px; font-weight: 500; }} .meta {{ color: #55545c; margin: 0 0 14px; }}
table {{ width: 100%; border-collapse: collapse; margin: 8px 0 18px; }} th, td {{ border-bottom: 1px solid #ddd; padding: 5px 6px; text-align: left; vertical-align: top; }}
th {{ font-weight: 600; font-size: 11px; color: #55545c; }} td:not(:nth-child(-n+2)) {{ font-family: var(--font-mono); }} .mx td:first-child {{ font-family: var(--font-ui); }} .mx td:not(:first-child) {{ font-family: var(--font-mono); }}
.sigs {{ display: grid; grid-template-columns: 1fr 1fr; gap: 26px 24px; margin-top: 28px; }} .sig {{ border-top: 1px solid #1a1a1f; padding-top: 4px; }}
h2 {{ font-size: 14px; margin: 18px 0 4px; font-weight: 500; }} ul {{ margin: 0; padding-left: 18px; color: #55545c; }}
@media screen {{ body {{ padding: 24px; }} }} @media print {{ .noprint {{ display: none; }} }}
</style></head><body>
<h1>{name}</h1><p class="meta">{date}. Maksimum: {max}. Münsif sayı: {nj}.</p>
<table><thead><tr><th>Yer</th><th>Komanda</th>{entry_head}<th>DemoDay</th><th>Yekun</th><th>Münsif</th></tr></thead><tbody>{rows}</tbody></table>
<h2>Münsiflərin balları</h2><table class="mx">{matrix}</table>
<h2>Meyarlar</h2><ul>{crit}</ul>
<div class="sigs">{sigs}</div>
<p class="noprint"><button type="button" onclick="window.print()">Çap et / PDF</button></p>
</body></html>"#,
        name = esc(&c.ev.name),
        date = esc(&c.ev.date),
        max = r.max_total,
        nj = d.jurors.iter().filter(|j| j.active).count(),
        entry_head = if r.include_entry {
            "<th>Giriş</th>"
        } else {
            ""
        },
    );
    let mut res = Response::new(Body::from(html));
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    Ok(res)
}
