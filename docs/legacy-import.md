# Köhnə munsif.im məlumatlarının importu

`munsifim import-legacy` köhnə Node tətbiqinin (DemoDayMark) SQLite faylını
yeni platformaya (PostgreSQL) köçürür: təşkilatlar, koordinatorlar, proqramlar
(aktiv və arxiv), komandalar, münsiflər, meyarlar, qiymətlər, qiymət tarixçəsi,
komanda faylları, komanda linkləri, açıqlama snapshot-u və yekun sıra.

## Əmr

```sh
munsifim import-legacy <ignite.db> [--org-map köhnə=yeni,...] [--uploads DIR]
                       [--dry-run] [--no-backup] [--force] [--counts-only] [--json FILE]
```

| Seçim | Nə edir |
|---|---|
| `--dry-run` | Hər şeyi oxuyur, yoxlayır, hesabat verir, heç nə yazmır |
| `--org-map root=munsif` | Köhnə təşkilat slug-ını yenisinə bağlayır (yeni slug yoxdursa yaradılır) |
| `--uploads DIR` | Köhnə `uploads` qovluğu: fayllar `DATA_DIR`-ə kopyalanır; tapılmayan fayl "itkin" kimi qeyd olunur |
| `--no-backup` | `pg_dump` etmədən (yalnız test üçün) |
| `--force` | Eyni məzmun başqa fayldan artıq gətirilibsə də yenidən gətir |
| `--counts-only` | Hesabatda ad və bal yoxdur: yalnız saylar və hər proqram üçün `ranking EQUAL/MISMATCH` (real data ilə məşq və log üçün) |
| `--json FILE` | Hesabatı JSON kimi yaz (adlar daxil, faylı qoruyun) |

Mühit: `DATABASE_URL` (hədəf), `DATA_DIR`, `PG_DUMP` və ya `PG_BIN` (pg_dump yolu).
`pg_dump` işləməsə (məsələn, bu hostda `LD_LIBRARY_PATH` lazımdır, bax `munsifim-ops/pg.sh`)
import heç nə yazmadan dayanır: "pg_dump failed ...; nothing imported".

Nümunə (lokal, v16 fixture):

```
source crates/server/tests/fixtures/legacy/v16.db (schema v16, sha256 70b2dc686129)
backup: .../data-dd/backups/pre-import-20261128-000557.sql
orgs created: ignite, idda
coordinators: admin (old root), idda-coord
- [1] Ignite DemoDay (archived, root -> ignite): teams 8, jurors 4, criteria 6, scores 16, history 16, files 2 (copied 1, missing 1), ranking EQUAL
- [2] TechConnect Hakaton (active, root -> ignite): teams 4, jurors 3, criteria 6, scores 12, history 14, ranking EQUAL
- [3] IDDA Hakaton 2026 Hakaton (active, idda -> idda): teams 3, jurors 3, criteria 6, scores 9, history 9, team links 1, ranking EQUAL
committed
```

İkinci dəfə: hər proqram "skipped (already imported)".

Konteynerdə `LEGACY_IMPORT_PATH` (+ `LEGACY_IMPORT_ORG_MAP`, `LEGACY_IMPORT_UPLOADS`)
verilsə import start zamanı bir dəfə işləyir, log-a yalnız saylar yazılır, nəticə
`/api/health`-də `legacy_import` sahəsindədir (bax `docs/deploy.md`).

Real canlı surətlə məşq (2026-11-28, lokal, fayllarsız): bütün proqramlar
`ranking EQUAL`, ikinci import heç nə dəyişmədi, koordinatorların hamısının hash-ı
qəbul olunur (`munsifim audit-passwords`), PDF-lər surətdə olmadığından "itkin".

## Təhlükəsizlik

1. Mənbə fayl yerində açılmır: müvəqqəti surəti köhnə tətbiqin öz miqrasiyaları
   ilə (server/db.ts, v0..v16, Rust-a köçürülüb) son sxemə qaldırılır. Hər sxem
   versiyası qəbul olunur.
2. Yazmazdan əvvəl `pg_dump` (`DATA_DIR/backups/pre-import-*.sql`).
3. Bütün fayl bir PostgreSQL tranzaksiyasıdır.
4. Yazandan sonra hər proqramın yekun sırası PostgreSQL-dən yenidən hesablanır
   və mənbədən hesablanan sıra ilə müqayisə olunur (yer, yekun, DemoDay balı,
   giriş balı, münsif sayı). Bir fərq belə olsa hər şey geri qaytarılır.
