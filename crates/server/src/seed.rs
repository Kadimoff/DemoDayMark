//! Demo seed: a fictional incubation centre with one autumn programme, three
//! tracks, twelve modules, six teams, 24 participants, three mentors and tasks
//! with submissions and reviews in mixed states. Times are relative to "now"
//! so the screens always look current.

#![allow(clippy::type_complexity)]

use app::ssr::auth::hash_password;
use app::ssr::svc::admin::DEFAULT_SKILLS;
use chrono::{Duration, Utc};
use serde_json::json;
use sqlx::PgPool;

type R<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub const DEMO_ORG_SLUG: &str = "asoiu-demo";

/// Deterministic pseudo random numbers (no rand dependency in the seed).
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    fn chance(&mut self, pct: u64) -> bool {
        self.below(100) < pct
    }
}

pub async fn reset(pool: &PgPool) -> R<()> {
    sqlx::query(
        "truncate activity_log, invites, milestone_status, milestone_requirements, milestones, reviews, submissions,
                  task_starts, task_skill_weights, tasks, rubric_criteria, rubrics, module_progress, module_skill_weights,
                  module_item_marks, module_items, module_prereqs, modules, tracks, skills, mentor_assignments, team_members,
                  teams, program_members, sessions, programs, users, orgs restart identity cascade",
    )
    .execute(pool)
    .await?;
    Ok(())
}

async fn user(
    pool: &PgPool,
    org: Option<i64>,
    username: &str,
    name: &str,
    hash: &str,
    role: &str,
) -> R<i64> {
    let (id,): (i64,) = sqlx::query_as(
        "insert into users (org_id, username, full_name, password_hash, role, is_root) values ($1, $2, $3, $4, $5, $6) returning id",
    )
    .bind(org)
    .bind(username)
    .bind(name)
    .bind(hash)
    .bind(role)
    .bind(role == "root")
    .fetch_one(pool)
    .await?;
    Ok(id)
}

async fn member(pool: &PgPool, program: i64, user: i64, role: &str) -> R<()> {
    sqlx::query("insert into program_members (program_id, user_id, role) values ($1, $2, $3)")
        .bind(program)
        .bind(user)
        .bind(role)
        .execute(pool)
        .await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn log(
    pool: &PgPool,
    org: i64,
    program: i64,
    user: i64,
    kind: &str,
    subject: &str,
    days_ago: f64,
) -> R<()> {
    sqlx::query(
        "insert into activity_log (org_id, program_id, user_id, kind, subject, created_at)
         values ($1, $2, $3, $4, $5, now() - make_interval(secs => $6))",
    )
    .bind(org)
    .bind(program)
    .bind(user)
    .bind(kind)
    .bind(subject)
    .bind(days_ago * 86400.0)
    .execute(pool)
    .await?;
    Ok(())
}

struct ModSpec {
    key: &'static str,
    track: usize,
    title: &'static str,
    summary: &'static str,
    x: i32,
    y: i32,
    xp: i32,
    check: &'static str,
    prereqs: &'static [&'static str],
    skills: &'static [(&'static str, f64)],
    topics: &'static [(&'static str, &'static str)],
    quiz: &'static [(&'static str, &'static [&'static str], usize)],
    practical: Option<(&'static str, &'static str)>,
}

