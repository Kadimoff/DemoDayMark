//! DemoDay scoring, ported from DemoDayMark `shared/scoring.ts` (same rules,
//! same rounding, same tie-breaks; the tests below reproduce its test vectors).
//!
//! * juror total = sum of points over all criteria (max = sum of maxima, e.g. 50)
//! * team DemoDay score = mean of complete juror totals
//! * team final score = entry score + DemoDay score (when entry is included)

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::BTreeMap;

pub const MIN_POINTS: i64 = 1;

/// `Math.round(n * 100) / 100` for the non-negative values used here.
pub fn round2(n: f64) -> f64 {
    js_round(n * 100.0) / 100.0
}

/// JavaScript `Math.round`: nearest integer, ties towards +infinity.
pub fn js_round(x: f64) -> f64 {
    let f = x.floor();
    if x - f >= 0.5 {
        f + 1.0
    } else {
        f
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Criterion {
    pub id: i64,
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub max_score: i64,
    pub order_index: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoreTeam {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub project: String,
    pub order_index: i64,
    pub active: bool,
    pub entry_score: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoreJuror {
    pub id: i64,
    pub name: String,
    pub active: bool,
}

/// Criterion key -> points. Non-numeric source values are stored as NaN (never complete).
pub type Values = BTreeMap<String, f64>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoreRow {
    pub juror_id: i64,
    pub team_id: i64,
    pub values: Values,
}

pub fn demo_max(criteria: &[Criterion]) -> i64 {
    criteria.iter().map(|c| c.max_score).sum()
}

/// Scores are shown with the same 2 decimals the ranking uses.
pub fn fmt2(n: Option<f64>) -> String {
    match n {
        None => "-".into(),
        Some(v) => format!("{:.2}", round2(v)),
    }
}

/// Entry + DemoDay parts that always add up to the shown final score.
pub fn display_parts(score: f64, entry: Option<f64>) -> (String, String, String) {
    let s = round2(score);
    let e = round2(entry.unwrap_or(0.0));
    (
        format!("{s:.2}"),
        format!("{e:.2}"),
        format!("{:.2}", round2(s - e)),
    )
}

fn is_int(v: f64) -> bool {
    v.is_finite() && v.fract() == 0.0
}

pub fn is_complete(values: &Values, criteria: &[Criterion]) -> bool {
    if criteria.is_empty() {
        return false;
    }
    criteria.iter().all(|c| match values.get(&c.key) {
        Some(&v) => is_int(v) && v >= MIN_POINTS as f64 && v <= c.max_score as f64,
        None => false,
    })
}

/// Sum of points; None when a criterion is missing or out of its 1..max range.
pub fn juror_total(values: &Values, criteria: &[Criterion]) -> Option<f64> {
    if !is_complete(values, criteria) {
        return None;
    }
    Some(criteria.iter().map(|c| values[&c.key]).sum())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RankedTeam {
    pub team_id: i64,
    pub name: String,
    pub project: String,
    pub rank: Option<u32>,
    pub score: Option<f64>,
    pub demo: Option<f64>,
    pub entry: Option<f64>,
    pub n: u32,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub per_criterion: BTreeMap<String, Option<f64>>,
    pub incomplete: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Results {
    pub ranking: Vec<RankedTeam>,
    /// team id -> juror id -> juror total (None when missing or incomplete)
    pub matrix: BTreeMap<i64, BTreeMap<i64, Option<f64>>>,
    pub done: u32,
    pub need: u32,
    pub tie_break_keys: Vec<String>,
    pub demo_max: i64,
    pub max_total: f64,
    pub include_entry: bool,
    pub entry_max: f64,
}

pub struct ResultsInput<'a> {
    pub teams: &'a [ScoreTeam],
    pub jurors: &'a [ScoreJuror],
    pub criteria: &'a [Criterion],
    pub scores: &'a [ScoreRow],
    pub min_jurors_for_rank: u32,
    pub include_entry: bool,
    pub entry_max: f64,
}

struct Row {
    r: RankedTeam,
    order: usize,
}

fn fcmp(d: f64) -> Ordering {
    if d > 0.0 {
        Ordering::Greater
    } else if d < 0.0 {
        Ordering::Less
    } else {
        Ordering::Equal
    }
}

/// `cmp` of scoring.ts: negative when `a` ranks before `b`.
fn cmp_rows(a: &RankedTeam, b: &RankedTeam, keys: &[String]) -> Ordering {
    let (Some(sa), Some(sb)) = (a.score, b.score) else {
        return Ordering::Equal;
    };
    if sb != sa {
        return fcmp(sb - sa);
    }
    let (da, db) = (a.demo.unwrap_or(0.0), b.demo.unwrap_or(0.0));
    if db != da {
        return fcmp(db - da);
    }
    for k in keys {
        let pa = a.per_criterion.get(k).copied().flatten().unwrap_or(0.0);
        let pb = b.per_criterion.get(k).copied().flatten().unwrap_or(0.0);
        let d = pb - pa;
        if d != 0.0 {
            return fcmp(d);
        }
    }
    Ordering::Equal
}

pub fn compute_results(inp: &ResultsInput) -> Results {
    let mut active: Vec<&ScoreTeam> = inp.teams.iter().filter(|t| t.active).collect();
    active.sort_by_key(|t| t.order_index);
    let juror_ids: std::collections::HashSet<i64> = inp.jurors.iter().map(|j| j.id).collect();
    let mut crit_sorted: Vec<&Criterion> = inp.criteria.iter().collect();
    crit_sorted.sort_by(|a, b| {
        b.max_score
            .cmp(&a.max_score)
            .then(a.order_index.cmp(&b.order_index))
    });
    let tie_break_keys: Vec<String> = crit_sorted.iter().map(|c| c.key.clone()).collect();

    let mut by_team: BTreeMap<i64, Vec<&ScoreRow>> = BTreeMap::new();
    for s in inp.scores {
        if !juror_ids.contains(&s.juror_id) {
            continue;
        }
        by_team.entry(s.team_id).or_default().push(s);
    }

    let mut matrix: BTreeMap<i64, BTreeMap<i64, Option<f64>>> = BTreeMap::new();
    let mut done = 0u32;
    let mut rows: Vec<Row> = Vec::new();
    for (i, team) in active.iter().enumerate() {
        let m = matrix.entry(team.id).or_default();
        for j in inp.jurors {
            m.insert(j.id, None);
        }
        let complete: Vec<&ScoreRow> = by_team
            .get(&team.id)
            .map(|v| {
                v.iter()
                    .copied()
                    .filter(|s| is_complete(&s.values, inp.criteria))
                    .collect()
            })
            .unwrap_or_default();
        let totals: Vec<f64> = complete
            .iter()
            .map(|s| {
                let t = juror_total(&s.values, inp.criteria).unwrap_or(0.0);
                m.insert(s.juror_id, Some(t));
                t
            })
            .collect();
        let n = totals.len() as u32;
        done += n;
        let mut per = BTreeMap::new();
        for c in inp.criteria {
            let v = if n > 0 {
                Some(round2(
                    complete.iter().map(|s| s.values[&c.key]).sum::<f64>() / n as f64,
                ))
            } else {
                None
            };
            per.insert(c.key.clone(), v);
        }
        let demo_exact = if n > 0 {
            Some(totals.iter().sum::<f64>() / n as f64)
        } else {
            None
        };
        let entry = team.entry_score;
        let add = if inp.include_entry {
            entry.unwrap_or(0.0)
        } else {
            0.0
        };
        rows.push(Row {
            order: i,
            r: RankedTeam {
                team_id: team.id,
                name: team.name.clone(),
                project: team.project.clone(),
                rank: None,
                score: demo_exact.map(|d| round2(d + add)),
                demo: demo_exact.map(round2),
                entry,
                n,
                min: totals.iter().copied().reduce(f64::min),
                max: totals.iter().copied().reduce(f64::max),
                per_criterion: per,
                incomplete: n < inp.min_jurors_for_rank,
            },
        });
    }

    let keys = &tie_break_keys;
    rows.sort_by(|a, b| match (a.r.score, b.r.score) {
        (None, None) => a.order.cmp(&b.order),
        (None, _) => Ordering::Greater,
        (_, None) => Ordering::Less,
        _ => cmp_rows(&a.r, &b.r, keys).then(a.order.cmp(&b.order)),
    });
    for k in 0..rows.len() {
        if rows[k].r.score.is_none() {
            continue;
        }
        let rank = if k > 0
            && rows[k - 1].r.rank.is_some()
            && cmp_rows(&rows[k - 1].r, &rows[k].r, keys) == Ordering::Equal
        {
            rows[k - 1].r.rank
        } else {
            Some(k as u32 + 1)
        };
        rows[k].r.rank = rank;
    }
    let dmax = demo_max(inp.criteria);
    let active_jurors = inp.jurors.iter().filter(|j| j.active).count() as u32;
    Results {
        ranking: rows.into_iter().map(|r| r.r).collect(),
        matrix,
        done,
        need: active.len() as u32 * active_jurors,
        tie_break_keys,
        demo_max: dmax,
        max_total: dmax as f64
            + if inp.include_entry {
                inp.entry_max
            } else {
                0.0
            },
        include_entry: inp.include_entry,
        entry_max: inp.entry_max,
    }
}

/// Score bands for a 1..max scale (weak / fair / strong / excellent).
pub fn band(v: f64, max: f64) -> u8 {
    let r = v / max;
    if r <= 0.3 {
        0
    } else if r <= 0.6 {
        1
    } else if r <= 0.8 {
        2
    } else {
        3
    }
}

/// The default rubric (README of the current munsif.im): 5 + 10 + 10 + 10 + 10 + 5 = 50.
pub fn default_criteria() -> Vec<(&'static str, &'static str, i64, &'static str)> {
    vec![
        ("teqdimat", "Təqdimat qabiliyyəti", 5, "Təqdimatçının layihəni, görülən və görüləcək işləri təqdim etmə bacarığı. Verilən suallara dolğun cavab vermə."),
        ("komanda", "Komandanın qabiliyyəti", 10, "Komanda bu layihəni davamlı inkişaf etdirmək üçün müvafiq bacarıqları göstərir."),
        ("biznes", "Biznes Model", 10, "Gəlir modeli aydındır və real müştəriyə əsaslanır."),
        ("mehsul_bazar", "Məhsul-Bazar uyğunluğu", 10, "Layihə yerli və ya qlobal bazarda olan kritik bir problemi həll edir."),
        ("bazar", "Bazar", 10, "Layihənin çıxış etdiyi bazar böyük potensiala və həcmə malikdir."),
        ("tesir", "Təsir qabiliyyəti", 5, "Layihə yerli və qlobal bazarda iz qoyma və inkişaf imkanına malikdir."),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crit(key: &str, max: i64, order: i64) -> Criterion {
        Criterion {
            id: order + 1,
            key: key.into(),
            name: key.into(),
            description: String::new(),
            max_score: max,
            order_index: order,
        }
    }
    fn criteria() -> Vec<Criterion> {
        vec![
            crit("teqdimat", 5, 0),
            crit("komanda", 10, 1),
            crit("biznes", 10, 2),
            crit("mehsul_bazar", 10, 3),
            crit("bazar", 10, 4),
            crit("tesir", 5, 5),
        ]
    }
    fn team(id: i64, entry: Option<f64>) -> ScoreTeam {
        ScoreTeam {
            id,
            name: format!("Komanda {id}"),
            project: String::new(),
            order_index: id,
            active: true,
            entry_score: entry,
        }
    }
    fn juror(id: i64) -> ScoreJuror {
        ScoreJuror {
            id,
            name: format!("Münsif {id}"),
            active: true,
        }
    }
    /// Same share v/10 on every criterion (v/2 rounded up on 5-point ones).
    fn at(v: i64) -> Values {
        criteria()
            .iter()
            .map(|c| {
                let x = if c.max_score == 10 { v } else { (v + 1) / 2 };
                (c.key.clone(), x as f64)
            })
            .collect()
    }
    fn vals(p: &[(&str, f64)]) -> Values {
        p.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }
    fn score(j: i64, t: i64, values: Values) -> ScoreRow {
        ScoreRow {
            juror_id: j,
            team_id: t,
            values,
        }
    }
    fn results(teams: &[ScoreTeam], scores: &[ScoreRow], include: bool, min: u32) -> Results {
        let c = criteria();
        let j = vec![juror(1), juror(2), juror(3)];
        compute_results(&ResultsInput {
            teams,
            jurors: &j,
            criteria: &c,
            scores,
            min_jurors_for_rank: min,
            include_entry: include,
            entry_max: 50.0,
        })
    }
    fn row(r: &RankedTeam) -> (i64, Option<u32>, Option<f64>, Option<f64>, Option<f64>) {
        (r.team_id, r.rank, r.score, r.demo, r.entry)
    }

    #[test]
    fn juror_total_is_plain_sum() {
        let c = criteria();
        assert_eq!(demo_max(&c), 50);
        assert_eq!(juror_total(&at(10), &c), Some(50.0));
        let ones = vals(&[
            ("teqdimat", 1.0),
            ("komanda", 1.0),
            ("biznes", 1.0),
            ("mehsul_bazar", 1.0),
            ("bazar", 1.0),
            ("tesir", 1.0),
        ]);
        assert_eq!(juror_total(&ones, &c), Some(6.0));
        let v = vals(&[
            ("teqdimat", 4.0),
            ("komanda", 8.0),
            ("biznes", 7.0),
            ("mehsul_bazar", 9.0),
            ("bazar", 6.0),
            ("tesir", 3.0),
        ]);
        assert_eq!(juror_total(&v, &c), Some(37.0));
    }

    #[test]
    fn rejects_missing_and_out_of_range() {
        let c = criteria();
        let mut missing = at(8);
        missing.remove("tesir");
        assert_eq!(juror_total(&missing, &c), None);
        let with = |k: &str, v: f64| {
            let mut x = at(8);
            x.insert(k.into(), v);
            x
        };
        assert!(!is_complete(&with("teqdimat", 6.0), &c));
        assert!(!is_complete(&with("komanda", 11.0), &c));
        assert!(!is_complete(&with("komanda", 0.0), &c));
        assert!(!is_complete(&with("komanda", 7.5), &c));
        assert!(!is_complete(&with("komanda", f64::NAN), &c));
        let mut ok = at(8);
        ok.insert("teqdimat".into(), 5.0);
        ok.insert("tesir".into(), 5.0);
        assert!(is_complete(&ok, &c));
    }

    #[test]
    fn demo_is_mean_final_is_entry_plus_demo() {
        let r = results(
            &[team(1, Some(40.0)), team(2, Some(50.0)), team(3, None)],
            &[
                score(1, 1, at(6)),
                score(2, 1, at(8)),
                score(1, 2, at(4)),
                score(1, 3, at(10)),
            ],
            true,
            1,
        );
        let got: Vec<_> = r.ranking.iter().map(row).collect();
        assert_eq!(
            got,
            vec![
                (1, Some(1), Some(75.0), Some(35.0), Some(40.0)),
                (2, Some(2), Some(70.0), Some(20.0), Some(50.0)),
                (3, Some(3), Some(50.0), Some(50.0), None),
            ]
        );
        let t1 = &r.ranking[0];
        assert_eq!((t1.n, t1.min, t1.max), (2, Some(30.0), Some(40.0)));
        assert_eq!(
            r.matrix[&1].clone(),
            BTreeMap::from([(1, Some(30.0)), (2, Some(40.0)), (3, None)])
        );
        assert_eq!((r.demo_max, r.max_total, r.done, r.need), (50, 100.0, 4, 9));
    }

    #[test]
    fn demo_alone() {
        let r = results(
            &[team(1, Some(50.0)), team(2, Some(0.0))],
            &[score(1, 1, at(4)), score(1, 2, at(8))],
            false,
            1,
        );
        let got: Vec<_> = r.ranking.iter().map(|x| (x.team_id, x.score)).collect();
        assert_eq!(got, vec![(2, Some(40.0)), (1, Some(20.0))]);
        assert_eq!(r.max_total, 50.0);
        assert_eq!(r.ranking[1].entry, Some(50.0));
    }

    #[test]
    fn unrounded_entry_added_once() {
        let mut plus1 = at(8);
        plus1.insert("bazar".into(), 9.0);
        let r = results(
            &[team(1, Some(125.0 / 3.0))],
            &[
                score(1, 1, plus1.clone()),
                score(2, 1, plus1),
                score(3, 1, at(8)),
            ],
            true,
            1,
        );
        assert_eq!(r.ranking[0].demo, Some(40.67));
        assert_eq!(r.ranking[0].score, Some(82.33));
    }

    #[test]
    fn tie_on_final_broken_by_demo() {
        let r = results(
            &[team(1, Some(50.0)), team(2, Some(40.0))],
            &[score(1, 1, at(6)), score(1, 2, at(8))],
            true,
            1,
        );
        let got: Vec<_> = r
            .ranking
            .iter()
            .map(|x| (x.team_id, x.rank, x.score))
            .collect();
        assert_eq!(
            got,
            vec![(2, Some(1), Some(80.0)), (1, Some(2), Some(80.0))]
        );
    }

    #[test]
    fn then_highest_max_criteria_in_display_order() {
        let a = vals(&[
            ("teqdimat", 3.0),
            ("komanda", 9.0),
            ("biznes", 6.0),
            ("mehsul_bazar", 6.0),
            ("bazar", 6.0),
            ("tesir", 3.0),
        ]);
        let b = vals(&[
            ("teqdimat", 3.0),
            ("komanda", 6.0),
            ("biznes", 9.0),
            ("mehsul_bazar", 6.0),
            ("bazar", 6.0),
            ("tesir", 3.0),
        ]);
        let c = criteria();
        assert_eq!(juror_total(&a, &c), juror_total(&b, &c));
        let r = results(
            &[team(1, Some(40.0)), team(2, Some(40.0))],
            &[score(1, 1, b), score(1, 2, a)],
            true,
            1,
        );
        assert_eq!(r.ranking[0].team_id, 2);
        assert_eq!(
            r.tie_break_keys,
            vec![
                "komanda",
                "biznes",
                "mehsul_bazar",
                "bazar",
                "teqdimat",
                "tesir"
            ]
        );
    }

    #[test]
    fn full_tie_shares_rank() {
        let r = results(
            &[
                team(1, Some(40.0)),
                team(2, Some(40.0)),
                team(3, Some(40.0)),
                team(4, None),
            ],
            &[score(1, 1, at(7)), score(1, 2, at(7)), score(1, 3, at(5))],
            true,
            1,
        );
        let ranks: Vec<_> = r.ranking.iter().map(|x| x.rank).collect();
        assert_eq!(ranks, vec![Some(1), Some(1), Some(3), None]);
    }

    #[test]
    fn incomplete_scores_ignored_and_thin_coverage_flagged() {
        let mut partial = at(10);
        partial.remove("bazar");
        let r = results(
            &[team(1, Some(50.0)), team(2, None), team(3, None)],
            &[
                score(1, 1, at(9)),
                score(2, 1, partial),
                score(1, 2, at(5)),
                score(2, 2, at(5)),
            ],
            true,
            2,
        );
        let t1 = r.ranking.iter().find(|x| x.team_id == 1).unwrap();
        assert_eq!((t1.n, t1.incomplete), (1, true));
        assert!(
            !r.ranking
                .iter()
                .find(|x| x.team_id == 2)
                .unwrap()
                .incomplete
        );
        let last = r.ranking.last().unwrap();
        assert_eq!((last.team_id, last.score, last.rank), (3, None, None));
    }

    #[test]
    fn entry_alone_does_not_rank() {
        let r = results(&[team(1, Some(50.0))], &[], true, 1);
        assert_eq!((r.ranking[0].score, r.ranking[0].rank), (None, None));
    }

    #[test]
    fn skips_inactive_teams_and_unknown_jurors() {
        let mut t2 = team(2, None);
        t2.active = false;
        let r = results(
            &[team(1, None), t2],
            &[score(99, 1, at(10)), score(1, 2, at(10))],
            true,
            1,
        );
        let ids: Vec<_> = r.ranking.iter().map(|x| x.team_id).collect();
        assert_eq!(ids, vec![1]);
        assert_eq!(r.ranking[0].score, None);
    }

    #[test]
    fn display_parts_add_up() {
        let s = js_round((140.0 / 3.0 + 131.0 / 3.0) * 100.0) / 100.0;
        assert_eq!(
            display_parts(s, Some(140.0 / 3.0)),
            ("90.33".into(), "46.67".into(), "43.66".into())
        );
        assert_eq!(
            display_parts(85.0, Some(125.0 / 3.0)),
            ("85.00".into(), "41.67".into(), "43.33".into())
        );
        assert_eq!(
            display_parts(44.0, None),
            ("44.00".into(), "0.00".into(), "44.00".into())
        );
    }

    #[test]
    fn bands() {
        let b10: Vec<u8> = (1..=10).map(|v| band(v as f64, 10.0)).collect();
        assert_eq!(b10, vec![0, 0, 0, 1, 1, 1, 2, 2, 3, 3]);
        let b5: Vec<u8> = (1..=5).map(|v| band(v as f64, 5.0)).collect();
        assert_eq!(b5, vec![0, 1, 1, 2, 3]);
    }

    #[test]
    fn default_rubric_is_50() {
        assert_eq!(default_criteria().iter().map(|c| c.2).sum::<i64>(), 50);
    }

    #[test]
    fn js_rounding() {
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(0.49999999999999994), 0.0);
        assert_eq!(round2(1.005), 1.0); // 100.49999999999999 in binary, as in JS
        assert_eq!(round2(40.666666), 40.67);
    }
}