5. Təkrar import heç nə dəyişmir: `dd_legacy_imports` (faylın sha256 + köhnə
   təşkilat və proqram id-si, üstəlik məzmun açarı: eyni proqramın başqa
   ehtiyat surəti).

## Nə necə köçür

- Təşkilat: slug eyni qalır (və ya `--org-map`). Yeni təşkilat yaradılır, yoxdursa.
- Koordinator: köhnə `admin` istifadəçisi yeni platformada `coordinator` olur.
  Argon2id hash-ı uyğundursa (köhnə tətbiq @node-rs/argon2 işlədir) eyni
  şifrə ilə daxil olur. Uyğun deyilsə hesab bağlı yaradılır, root yeni şifrə verir:
  `NEW_PASSWORD=... munsifim set-password <istifadəçi>`.
  Eyni istifadəçi adı artıq varsa koordinator ötürülür (hesabatda yazılır).
- Proqram: köhnə hər tədbir (`events`) yeni proqram + DemoDay olur; arxiv arxiv
  qalır (yalnız oxunur), aktiv aktiv.
- Qiymətlər, tarixçə (kim, nə vaxt, köhnə > yeni), münsif girişi, komanda kodları
  (eyni link işləyir), PDF metadata, açıqlama snapshot-u, son sıra (manual sıra da).
- Bal qaydaları köçürülmür, eynidir (docs/demoday.md).

## Test nəticəsi

Fixture-lər köhnə tətbiqin öz kodu ilə yaradılır (`tools/legacy/make-fixtures.mts`):
v3 və v6 (SQL ilə), v7..v11 (həmin buraxılışların donmuş kodu ilə:
`test/fixtures/legacy-*`), v16 (indiki kod: iki təşkilat, arxiv + aktiv
proqram, argon2 şifrəli koordinator, komanda linki, silinmiş komanda, dəyişən
qiymət). Hər fayl üçün Node tətbiqinin özünün hesabladığı sıra `expected.json`-a
yazılır.

`cargo test --release -p server --test dd_import`:

- 8 fayl (sxem v3, v6, v7, v8, v9, v10, v11, v16), 12 proqram, 72 komanda,
  149 qiymət, 151 tarixçə sətri gətirildi;
- 12 proqramın hamısında sıra Node tətbiqi ilə eynidir (Rust mənbə hesabı da,
  PostgreSQL-dən sonrakı hesab da);
- `--dry-run` heç nə yazmır; ikinci import heç nə dəyişmir; eyni məzmunlu başqa
  fayl tanınır;
- 5 fayl kopyalandı, 5 itkin fayl qeyd olundu;
- köhnə şifrə ilə koordinator girişi, köhnə komanda linki, arxiv proqramın
  donmuş açıqlaması işləyir.

## Canlıya keçid (təklif olunan addımlar)

1. Node tətbiqini dayandırın (yazı bitsin), `ignite.db`-nin surətini götürün
   (`sqlite3 ignite.db ".backup ignite-copy.db"`).
2. `munsifim import-legacy ignite-copy.db --org-map root=<slug> --uploads <uploads> --dry-run`
   və hesabatı oxuyun.
3. Eyni əmr `--dry-run` olmadan. Hesabatda hər proqram üçün "ranking EQUAL" olmalıdır.
4. Koordinatorlar köhnə şifrə ilə daxil olur; "password reset needed" yazılanlara
   `set-password`.
5. Köhnə ünvanlar: `/t/<kod>`, `/jp/<kod>`, `/o/<slug>/stage|timer|speaker|reveal`
   yeni tətbiqdə eyni yoldadır. Təşkilatsız `/stage`, `/timer`, `/speaker`,
   `/reveal` `DD_DEFAULT_ORG` təşkilatına (və ya aktiv DemoDay-i olan yeganə
   təşkilata) yönləndirilir. Köhnə panel ünvanları dəyişib: `/admin` canlı panel
   indi `/demoday/live`, `/admin/pult` `/demoday/pult`, `/admin/qr` `/demoday/qr`,
   komanda paneli `/team` indi `/komanda`.
6. Köçməyənlər: münsif sessiyaları və istifadə olunmamış bir dəfəlik münsif QR-ları
   (münsiflər yeni QR ilə daxil olur), komanda sessiyaları (komanda linki işləyir),
   köhnə audit jurnalı (qiymət tarixçəsi köçür).
