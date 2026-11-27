# Münsifim platforması (munsif.im v2) — məhsul spesifikasiyası

Status: qaralama v0.1 (owner tələbi, 2026-11-27). Owner: Kadimoff. Dil: AZ (əsas), EN.

## Niyə
Bu gün iki ayrı alət var:
- **munsif.im** (Node, `~/projects/DemoDayMark`): DemoDay münsif sistemi — münsif QR girişi, meyarlar üzrə bal, canlı panel, səhnə taymeri, nəticə açıqlaması, multi-tenant təşkilatlar, proqramlar (tədbirlər) və arxiv.
- **qr.munsif.im** (`~/projects/qr-munsif`): "AI Praktikum — Yol Xəritəsi": ad ilə giriş, mərhələ/mövzu xəritəsi, işarələnmiş irəliləyiş, admin CSV.

Owner bunları **Rust ilə (backend və frontend)** bir platformada birləşdirmək istəyir: inkubasiya və akselerasiya proqramlarında **tapşırıqların verildiyi, icrasının izləndiyi və qiymətləndirildiyi** sistem. Komanda və fərdin bilik/bacarığını ölçmək, tapşırıqları necə tamamladığını göstərmək, sonda münsif qiymətləndirməsi (DemoDay) ilə birləşdirmək.

## Rollar
- **root** — platforma sahibi: təşkilatlar, koordinatorlar, hər şeyə baxış.
- **koordinator** (təşkilat admini) — proqram yaradır, xəritə/modulları qurur, tapşırıq verir, komandaları idarə edir, nəticələri görür.
- **mentor** — ona bağlı komandaların tapşırıqlarını yoxlayır, rubrika ilə qiymət və rəy verir.
- **münsif** — DemoDay-də QR ilə daxil olur, meyarlar üzrə bal verir (mövcud munsif.im məntiqi).
- **iştirakçı** — fərdi şəxs; komandanın üzvü ola bilər və ya fərdi iştirak edir.

## Əsas anlayışlar (lüğət)
- **Təşkilat** — müştəri (universitet, inkubator, şirkət). Hər şey təşkilata görə izolə olunur.
- **Proqram** — inkubasiya, akselerasiya, hakaton, praktikum, bootcamp. Tarix aralığı, mərhələlər (stage gates), iştirakçılar, xəritə, tapşırıqlar, DemoDay. Proqram bitəndə arxivə keçir (oxuma rejimi).
- **Bilik xəritəsi** (qr.munsif.im-dən gələn məntiq) — proqramın öyrənmə yolu: **istiqamətlər** (track) → **modullar** (xəritədə düyün, ön şərtlərlə qraf) → modul daxilində **mövzular/materiallar** və **yoxlama** (quiz, praktik tapşırıq və ya mentor təsdiqi). Modul bitəndə XP və bacarıq balları qazanılır, növbəti modullar açılır.
- **Bacarıq** — ölçülən səriştə oxu (məs. Məhsul, Biznes model, Texniki icra, Data/AI, Təqdimat, Komanda işi). Hər modul və tapşırıq bir neçə bacarığa çəki ilə bal verir → profil radarı.
- **Tapşırıq** — koordinator/mentorun komandaya və ya fərdə verdiyi iş: təsvir, son tarix, çəki, rubrika, təhvil növü (link, fayl, mətn), status: verildi → icrada → təhvil verildi → yoxlanır → qəbul / yenidən işlə. Gecikmə qeydə alınır.
- **Rubrika** — meyarlar və bal şkalası (tapşırıq yoxlaması və DemoDay üçün eyni mexanizm).
- **Reytinq** — fərdi və komanda üzrə: modul XP + tapşırıq keyfiyyəti (rubrika balı × çəki) + vaxtında təhvil + DemoDay balı. Çəkilər proqram səviyyəsində tənzimlənir; formul şəffaf göstərilir ("bal haradan gəlib").
- **Mərhələ qapısı** (milestone) — məs. "Problem təsdiqi", "MVP", "İlk müştəri", "DemoDay". Komanda qapıdan keçmək üçün tələb olunan modul/tapşırıqları bitirməlidir; koordinator qapını təsdiqləyir.

