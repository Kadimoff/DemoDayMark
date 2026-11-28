//! XLSX exports (pure Rust, rust_xlsxwriter): ranking and task results.
//! Header labels come from the i18n table in the user's language.

use app::i18n::{t, Lang};
use app::ssr::svc::admin::TaskResultRow;
use app::types::RankingData;
use rust_xlsxwriter::{Format, Workbook, XlsxError};

fn err(e: XlsxError) -> String {
    e.to_string()
}

/// Text cells that look like formulas are written as plain strings by
/// rust_xlsxwriter (write_string never creates formulas), so no escaping needed.
pub fn ranking(d: &RankingData, lang: &str, program: &str) -> Result<Vec<u8>, String> {
    let l = Lang::from_code(lang);
    let mut wb = Workbook::new();
    let head = Format::new().set_bold();
    let pct = Format::new().set_num_format("0.0%");
    let num = Format::new().set_num_format("0.00");
    for (sheet_key, rows, people) in [
        ("rank.people", &d.people, true),
        ("rank.teams", &d.teams, false),
    ] {
        let ws = wb.add_worksheet();
        ws.set_name(t(l, sheet_key)).map_err(err)?;
        ws.write_string(0, 0, program).map_err(err)?;
        let cols = [
            "rank.place",
            "rank.name",
            "common.team",
            "rank.score",
            "rank.c_xp",
            "xlsx.xp_share",
            "rank.c_quality",
            "xlsx.reviewed_tasks",
            "rank.c_on_time",
            "xlsx.on_time_of",
            "xlsx.xp_points",
            "xlsx.quality_points",
            "xlsx.on_time_points",
        ];
        for (c, k) in cols.iter().enumerate() {
            ws.write_string_with_format(2, c as u16, t(l, k), &head)
                .map_err(err)?;
        }
        for (i, r) in rows.iter().enumerate() {
            let row = 3 + i as u32;
            let b = &r.b;
            ws.write_number(row, 0, r.place as f64).map_err(err)?;
            ws.write_string(row, 1, &r.name).map_err(err)?;
            if people {
                ws.write_string(row, 2, r.team.as_deref().unwrap_or(""))
                    .map_err(err)?;
            }
            ws.write_number_with_format(row, 3, b.score, &num)
                .map_err(err)?;
            ws.write_number(row, 4, b.xp_earned as f64).map_err(err)?;
            ws.write_number_with_format(row, 5, b.xp_ratio, &pct)
                .map_err(err)?;
            ws.write_number_with_format(row, 6, b.quality, &pct)
                .map_err(err)?;
            ws.write_number(row, 7, b.quality_n as f64).map_err(err)?;
            ws.write_number(row, 8, b.on_time_hits as f64)
                .map_err(err)?;
            ws.write_number(row, 9, b.on_time_n as f64).map_err(err)?;
            ws.write_number_with_format(row, 10, b.xp_pts, &num)
                .map_err(err)?;
            ws.write_number_with_format(row, 11, b.quality_pts, &num)
                .map_err(err)?;
            ws.write_number_with_format(row, 12, b.on_time_pts, &num)
                .map_err(err)?;
        }
        ws.set_column_width(1, 28).map_err(err)?;
        ws.set_column_width(2, 20).map_err(err)?;
        ws.set_freeze_panes(3, 0).map_err(err)?;
    }
    wb.save_to_buffer().map_err(err)
}

pub fn tasks(rows: &[TaskResultRow], lang: &str) -> Result<Vec<u8>, String> {
    let l = Lang::from_code(lang);
    let mut wb = Workbook::new();
    let head = Format::new().set_bold();
    let pct = Format::new().set_num_format("0.0%");
    let ws = wb.add_worksheet();
    ws.set_name(t(l, "xlsx.task_results")).map_err(err)?;
    let cols = [
        "editor.title_f",
        "xlsx.owner_type",
        "xlsx.owner",
        "tasks.due",
        "xlsx.status",
        "xlsx.versions",
        "xlsx.first_hand_in",
        "rank.c_on_time",
        "rank.c_quality",
        "task.weight",
    ];
    for (c, k) in cols.iter().enumerate() {
        ws.write_string_with_format(0, c as u16, t(l, k), &head)
            .map_err(err)?;
    }
    for (i, r) in rows.iter().enumerate() {
        let row = 1 + i as u32;
        ws.write_string(row, 0, &r.task).map_err(err)?;
        ws.write_string(
            row,
            1,
            t(
                l,
                if r.owner_kind == "team" {
                    "assign.team"
                } else {
                    "assign.user"
                },
            ),
        )
        .map_err(err)?;
        ws.write_string(row, 2, &r.owner).map_err(err)?;
        ws.write_string(row, 3, &r.due).map_err(err)?;
        ws.write_string(row, 4, t(l, &format!("st.{}", r.status)))
            .map_err(err)?;
        ws.write_number(row, 5, r.versions as f64).map_err(err)?;
        ws.write_string(row, 6, &r.first_at).map_err(err)?;
        if let Some(b) = r.on_time {
            ws.write_string(row, 7, t(l, if b { "xlsx.yes" } else { "xlsx.no" }))
                .map_err(err)?;
        }
        if let Some(q) = r.quality {
            ws.write_number_with_format(row, 8, q, &pct).map_err(err)?;
        }
        ws.write_number(row, 9, r.weight).map_err(err)?;
    }
    ws.set_column_width(0, 40).map_err(err)?;
    ws.set_column_width(2, 24).map_err(err)?;
    ws.set_freeze_panes(1, 0).map_err(err)?;
    wb.save_to_buffer().map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_ranking_is_a_zip() {
        let d = RankingData {
            weights: Default::default(),
            people: vec![],
            teams: vec![],
            me: None,
            my_team: None,
            can_export: true,
            public_url: None,
            team_sizes: vec![],
        };
        let b = ranking(&d, "az", "P").unwrap();
        assert_eq!(&b[..2], b"PK");
        let b = tasks(&[], "en").unwrap();
        assert_eq!(&b[..2], b"PK");
    }

    #[test]
    fn header_keys_are_translated() {
        let src = include_str!("xlsx.rs");
        for part in src.split('"').skip(1).step_by(2) {
            if let Some((g, rest)) = part.split_once('.') {
                if part != "xlsx.rs"
                    && ["rank", "common", "xlsx", "tasks", "editor", "task"].contains(&g)
                    && !rest.is_empty()
                    && rest.chars().all(|c| c.is_ascii_lowercase() || c == '_')
                {
                    assert!(app::i18n::lookup(part).is_some(), "missing {part}");
                }
            }
        }
    }
}