const MODULES: &[ModSpec] = &[
    ModSpec { key: "A1", track: 0, title: "Problem kəşfi", summary: "Real problemi tapmaq və onu bir cümlə ilə yazmaq.", x: 0, y: 0, xp: 100, check: "none", prereqs: &[],
        skills: &[("product", 1.0), ("business", 0.5)],
        topics: &[("Problem və həll fərqi", "Həlldən yox, problemdən başlayın: kim, harada, nə qədər tez-tez əziyyət çəkir."), ("Problem bəyanatı şablonu", "[İstifadəçi] [vəziyyətdə] [problem] yaşayır, çünki [səbəb]."), ("Material: Mom Test xülasəsi", "Müsahibədə gələcək haqqında yox, keçmiş davranış haqqında soruşun.")],
        quiz: &[], practical: None },
    ModSpec { key: "A2", track: 0, title: "Müştəri müsahibələri", summary: "10 müsahibə aparmaq və nəticələri qeyd etmək.", x: 1, y: 0, xp: 150, check: "practical", prereqs: &["A1"],
        skills: &[("product", 1.0), ("team", 0.5)],
        topics: &[("Sual siyahısı hazırlamaq", "Açıq suallar, konkret keçmiş hadisələr, rəqəmlər."), ("Qeydlər və nəticə cədvəli", "Hər müsahibədən 3 fakt və 1 sitat yazın.")],
        quiz: &[], practical: Some(("Müsahibə hesabatı", "Ən az 5 müsahibənin qısa nəticəsini və ən çox təkrarlanan problemi yazın.")) },
    ModSpec { key: "A3", track: 0, title: "Biznes model kanvası", summary: "Dəyər, kanallar, gəlir və xərclər bir səhifədə.", x: 2, y: 0, xp: 150, check: "quiz", prereqs: &["A2"],
        skills: &[("business", 1.0)],
        topics: &[("Kanvasın 9 bloku", "Müştəri seqmentləri, dəyər təklifi, kanallar, münasibətlər, gəlir, resurslar, fəaliyyətlər, tərəfdaşlar, xərclər."), ("Gəlir modelləri", "Abunə, komissiya, lisenziya, reklam: hər birinin riskləri.")],
        quiz: &[("Kanvasda neçə blok var?", &["5", "9", "12"], 1), ("Hansı gəlir modeli təkrarlanan gəlir verir?", &["Birdəfəlik satış", "Abunə", "Qrant"], 1), ("Müştəri seqmenti nədir?", &["Məhsulun qiyməti", "Dəyər verdiyimiz insan qrupu", "Reklam kanalı"], 1)],
        practical: None },
    ModSpec { key: "A4", track: 0, title: "Pitch hazırlığı", summary: "3 dəqiqəlik pitch və sual-cavab məşqi.", x: 4, y: 0, xp: 200, check: "practical", prereqs: &["A3", "B3"],
        skills: &[("pitch", 1.0), ("business", 0.5)],
        topics: &[("Pitch strukturu", "Problem, həll, bazar, traksiya, komanda, istək."), ("Sual-cavab məşqi", "Ən çətin 10 sualı yazın və cavabları 30 saniyəyə sığdırın.")],
        quiz: &[], practical: Some(("Pitch videosu", "3 dəqiqəlik pitch videosunun linkini göndərin.")) },
    ModSpec { key: "B1", track: 1, title: "Dəyər təklifi", summary: "Müştərinin işi, ağrısı və qazancı.", x: 1, y: 1, xp: 100, check: "quiz", prereqs: &["A1"],
        skills: &[("product", 1.0), ("business", 0.25)],
        topics: &[("Dəyər təklifi kanvası", "Müştəri profili ilə məhsulun uyğunluğu."), ("Rəqiblərdən fərq", "Niyə sizi seçsinlər: bir cümlə.")],
        quiz: &[("Dəyər təklifi kimə yönəlir?", &["İnvestora", "Konkret müştəri seqmentinə", "Komandaya"], 1), ("Ağrı (pain) nədir?", &["Müştərinin narahatlığı və riski", "Məhsulun xərci", "Rəqibin üstünlüyü"], 0)],
        practical: None },
    ModSpec { key: "B2", track: 1, title: "MVP planlaması", summary: "Ən kiçik sınaq məhsulunu seçmək.", x: 2, y: 1, xp: 150, check: "none", prereqs: &["B1"],
        skills: &[("product", 0.75), ("tech", 0.5)],
        topics: &[("MVP növləri", "Landing, concierge, Wizard of Oz, prototip."), ("Hipotez və metrik", "Hər MVP bir hipotezi yoxlayır və bir rəqəmlə ölçülür."), ("Material: MVP nümunələri", "Dropbox videosu, Zappos konsyerj modeli.")],
        quiz: &[], practical: None },
    ModSpec { key: "B3", track: 1, title: "MVP qurulması", summary: "İşləyən ilk versiya və ilk istifadəçilər.", x: 3, y: 1, xp: 250, check: "practical", prereqs: &["B2"],
        skills: &[("tech", 1.0), ("product", 0.5), ("team", 0.25)],
        topics: &[("Alət seçimi", "No-code, low-code və kod: vaxt və xərc müqayisəsi."), ("İlk 10 istifadəçi", "Kimə göstərəcəksiniz və nə ölçəcəksiniz.")],
        quiz: &[], practical: Some(("MVP linki", "MVP-nin linkini və ilk istifadəçi rəylərini göndərin.")) },
    ModSpec { key: "B4", track: 1, title: "İstifadəçi testi və metriklər", summary: "Aktivasiya, saxlanma və öyrənmə dövrü.", x: 4, y: 1, xp: 150, check: "quiz", prereqs: &["B3"],
        skills: &[("product", 0.5), ("data_ai", 0.75)],
        topics: &[("AARRR metrikləri", "Cəlb, aktivasiya, saxlanma, gəlir, tövsiyə."), ("Test ssenarisi", "İstifadəçiyə tapşırıq verin, müdaxilə etməyin, müşahidə edin.")],
        quiz: &[("Saxlanma (retention) nəyi ölçür?", &["Neçə nəfər qayıdır", "Neçə nəfər qeydiyyatdan keçir", "Reklam xərcini"], 0), ("Ən yaxşı ilk metrik hansıdır?", &["Səhifə baxışı", "Hipotezə bağlı bir davranış", "Sosial şəbəkə izləyiciləri"], 1)],
        practical: None },
    ModSpec { key: "C1", track: 2, title: "AI və LLM əsasları", summary: "Böyük dil modelləri necə işləyir və harada səhv edir.", x: 0, y: 2, xp: 100, check: "none", prereqs: &[],
        skills: &[("data_ai", 1.0)],
        topics: &[("LLM nədir", "Növbəti sözü proqnozlaşdıran model; bilik tarixi və halüsinasiya."), ("Kontekst pəncərəsi", "Modelə nə qədər mətn verə bilərsiniz və niyə vacibdir."), ("Material: NotebookLM ilə mənbə oxumaq", "Öz sənədlərinizlə sual-cavab.")],
        quiz: &[], practical: None },
    ModSpec { key: "C2", track: 2, title: "AI ilə düzgün prompt", summary: "Rol, kontekst, nümunə və format.", x: 1, y: 2, xp: 100, check: "quiz", prereqs: &["C1"],
        skills: &[("data_ai", 1.0), ("pitch", 0.25)],
        topics: &[("Promptun hissələri", "Rol, tapşırıq, kontekst, məhdudiyyət, nümunə, çıxış formatı."), ("İterasiya", "Cavabı tənqid etdirin və yenidən yazdırın.")],
        quiz: &[("Promptda nümunə vermək nəyə kömək edir?", &["Formatı və üslubu göstərir", "Modeli sürətləndirir", "Heç nəyə"], 0), ("Halüsinasiya nədir?", &["Modelin uydurduğu yanlış fakt", "Yavaş cavab", "Uzun cavab"], 0)],
        practical: None },
    ModSpec { key: "C3", track: 2, title: "Pulsuz modellər və API-lər", summary: "OpenRouter, Google AI Studio, Hugging Face, lokal modellər.", x: 2, y: 2, xp: 100, check: "none", prereqs: &["C2"],
        skills: &[("data_ai", 0.75), ("tech", 0.5)],
        topics: &[("API açarı və limitlər", "Açarı kodda saxlamayın, limitləri izləyin."), ("Hugging Face və Ollama", "Açıq modellər və onları noutbukda işlətmək.")],
        quiz: &[], practical: None },
    ModSpec { key: "C4", track: 2, title: "AI agentləri və MCP", summary: "Alətləri olan agent qurmaq və təhlükəsiz saxlamaq.", x: 3, y: 2, xp: 200, check: "practical", prereqs: &["C3", "B2"],
        skills: &[("data_ai", 1.0), ("tech", 1.0)],
        topics: &[("Agent necə işləyir", "Model, alətlər, yaddaş və dövr."), ("MCP serverləri", "Agentə yalnız lazım olan qovluğa və alətə icazə verin."), ("Təhlükəsizlik", "Şəxsi məlumatı və açarları agentə verməyin.")],
        quiz: &[], practical: Some(("Agent prototipi", "Startapınız üçün bir işi görən kiçik agentin təsvirini və linkini göndərin.")) },
];

