# Yerləşdirmə (Coolify) və köhnə munsif.im-dən keçid

Bu sənəd munsif.im v2-ni (Rust) Coolify-da işə salmağı və köhnə Node tətbiqindən
(DemoDayMark, SQLite) keçidi təsvir edir. Komandalar nümunədir; şifrələri heç vaxt
sənədə, çata və ya git-ə yazmayın.

## 1. Nə lazımdır

- Coolify-da bir **PostgreSQL** resursu: `postgres:17-alpine` (17 və ya köhnə;
  image-dəki `pg_dump` 17-dir, daha yeni serveri yedəkləyə bilməz).
- Bir **Application** resursu: GitHub `Kadimoff/munsifim`, branch `main`,
  Build Pack **Dockerfile** (repo kökündəki `Dockerfile`).
- Bir davamlı volume: `/app/data` (yüklənən fayllar, DemoDay PDF-ləri, yedəklər).

## 2. Coolify addımları

1. **Resources > New > Database > PostgreSQL**, image `postgres:17-alpine`.
   Ad: `munsifim-db`. "Make it publicly available" söndürülü qalsın.
   Yaradılandan sonra "Postgres URL (internal)" dəyərini kopyalayın.
2. **Resources > New > Application > Public/Private Repository (GitHub App)**:
   - Repository: `Kadimoff/munsifim`, Branch: `main`
   - Build Pack: **Dockerfile**, Dockerfile location: `/Dockerfile`
   - Ports Exposes: `3000`
   - Domains: əvvəl test üçün `https://v2.munsif.im` (keçiddə `https://munsif.im`)
   - Healthcheck: image-də var (`/app/munsifim healthcheck`, `/api/health`); Coolify
     healthcheck-i açsanız yol `/api/health`, port `3000`.
3. **Storages > Add > Volume**: Name `munsifim-data`, Destination path `/app/data`.
4. **Environment Variables** (aşağıdakı cədvəl). Şifrəli dəyərləri "Is Secret"
   kimi işarələyin, "Build Variable" etməyin.
5. **General > Build**: "Include Source Commit in Build" açın (versiya `/api/health`-də
   `rev` kimi görünür).
6. **Deploy**. İlk build 25-40 dəqiqə çəkir (alətlər + asılılıqlar). Sonrakı
   build-lər Docker keşi ilə yalnız tətbiqi yığır.
7. Yoxlama: `https://v2.munsif.im/api/health` -> `{"ok":true,"version":"0.1.0","rev":"...","db":"ok",...}`.

### Mühit dəyişənləri

| Dəyişən | Məcburi | Nümunə / qeyd |
|---|---|---|
| `DATABASE_URL` | bəli | Coolify-dakı Postgres-in daxili URL-i (`postgres://user:pass@munsifim-db:5432/postgres`) |
| `ROOT_USERNAME` | ilk start | Platforma admini, məsələn `root` |
| `ROOT_PASSWORD_HASH` | ilk start | Argon2id hash. Yaratmaq: lokal `NEW_PASSWORD='...' munsifim hash-password` (şifrə env-dən oxunur, ekrana yalnız hash çıxır). Hash-da `$` var: Coolify-da **"Is Literal"** və "Is Secret" işarələyin, yoxsa `$...` dəyişən kimi açılar |
| `PUBLIC_URL` | tövsiyə | `https://munsif.im`; QR kodlardakı linklər bununla qurulur |
| `DD_DEFAULT_ORG` | tövsiyə | Köhnə `/stage`, `/timer`, `/speaker`, `/reveal` linklərinin gedəcəyi təşkilat slug-ı |
| `LEGACY_IMPORT_PATH` | yalnız keçid | `/app/data/legacy/ignite.db`; start zamanı bir dəfə import (təkrar startda ledger səbəbindən heç nə dəyişmir) |
| `LEGACY_IMPORT_ORG_MAP` | yalnız keçid | `root=munsif` kimi; köhnə root təşkilatının yeni slug-ı |
| `LEGACY_IMPORT_UPLOADS` | yalnız keçid | `/app/data/legacy/uploads`; köhnə PDF-lər (olmasa fayllar "itkin" sayılır) |
| `COOKIE_SECURE` | image-də `1` | HTTPS arxasında `1` qalsın |
| `BACKUP_KEEP` | image-də `10` | Saxlanan miqrasiya yedəklərinin sayı |
| `RUST_LOG` | image-də | `info,sqlx=warn` |