## Ekranlar (v2 hədəf)
Public:
1. **Landing** (`/`, `/en/`) — peşəkar, "AI şablonu" kimi görünməyən dizayn (unslop). Platformanın 3 işi: öyrət (xəritə), icra etdir (tapşırıqlar), ölç (qiymətləndirmə + reytinq). Real məhsul ekranları, qiymət paketləri (yer tutucu), demo/giriş.
2. Giriş (`/login`), dəvət linki/QR ilə qeydiyyat (`/join/<kod>`), münsif QR (`/j/<kod>`).
3. İctimai reytinq lövhəsi (proqram açıq etsə) və DemoDay səhnə/nəticə ekranları (sonrakı mərhələ).

İştirakçı:
4. **Ana səhifə** — bu həftə nə etməliyəm: yaxın son tarixlər, davam edən modul, komanda xəbərləri.
5. **Bilik xəritəsi** — modullar qraf/xəritə kimi (bitmiş, açıq, kilidli), modul səhifəsi (mövzular, materiallar, yoxlama).
6. **Tapşırıqlar** — siyahı/kanban, tapşırıq səhifəsi, təhvil, mentor rəyi tarixçəsi.
7. **Profil** (səliqəli daxili profil) — şəxsi məlumat, komanda, bacarıq radarı, bitmiş modullar, nişanlar, tapşırıq tarixçəsi, reytinqdə yeri; parametrlər (şifrə, dil, tema).
8. **Komanda səhifəsi** — üzvlər, komanda irəliləyişi, mərhələ qapıları, komanda tapşırıqları.
9. **Reytinq** — fərdi/komanda, filtrlər, balın tərkibi.

Mentor:
10. Yoxlama növbəsi (təhvil verilmiş işlər), rubrika ilə qiymət və rəy, ona bağlı komandalar.

Koordinator:
11. **Proqram paneli** — kohortun vəziyyəti: irəliləyiş istilik xəritəsi (komanda × modul), riskli komandalar (gecikən, aktivliyi düşən), son fəaliyyət.
12. Xəritə redaktoru (istiqamət, modul, ön şərt, mövzu, yoxlama, XP, bacarıq çəkiləri), tapşırıq yaratma (komandaya/fərdə/hamıya), iştirakçılar və komandalar, mentor təyinatı, dəvətlər/QR, reytinq çəkiləri, ixrac (CSV/XLSX).
Root:
13. Təşkilatlar, koordinatorlar, platforma statistikası.

## Texniki qərarlar
- **Rust workspace**, Leptos 0.8 (SSR + hydrate, frontend Rust/WASM) + Axum 0.8 backend, `cargo-leptos` ilə build.
- **PostgreSQL** (sqlx, runtime sorğular, `migrations/` yalnız additiv). Lokal: `~/.hermes/tools/svc/root/usr/lib/postgresql/16/bin`.
- Auth: argon2id, httpOnly sessiya cookie (server tərəfi sessiya cədvəli), rol + təşkilat scope hər sorğuda serverdə yoxlanılır. CSRF qorunması.
- Realtime (sonrakı mərhələ, DemoDay): Axum WebSocket.
- Konteyner: multi-stage Dockerfile → kiçik runtime image; Coolify (owner deploy təsdiqi ilə). Hazırkı canlı munsif.im (Node) toxunulmaz qalır, köç yolu: DemoDay datasını köhnə SQLite yedəyindən import (sonrakı mərhələ).
- i18n: AZ əsas, EN; mətn qaydaları: "—", "–", " · " ayırıcıları yox, düz dırnaq, AI-tipli üçlü şüarlar yox, yoxlanılmayan iddialar yox.

## Mərhələlər
- **F1 (indi):** toolchain, workspace skeleti, DB sxemi, auth/rollar, təşkilat/proqram/komanda/iştirakçı, bilik xəritəsi + modul tamamlama + XP, tapşırıq + təhvil + mentor rubrika yoxlaması, reytinq, profil, koordinator paneli, demo seed data, landing (unslop dizayn), testlər və ekran şəkilləri. Lokal, push yoxdur (GitHub-da repo hələ yoxdur).
- **F2:** DemoDay modulu (münsif QR, meyarlar, canlı bal, səhnə taymeri, nəticə açıqlaması) Rust-a köçürülür, reytinqə qoşulur; köhnə SQLite importu.
- **F3:** deploy (Coolify, yeni subdomen ilə paralel yoxlama → owner təsdiqi ilə munsif.im), bildirişlər (e-poçt/Telegram), ixraclar, quiz redaktoru, sertifikatlar.