const TEAMS: &[(&str, u64)] = &[
    ("Pycore", 90),
    ("Tusi Lab", 80),
    ("EcoRoute", 70),
    ("AgroSense", 60),
    ("MedNöbə", 45),
    ("KitabKlub", 30),
];

const PEOPLE: &[(&str, &str)] = &[
    ("aysel.m", "Aysel Məmmədli"),
    ("cavid.h", "Cavid Hüseynov"),
    ("nərmin.q", "Nərmin Qasımova"),
    ("elvin.a", "Elvin Abbasov"),
    ("ləman.r", "Ləman Rzayeva"),
    ("orxan.s", "Orxan Səfərli"),
    ("günay.i", "Günay İsmayılova"),
    ("murad.k", "Murad Kərimov"),
    ("səbinə.n", "Səbinə Nəsirova"),
    ("rəşad.b", "Rəşad Babayev"),
    ("fidan.ə", "Fidan Əhmədova"),
    ("tural.m", "Tural Mirzəyev"),
    ("zəhra.c", "Zəhra Cəfərova"),
    ("kamran.v", "Kamran Vəliyev"),
    ("aynur.h", "Aynur Həsənli"),
    ("emil.z", "Emil Zeynalov"),
    ("nigar.t", "Nigar Tağıyeva"),
    ("samir.ə", "Samir Əliyev"),
    ("lalə.p", "Lalə Paşayeva"),
    ("ramin.d", "Ramin Dadaşov"),
    ("könül.s", "Könül Süleymanova"),
    ("vüsal.o", "Vüsal Orucov"),
    ("aytən.x", "Aytən Xəlilova"),
    ("fərid.y", "Fərid Yusifov"),
];

fn ascii_username(u: &str) -> String {
    u.chars()
        .map(|c| match c {
            'ə' => 'e',
            'ı' => 'i',
            'ö' => 'o',
            'ü' => 'u',
            'ş' => 's',
            'ç' => 'c',
            'ğ' => 'g',
            other => other,
        })
        .collect()
}

struct TaskSpec {
    title: &'static str,
    desc: &'static str,
    target: &'static str, // "all", "team:N", "user:N"
    due_days: i64,
    weight: f64,
    rubric: Option<usize>,
    kind: &'static str,
    skills: &'static [(&'static str, f64)],
}