Image-də hazır olanlar (dəyişməyin): `LEPTOS_SITE_ADDR=0.0.0.0:3000`,
`LEPTOS_SITE_ROOT=/app/site`, `STYLE_DIR=/app/style`, `DATA_DIR=/app/data`,
`PG_DUMP=/usr/lib/postgresql/17/bin/pg_dump`, `PRE_MIGRATE_CMD=/app/bin/pre-migrate-backup.sh`.

`ROOT_PASSWORD` (açıq şifrə) yalnız lokal inkişaf üçündür. Root hesabı yalnız
yoxdursa yaradılır; mövcud istifadəçi heç vaxt dəyişdirilmir (eyni adlı
istifadəçi varsa log-da xəbərdarlıq olur).

### Start ardıcıllığı (konteynerin içində)

1. PostgreSQL-ə qoşulur.
2. Gözləyən miqrasiya varsa və baza boş deyilsə: `PRE_MIGRATE_CMD` ->
   `pg_dump -Fc` -> `/app/data/backups/pre-migrate-<vaxt>.dump` (son 10-u saxlanır).
   Yedək alınmasa miqrasiya edilmir, konteyner dayanır.
3. Miqrasiyalar.
4. Root hesabı (`ROOT_USERNAME` + `ROOT_PASSWORD_HASH`), yalnız yoxdursa.
5. `LEGACY_IMPORT_PATH` varsa: import (öncə `pre-import-*.sql` yedəyi), log-a yalnız
   saylar və hər proqram üçün `ranking EQUAL`/`MISMATCH`; nəticə `/api/health`-də
   `legacy_import` sahəsində. Uyğunsuzluqda heç nə yazılmır, server yenə açılır.
6. Server `0.0.0.0:3000`.

Əl ilə əmrlər (Coolify > Application > Terminal):

```sh
/app/munsifim import-legacy /app/data/legacy/ignite.db --org-map root=munsif --uploads /app/data/legacy/uploads --dry-run
NEW_PASSWORD='...' /app/munsifim set-password <istifadəçi>
/app/munsifim audit-passwords      # yalnız saylar: neçə hesabın hash-ı qəbul olunur
```

## 3. Köhnə tətbiqdən keçid planı

Hazırlıq (bir gün əvvəl):

1. v2-ni `v2.munsif.im`-də yuxarıdakı kimi qaldırın, `LEGACY_IMPORT_*` olmadan.
2. Canlı SQLite-ın təzə surəti ilə **məşq**: faylı `/app/data/legacy/`-ə qoyun,
   `import-legacy ... --dry-run`, sonra real import. Hər proqram `ranking EQUAL`
   olmalıdır. Koordinatorlar köhnə şifrə ilə daxil olmağı yoxlasın.
3. Məşqdən sonra bazanı təmizləyin (Coolify-da Postgres resursunu silib yenidən
   yaradın və ya `drop schema public cascade; create schema public;`), sonra tətbiqi
   restart edin (miqrasiyalar təzədən).

Keçid günü (DemoDay olmayan vaxtda, ~30 dəqiqə):

1. **Yazını dayandırın**: köhnə Node tətbiqini Coolify-da Stop edin (və ya
   texniki xidmət səhifəsi). Bundan sonra köhnə bazaya heç kim yaza bilməz.
2. **Son surət**: köhnə konteynerdə `sqlite3 /app/data/ignite.db ".backup /app/data/ignite-final.db"`
   (WAL ilə tutarlı surət; konteynerdə `sqlite3` yoxdursa tətbiq dayandıqdan sonra
   `ignite.db` faylını `-wal`/`-shm` faylları ilə birlikdə köçürün). Faylı və `uploads/` qovluğunu v2-nin volume-una
   `/app/data/legacy/` altına köçürün (Coolify serverində `docker cp`), sonra
   konteynerdə sahibini düzəldin: `docker exec -u 0 <v2-konteyner> chown -R 10001:10001 /app/data/legacy`.
   Bu fayl real datadır: importdan sonra silin (`/app/data/backups` yedəkləri qalır).