const TASKS: &[TaskSpec] = &[
    TaskSpec {
        title: "Komanda razılaşması",
        desc: "Rollar, görüş vaxtları və qərar qaydası bir səhifədə.",
        target: "all",
        due_days: -45,
        weight: 0.5,
        rubric: None,
        kind: "text",
        skills: &[("team", 1.0)],
    },
    TaskSpec {
        title: "Problem bəyanatı",
        desc: "Şablon üzrə problem bəyanatı və onu təsdiqləyən 3 fakt.",
        target: "all",
        due_days: -38,
        weight: 1.0,
        rubric: Some(0),
        kind: "any",
        skills: &[("product", 1.0)],
    },
    TaskSpec {
        title: "10 müştəri müsahibəsi",
        desc: "Müsahibə qeydləri və nəticə cədvəli (link).",
        target: "all",
        due_days: -27,
        weight: 2.0,
        rubric: Some(0),
        kind: "link",
        skills: &[("product", 1.0), ("team", 0.5)],
    },
    TaskSpec {
        title: "Rəqib analizi",
        desc: "5 rəqib, onların qiyməti və zəif tərəfləri.",
        target: "all",
        due_days: -19,
        weight: 1.0,
        rubric: Some(0),
        kind: "any",
        skills: &[("business", 1.0)],
    },
    TaskSpec {
        title: "Dəyər təklifi kanvası",
        desc: "Doldurulmuş kanvas və bir cümləlik dəyər təklifi.",
        target: "all",
        due_days: -11,
        weight: 1.0,
        rubric: Some(0),
        kind: "any",
        skills: &[("product", 0.5), ("business", 0.5)],
    },
    TaskSpec {
        title: "MVP planı",
        desc: "Hipotez, metrik, MVP növü və 2 həftəlik plan.",
        target: "all",
        due_days: -3,
        weight: 2.0,
        rubric: Some(1),
        kind: "any",
        skills: &[("product", 0.5), ("tech", 1.0)],
    },
    TaskSpec {
        title: "MVP demo videosu",
        desc: "2 dəqiqəlik ekran videosu: istifadəçi yolu əvvəldən sona.",
        target: "all",
        due_days: 4,
        weight: 2.0,
        rubric: Some(1),
        kind: "link",
        skills: &[("tech", 1.0), ("pitch", 0.5)],
    },
    TaskSpec {
        title: "Pitch deck v1",
        desc: "10 slayd: problem, həll, bazar, model, komanda, istək.",
        target: "all",
        due_days: 12,
        weight: 2.0,
        rubric: Some(0),
        kind: "any",
        skills: &[("pitch", 1.0), ("business", 0.5)],
    },
    TaskSpec {
        title: "Bazar ölçüsü (TAM, SAM, SOM)",
        desc: "Hesablama mənbələri ilə.",
        target: "all",
        due_days: 20,
        weight: 1.0,
        rubric: Some(0),
        kind: "any",
        skills: &[("business", 1.0), ("data_ai", 0.25)],
    },
    TaskSpec {
        title: "Maliyyə modeli",
        desc: "12 aylıq gəlir və xərc proqnozu.",
        target: "team:0",
        due_days: 6,
        weight: 1.5,
        rubric: Some(0),
        kind: "any",
        skills: &[("business", 1.0)],
    },
    TaskSpec {
        title: "Landing səhifəsi",
        desc: "Gözləmə siyahısı olan landing və ilk ziyarət rəqəmləri.",
        target: "team:2",
        due_days: -5,
        weight: 1.0,
        rubric: Some(1),
        kind: "link",
        skills: &[("tech", 1.0), ("product", 0.5)],
    },
    TaskSpec {
        title: "Sahə müşahidəsi",
        desc: "2 fermer təsərrüfatında müşahidə və fotolar.",
        target: "team:3",
        due_days: -8,
        weight: 1.0,
        rubric: Some(0),
        kind: "any",
        skills: &[("product", 1.0)],
    },
    TaskSpec {
        title: "İstifadəçi testi hesabatı",
        desc: "5 test sessiyasının nəticələri.",
        target: "team:4",
        due_days: 8,
        weight: 1.0,
        rubric: Some(1),
        kind: "any",
        skills: &[("product", 0.5), ("data_ai", 0.5)],
    },
    TaskSpec {
        title: "AI agent prototipi",
        desc: "Komandanız üçün bir işi avtomatlaşdıran agent.",
        target: "user:0",
        due_days: 3,
        weight: 1.0,
        rubric: Some(1),
        kind: "any",
        skills: &[("data_ai", 1.0), ("tech", 0.5)],
    },
    TaskSpec {
        title: "Fərdi refleksiya: 1-ci ay",
        desc: "Nə öyrəndiniz, nə çətin oldu, növbəti ay üçün bir hədəf.",
        target: "user:5",
        due_days: -20,
        weight: 0.5,
        rubric: None,
        kind: "text",
        skills: &[("team", 1.0)],
    },
];

const COMMENTS_OK: &[&str] = &[
    "Yaxşı iş. Faktlar aydındır, növbəti addımda rəqəmləri artırın.",
    "Problem dəqiq yazılıb. Müştəri sitatları çox faydalıdır.",
    "Qəbul. Təqdimatı bir az qısaltsanız daha güclü olar.",
    "Səliqəli və əsaslandırılmış iş.",
];
const COMMENTS_REV: &[&str] = &[
    "Problem hələ çox genişdir. Bir seqment seçin və yenidən göndərin.",
    "Sübut azdır: ən az 3 müsahibədən konkret nəticə əlavə edin.",
    "Metrik göstərilməyib. Hansı rəqəm uğuru göstərəcək?",
];