3. **Import**: Coolify Terminal-da əvvəl `--dry-run`, sonra real əmr
   (və ya `LEGACY_IMPORT_PATH` təyin edib Redeploy). Hesabatda bütün proqramlar
   `ranking EQUAL`, "committed".
4. **Yoxlama** `v2.munsif.im`-də: koordinator girişi, arxiv proqramın nəticələri,
   bir komanda linki (`/t/<kod>`), `/api/health`.
5. **Domen**: köhnə tətbiqdən `munsif.im` domenini silin, v2-yə `https://munsif.im`
   (və `https://www.munsif.im` yönləndirmə) əlavə edin, `PUBLIC_URL=https://munsif.im`,
   Redeploy. Coolify sertifikatı özü alır.
6. Köhnə tətbiq ən azı 2 həftə dayandırılmış (silinməmiş) qalır.

Geri qayıtma (problem olarsa):

1. Domeni v2-dən silin, köhnə tətbiqə qaytarın, köhnə tətbiqi Start edin. Köhnə
   SQLite toxunulmayıb (import yalnız surətdən oxuyur).
2. Keçiddən sonra v2-də yaranan yeni qiymətlər köhnə tətbiqə avtomatik keçmir;
   geri qayıtma yalnız keçid günü, yeni DemoDay başlamazdan əvvəl təhlükəsizdir.
3. v2 bazasını bərpa etmək lazım olsa: `/app/data/backups/pre-import-*.sql`
   (`psql "$DATABASE_URL" -f ...` boş bazaya) və ya `pre-migrate-*.dump`
   (`pg_restore --clean --no-owner -d "$DATABASE_URL" ...`).

## 4. Münsif və koordinatorlara xəbər

Koordinatorlara:

- Giriş eyni ünvandadır: `https://munsif.im/login`, istifadəçi adı və şifrə eynidir.
  Şifrəsi köçməyən hesablar (köhnə formatlı hash) üçün root yeni şifrə verir.
- Yeni ünvanlar: DemoDay hazırlığı `/demoday`, canlı panel `/demoday/live`,
  pult (telefon) `/demoday/pult`, QR çapı `/demoday/qr`, tarixçə `/demoday/history`.
  Köhnə `/admin`, `/admin/pult`, `/admin/qr`, `/admin/setup` avtomatik bura yönləndirilir.
- Proqramın təlim hissəsi (xəritə, tapşırıqlar, mentorlar) `/panel`-dədir.
- Ekran linkləri dəyişmir: `/o/<slug>/stage`, `/timer`, `/speaker`, `/reveal`.

Münsiflərə:

- Köhnə münsif sessiyaları və istifadə olunmamış bir dəfəlik QR-lar köçmür:
  **hər münsif üçün yeni QR çap edin** (`/demoday/qr`) və ya ümumi QR-ı açın (`/jp/<kod>`).
- Bal vermə ekranı eynidir (telefon, meyarlar, oflayn növbə).

Komandalara:

- Komanda linkləri (`/t/<kod>`) eyni qalır; köhnə `/team` ünvanı `/komanda`-ya gedir.
- Yüklənmiş PDF-lər köçürülür (köhnə `uploads` qovluğu verilibsə).

## 5. Lokal yoxlama (Docker olmadan)

`tools/docker-dryrun.sh` Dockerfile-dakı addımları təmiz `git archive` qovluğunda
təkrarlayır (alətlərin versiyası, `cargo chef`, `cargo leptos build --release`,
runtime qovluğu `/app` kimi), binary-ni müvəqqəti bazaya qarşı işə salır və
`/api/health`, `healthcheck`, `PRE_MIGRATE_CMD` yedəyini yoxlayır.