/// Create the demo organisation; returns its id. Requires `DEMO_PASSWORD`.
pub async fn seed(pool: &PgPool, password: &str) -> R<i64> {
    let exists: Option<(i64,)> = sqlx::query_as("select id from orgs where slug = $1")
        .bind(DEMO_ORG_SLUG)
        .fetch_optional(pool)
        .await?;
    if let Some((id,)) = exists {
        tracing::info!("demo org exists (id {id}); use --reset to recreate");
        return Ok(id);
    }
    let hash = hash_password(password).map_err(|e| format!("{e:?}"))?;
    let mut rng = Lcg(2026);
    let now = Utc::now();
    let days = |d: f64| now - Duration::seconds((d * 86400.0) as i64);

    let (org,): (i64,) =
        sqlx::query_as("insert into orgs (slug, name) values ($1, $2) returning id")
            .bind(DEMO_ORG_SLUG)
            .bind("ASOİU İnkubasiya Mərkəzi (demo)")
            .fetch_one(pool)
            .await?;
    let coord = user(
        pool,
        Some(org),
        "koordinator",
        "Leyla Məmmədova",
        &hash,
        "coordinator",
    )
    .await?;
    let (prog,): (i64,) = sqlx::query_as(
        "insert into programs (org_id, name, kind, starts_on, ends_on, created_at)
         values ($1, 'Startap İnkubasiyası 2026 Payiz', 'incubation', (now() - interval '50 days')::date,
                 (now() + interval '40 days')::date, now() - interval '55 days') returning id",
    )
    .bind(org)
    .fetch_one(pool)
    .await?;
    member(pool, prog, coord, "coordinator").await?;

    // skills
    let mut skill_ids = std::collections::HashMap::new();
    for (i, (code, az, en)) in DEFAULT_SKILLS.iter().enumerate() {
        let (id,): (i64,) = sqlx::query_as(
            "insert into skills (program_id, code, name_az, name_en, position) values ($1, $2, $3, $4, $5) returning id",
        )
        .bind(prog)
        .bind(code)
        .bind(az)
        .bind(en)
        .bind(i as i32)
        .fetch_one(pool)
        .await?;
        skill_ids.insert(*code, id);
    }

    // tracks and modules
    let mut track_ids = Vec::new();
    for (i, (name, color)) in [
        ("Startap əsasları", "a"),
        ("Məhsul və MVP", "b"),
        ("AI alətləri", "c"),
    ]
    .iter()
    .enumerate()
    {
        let (id,): (i64,) = sqlx::query_as(
            "insert into tracks (program_id, name, color, position) values ($1, $2, $3, $4) returning id",
        )
        .bind(prog)
        .bind(name)
        .bind(color)
        .bind(i as i32)
        .fetch_one(pool)
        .await?;
        track_ids.push(id);
    }
    let mut mod_ids: std::collections::HashMap<&str, i64> = std::collections::HashMap::new();
    for m in MODULES {
        let (id,): (i64,) = sqlx::query_as(
            "insert into modules (program_id, track_id, title, summary, pos_x, pos_y, xp, check_kind)
             values ($1, $2, $3, $4, $5, $6, $7, $8) returning id",
        )
        .bind(prog)
        .bind(track_ids[m.track])
        .bind(m.title)
        .bind(m.summary)
        .bind(m.x)
        .bind(m.y)
        .bind(m.xp)
        .bind(m.check)
        .fetch_one(pool)
        .await?;
        mod_ids.insert(m.key, id);
        let mut pos = 0;
        for (title, body) in m.topics {
            pos += 1;
            let kind = if title.starts_with("Material") {
                "material"
            } else {
                "topic"
            };
            let url = (kind == "material").then_some("https://qr.munsif.im/");
            sqlx::query("insert into module_items (module_id, kind, title, body, url, position) values ($1, $2, $3, $4, $5, $6)")
                .bind(id)
                .bind(kind)
                .bind(title.trim_start_matches("Material: "))
                .bind(body)
                .bind(url)
                .bind(pos)
                .execute(pool)
                .await?;
        }
        for (q, opts, ans) in m.quiz {
            pos += 1;
            sqlx::query("insert into module_items (module_id, kind, title, quiz, position) values ($1, 'quiz', $2, $3, $4)")
                .bind(id)
                .bind(q)
                .bind(json!({"options": opts, "answer": ans}))
                .bind(pos)
                .execute(pool)
                .await?;
        }
        if let Some((t, b)) = m.practical {
            pos += 1;
            sqlx::query("insert into module_items (module_id, kind, title, body, position) values ($1, 'practical', $2, $3, $4)")
                .bind(id)
                .bind(t)
                .bind(b)
                .bind(pos)
                .execute(pool)
                .await?;
        }
        for (code, w) in m.skills {
            sqlx::query("insert into module_skill_weights (module_id, skill_id, weight) values ($1, $2, $3)")
                .bind(id)
                .bind(skill_ids[code])
                .bind(w)
                .execute(pool)
                .await?;
        }
    }
    for m in MODULES {
        for p in m.prereqs {
            sqlx::query("insert into module_prereqs (module_id, prereq_id) values ($1, $2)")
                .bind(mod_ids[m.key])
                .bind(mod_ids[p])
                .execute(pool)
                .await?;
        }
    }

    // mentors
    let mut mentors = Vec::new();
    for (u, n) in [
        ("mentor.rauf", "Rauf Həsənov"),
        ("mentor.nigar", "Nigar Əliyeva"),
        ("mentor.tural", "Tural Quliyev"),
    ] {
        let id = user(pool, Some(org), u, n, &hash, "mentor").await?;
        member(pool, prog, id, "mentor").await?;
        mentors.push(id);
    }

    // teams and participants
    let mut teams = Vec::new();
    let mut people: Vec<(i64, String, usize, u64)> = Vec::new(); // (id, name, team index, strength)
    for (ti, (tname, strength)) in TEAMS.iter().enumerate() {
        let (tid,): (i64,) = sqlx::query_as(
            "insert into teams (program_id, name, created_at) values ($1, $2, now() - interval '48 days') returning id",
        )
        .bind(prog)
        .bind(tname)
        .fetch_one(pool)
        .await?;
        teams.push(tid);
        sqlx::query(
            "insert into mentor_assignments (program_id, mentor_id, team_id) values ($1, $2, $3)",
        )
        .bind(prog)
        .bind(mentors[ti / 2])
        .bind(tid)
        .execute(pool)
        .await?;
        for k in 0..4 {
            let (u, n) = PEOPLE[ti * 4 + k];
            let uid = user(pool, Some(org), &ascii_username(u), n, &hash, "participant").await?;
            member(pool, prog, uid, "participant").await?;
            sqlx::query("insert into team_members (team_id, user_id) values ($1, $2)")
                .bind(tid)
                .bind(uid)
                .execute(pool)
                .await?;
            let s = (*strength as i64 + rng.below(21) as i64 - 10).clamp(10, 100) as u64;
            people.push((uid, n.to_string(), ti, s));
            log(
                pool,
                org,
                prog,
                uid,
                "joined",
                n,
                47.0 - rng.below(3) as f64,
            )
            .await?;
        }
    }

    // module progress: follow a fixed learning order, strength decides how far
    let order = [
        "A1", "C1", "B1", "A2", "C2", "B2", "A3", "C3", "B3", "C4", "B4", "A4",
    ];
    for (uid, name, _ti, s) in &people {
        let n_done = ((*s as f64 / 100.0) * 9.0).round() as usize + rng.below(2) as usize;
        let n_done = n_done.min(order.len());
        let inactive = *s < 30;
        for (i, key) in order.iter().enumerate().take(n_done) {
            let spec = MODULES.iter().find(|m| m.key == *key).unwrap();
            let ago = if inactive {
                40.0 - i as f64 * 3.0
            } else {
                44.0 - i as f64 * (40.0 / n_done.max(1) as f64)
            };
            let ago = ago.max(0.5);
            let quiz = (spec.check == "quiz").then_some(0.6 + (rng.below(5) as f64) * 0.1);
            let verified = (spec.check == "practical").then_some(mentors[0]);
            sqlx::query(
                "insert into module_progress (user_id, module_id, status, started_at, completed_at, quiz_score, verified_by, practical_text)
                 values ($1, $2, 'done', $3, $4, $5, $6, $7)",
            )
            .bind(uid)
            .bind(mod_ids[key])
            .bind(days(ago + 2.0))
            .bind(days(ago))
            .bind(quiz.map(|q: f64| q.min(1.0)))
            .bind(verified)
            .bind((spec.check == "practical").then_some("Hesabat komanda qovluğundadır, əsas nəticələr yuxarıda."))
            .execute(pool)
            .await?;
            sqlx::query(
                "insert into module_item_marks (user_id, item_id, marked_at)
                 select $1, id, $3 from module_items where module_id = $2 and kind in ('topic', 'material')",
            )
            .bind(uid)
            .bind(mod_ids[key])
            .bind(days(ago + 1.0))
            .execute(pool)
            .await?;
            log(pool, org, prog, *uid, "module_done", spec.title, ago).await?;
        }
        // next module: in progress or pending practical
        if n_done < order.len() && !inactive {
            let key = order[n_done];
            let spec = MODULES.iter().find(|m| m.key == key).unwrap();
            let pending = spec.check == "practical" && rng.chance(60);
            sqlx::query(
                "insert into module_progress (user_id, module_id, status, started_at, practical_text, practical_url)
                 values ($1, $2, $3, now() - interval '1 day', $4, $5)",
            )
            .bind(uid)
            .bind(mod_ids[key])
            .bind(if pending { "pending" } else { "in_progress" })
            .bind(pending.then(|| format!("{name}: işin qısa təsviri və nəticələr.")))
            .bind(pending.then_some("https://example.org/demo"))
            .execute(pool)
            .await?;
            sqlx::query(
                "insert into module_item_marks (user_id, item_id)
                 select $1, id from module_items where module_id = $2 and kind in ('topic', 'material') order by position limit 1",
            )
            .bind(uid)
            .bind(mod_ids[key])
            .execute(pool)
            .await?;
            if pending {
                log(pool, org, prog, *uid, "practical_sent", spec.title, 0.8).await?;
            }
        }
    }

    // recent logins: everyone except the weakest participants was active this week
    for (uid, _name, _ti, s) in &people {
        if *s >= 35 {
            let ago = 0.1 + rng.below(50) as f64 / 10.0;
            log(pool, org, prog, *uid, "login", "", ago).await?;
        }
    }

    // rubrics
    let mut rubrics = Vec::new();
    for (name, crit) in [
        (
            "Startap tapşırığı",
            vec![
                ("Problem aydınlığı", 5, 2.0),
                ("Həllin əsaslandırılması", 5, 2.0),
                ("Data və sübut", 5, 1.0),
                ("Təqdimat keyfiyyəti", 5, 1.0),
            ],
        ),
        (
            "Texniki iş",
            vec![
                ("Funksionallıq", 10, 2.0),
                ("Alət və kod keyfiyyəti", 5, 1.0),
                ("Sənədləşmə", 5, 1.0),
            ],
        ),
    ] {
        let (rid,): (i64,) =
            sqlx::query_as("insert into rubrics (program_id, name) values ($1, $2) returning id")
                .bind(prog)
                .bind(name)
                .fetch_one(pool)
                .await?;
        let mut cids = Vec::new();
        for (i, (t, m, w)) in crit.iter().enumerate() {
            let (cid,): (i64,) = sqlx::query_as(
                "insert into rubric_criteria (rubric_id, title, max_score, weight, position) values ($1, $2, $3, $4, $5) returning id",
            )
            .bind(rid)
            .bind(t)
            .bind(m)
            .bind(w)
            .bind(i as i32)
            .fetch_one(pool)
            .await?;
            cids.push((cid, *m, *w));
        }
        rubrics.push((rid, cids));
    }

    // tasks, submissions, reviews
    let participants_only: Vec<i64> = people.iter().map(|p| p.0).collect();
    let mut task_ids = Vec::new();
    for spec in TASKS {
        let (kind, team, usr) = match spec.target.split_once(':') {
            Some(("team", i)) => ("team", Some(teams[i.parse::<usize>().unwrap()]), None),
            Some(("user", i)) => (
                "user",
                None,
                Some(participants_only[i.parse::<usize>().unwrap()]),
            ),
            _ => ("all", None, None),
        };
        let due = now.date_naive().and_hms_opt(14, 0, 0).unwrap().and_utc()
            + Duration::days(spec.due_days);
        let created = due - Duration::days(10);
        let (tid,): (i64,) = sqlx::query_as(
            "insert into tasks (program_id, title, description, assignee_kind, team_id, user_id, due_at, weight, rubric_id,
                                submission_kind, created_by, created_at)
             values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12) returning id",
        )
        .bind(prog)
        .bind(spec.title)
        .bind(spec.desc)
        .bind(kind)
        .bind(team)
        .bind(usr)
        .bind(due)
        .bind(spec.weight)
        .bind(spec.rubric.map(|r| rubrics[r].0))
        .bind(spec.kind)
        .bind(coord)
        .bind(created.min(now))
        .fetch_one(pool)
        .await?;
        task_ids.push(tid);
        for (sk, w) in spec.skills {
            sqlx::query(
                "insert into task_skill_weights (task_id, skill_id, weight) values ($1, $2, $3)",
            )
            .bind(tid)
            .bind(skill_ids[sk])
            .bind(w)
            .execute(pool)
            .await?;
        }
        // owners
        let owners: Vec<(Option<i64>, Option<i64>, usize, u64, i64)> = match kind {
            "team" => {
                let ti = teams.iter().position(|x| Some(*x) == team).unwrap();
                let m = people.iter().find(|p| p.2 == ti).unwrap();
                vec![(team, None, ti, TEAMS[ti].1, m.0)]
            }
            "user" => {
                let p = people.iter().find(|p| Some(p.0) == usr).unwrap();
                vec![(None, usr, p.2, p.3, p.0)]
            }
            _ => teams
                .iter()
                .enumerate()
                .map(|(ti, t)| {
                    let m = people
                        .iter()
                        .filter(|p| p.2 == ti)
                        .nth(rng.below(4) as usize)
                        .unwrap();
                    (Some(*t), None, ti, TEAMS[ti].1, m.0)
                })
                .collect(),
        };
        for (oteam, ouser, ti, strength, submitter) in owners {
            let due_ago = -(spec.due_days as f64); // positive when due is in the past
                                                   // does the owner hand in?
            let hand_in = if spec.due_days > 0 {
                spec.due_days < 6 && rng.chance(strength / 2)
            } else {
                rng.chance(35 + strength * 2 / 3)
            };
            if !hand_in {
                if spec.due_days > 0 && rng.chance(50) {
                    sqlx::query("insert into task_starts (task_id, owner_team_id, owner_user_id, started_by) values ($1, $2, $3, $4)")
                        .bind(tid)
                        .bind(oteam)
                        .bind(ouser)
                        .bind(submitter)
                        .execute(pool)
                        .await?;
                }
                continue;
            }
            let late = spec.due_days <= 0 && !rng.chance(strength);
            let sub_ago = if spec.due_days > 0 {
                rng.below(3) as f64 + 0.3
            } else if late {
                (due_ago - 1.5).max(0.2)
            } else {
                due_ago + 1.0 + rng.below(3) as f64
            };
            let reviewed = spec.due_days < -6 || (spec.due_days <= 0 && rng.chance(40));
            // first version, maybe revise then a second version
            let revise_first = reviewed && rng.chance(100 - strength);
            let mut versions = vec![sub_ago];
            if revise_first && sub_ago > 3.0 {
                versions.push(sub_ago - 2.5);
            }
            let rubric = spec.rubric.map(|r| &rubrics[r]);
            for (vi, ago) in versions.iter().enumerate() {
                let version = vi as i32 + 1;
                let link = (spec.kind != "text").then(|| {
                    format!(
                        "https://docs.example.org/{}/{}",
                        TEAMS[ti].0.to_lowercase().replace(' ', "-"),
                        tid
                    )
                });
                let body = (spec.kind == "text" || spec.kind == "any")
                    .then(|| format!("{}: {} (versiya {version}).", TEAMS[ti].0, spec.desc));
                let (sid,): (i64,) = sqlx::query_as(
                    "insert into submissions (task_id, owner_team_id, owner_user_id, submitted_by, version, link, body, submitted_at)
                     values ($1, $2, $3, $4, $5, $6, $7, $8) returning id",
                )
                .bind(tid)
                .bind(oteam)
                .bind(ouser)
                .bind(submitter)
                .bind(version)
                .bind(&link)
                .bind(&body)
                .bind(days(*ago))
                .fetch_one(pool)
                .await?;
                log(
                    pool,
                    org,
                    prog,
                    submitter,
                    "submitted",
                    &format!("{} (v{version})", spec.title),
                    *ago,
                )
                .await?;
                let last = vi + 1 == versions.len();
                let do_review = reviewed && (!last || !revise_first || versions.len() > 1);
                if !do_review {
                    continue;
                }
                let accept = !(revise_first && vi == 0 && versions.len() > 1);
                let reviewer = mentors[ti / 2];
                let (scores, total) = match rubric {
                    Some((_, cids)) => {
                        let mut map = serde_json::Map::new();
                        let mut num = 0.0;
                        let mut den = 0.0;
                        for (cid, max, w) in cids {
                            let base = (*max as f64) * (strength as f64 / 100.0);
                            let jitter = rng.below(3) as f64 - 1.0;
                            let mut sc = (base + jitter).round().clamp(1.0, *max as f64);
                            if !accept {
                                sc = (sc - 1.0).max(1.0);
                            }
                            map.insert(cid.to_string(), json!(sc as i64));
                            num += w * sc / *max as f64;
                            den += w;
                        }
                        (serde_json::Value::Object(map), Some(num / den))
                    }
                    None => (json!({}), None),
                };
                let comment = if accept {
                    COMMENTS_OK[rng.below(COMMENTS_OK.len() as u64) as usize]
                } else {
                    COMMENTS_REV[rng.below(COMMENTS_REV.len() as u64) as usize]
                };
                sqlx::query(
                    "insert into reviews (submission_id, reviewer_id, scores, total, comment, decision, created_at)
                     values ($1, $2, $3, $4, $5, $6, $7)",
                )
                .bind(sid)
                .bind(reviewer)
                .bind(scores)
                .bind(total)
                .bind(comment)
                .bind(if accept { "accepted" } else { "revise" })
                .bind(days((ago - 1.0).max(0.1)))
                .execute(pool)
                .await?;
                log(
                    pool,
                    org,
                    prog,
                    reviewer,
                    if accept {
                        "review_accepted"
                    } else {
                        "review_revise"
                    },
                    &format!("{}: {}", spec.title, TEAMS[ti].0),
                    (ago - 1.0).max(0.1),
                )
                .await?;
            }
        }
    }

    // milestones
    let ms = [
        (
            "Problem təsdiqi",
            vec![mod_ids["A1"], mod_ids["A2"]],
            vec![task_ids[1]],
        ),
        ("MVP", vec![mod_ids["B2"], mod_ids["B3"]], vec![task_ids[5]]),
        ("DemoDay hazırlığı", vec![mod_ids["A4"]], vec![task_ids[7]]),
    ];
    let mut ms_ids = Vec::new();
    for (i, (title, mods, tasks)) in ms.iter().enumerate() {
        let (mid,): (i64,) = sqlx::query_as(
            "insert into milestones (program_id, title, position) values ($1, $2, $3) returning id",
        )
        .bind(prog)
        .bind(title)
        .bind(i as i32)
        .fetch_one(pool)
        .await?;
        for m in mods {
            sqlx::query(
                "insert into milestone_requirements (milestone_id, module_id) values ($1, $2)",
            )
            .bind(mid)
            .bind(m)
            .execute(pool)
            .await?;
        }
        for t in tasks {
            sqlx::query(
                "insert into milestone_requirements (milestone_id, task_id) values ($1, $2)",
            )
            .bind(mid)
            .bind(t)
            .execute(pool)
            .await?;
        }
        ms_ids.push(mid);
    }
    for t in teams.iter().take(2) {
        sqlx::query("insert into milestone_status (milestone_id, team_id, approved_by, approved_at) values ($1, $2, $3, now() - interval '9 days')")
            .bind(ms_ids[0])
            .bind(t)
            .bind(coord)
            .execute(pool)
            .await?;
        log(
            pool,
            org,
            prog,
            coord,
            "gate_approved",
            "Problem təsdiqi",
            9.0,
        )
        .await?;
    }

    // invites with fixed demo codes
    for (code, role) in [("DEMO2026", "participant"), ("MENTOR26", "mentor")] {
        sqlx::query("insert into invites (program_id, code, role, max_uses, created_by) values ($1, $2, $3, 100, $4)")
            .bind(prog)
            .bind(code)
            .bind(role)
            .bind(coord)
            .execute(pool)
            .await?;
    }

    // a second, small organisation so the root panel and isolation are visible
    let (org2,): (i64,) = sqlx::query_as("insert into orgs (slug, name) values ('baku-accel-demo', 'Bakı Akselerator (demo)') returning id")
        .fetch_one(pool)
        .await?;
    let c2 = user(
        pool,
        Some(org2),
        "koordinator2",
        "Elnur Hacıyev",
        &hash,
        "coordinator",
    )
    .await?;
    let (p2,): (i64,) = sqlx::query_as(
        "insert into programs (org_id, name, kind, starts_on, ends_on) values ($1, 'Akselerasiya 2027 Yaz', 'acceleration', now()::date, (now() + interval '90 days')::date) returning id",
    )
    .bind(org2)
    .fetch_one(pool)
    .await?;
    member(pool, p2, c2, "coordinator").await?;
    tracing::info!("seeded demo org {org} with programme {prog}");
    Ok(org)
}
