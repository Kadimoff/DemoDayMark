# DemoDay (F2)

DemoDay proqramın son mərhələsidir: münsiflər QR kodla daxil olur, komandalar
səhnəyə çıxır, taymer işləyir, nəticə ekranda addım-addım açıqlanır. Bu, köhnə
munsif.im (Node, DemoDayMark) tətbiqinin münsif funksiyasının Rust portudur.
Hər DemoDay bir təşkilata və bir proqrama bağlıdır (bir proqramda bir DemoDay).

## Səhifələr

| Ünvan | Kim | Nə |
|---|---|---|
| `/demoday` | koordinator | Hazırlıq: ümumi ayarlar, meyarlar, komandalar (link, PDF), münsiflər (QR), ekranlar, ixrac |
| `/demoday/live` | koordinator | Canlı panel: səhnə, taymer (Başlat/Fasilə, -30/+30, Təqdimat, Sual-cavab, Sıfırla), çıxış sırası, münsif x komanda cədvəli (onlayn, qaralama, göndərilib), nəticələr, açıqlama, qiymətləndirməni bağla, xatırlatma |
| `/demoday/pult` | koordinator (telefon) | Pult: böyük saat, taymer, slayd, növbəti komanda |
| `/demoday/qr` | koordinator | A4 çap: komanda və münsif QR kartları (səhifəyə 6) |
| `/demoday/history` | koordinator | Qiymət tarixçəsi: kim, nə vaxt, köhnə > yeni, filtr, XLSX |
| `/demoday/live` "Yekun sıra" | koordinator | Münsiflərin yekun qərarı: sıranı əl ilə dəyiş, açıqlama bu sıra ilə gedir; "Bal sırasına qaytar" |
| `/j/<kod>` | münsif | Bir dəfəlik QR (24 saat və ya 3 gün) |
| `/jp/<kod>` | münsif | Ümumi münsif QR-ı (koordinator açıb bağlayır) |
| `/juror` | münsif (telefon) | Komandalar, meyarlar üzrə bal (1..max), etiketlər, qeyd, oflayn növbə |
| `/t/<kod>`, `/t` | komanda | Link və ya kodla giriş |
| `/komanda` | komanda (telefon) | Son tarixə qalan vaxt, PDF yükləmə, çıxış sırası, "Növbəti sizsiniz", səhnədə öz slaydları (icazə varsa) |
| `/o/<slug>/stage` | proyektor | Komandanın PDF-i tam ekranda + taymer dairəsi, son 5 saniyə effekti |
| `/o/<slug>/timer` | proyektor | Yalnız böyük taymer |
| `/o/<slug>/speaker` | danışan | Taymer, cari və növbəti slayd |
| `/o/<slug>/reveal` | proyektor | Nəticə açıqlaması (koordinator başladana qədər heç nə göstərmir) |

Ekranlarda görünən düymə yoxdur (e2e `checkVisibility` ilə yoxlayır). Klaviatura:
`F` tam ekran, `M` səs, `←/→`, `PageUp/PageDown` slayd (yalnız bu təşkilatın
koordinatoru üçün; slayd serverdən bütün ekranlara gedir). Siçan tərpənəndə
sağ yuxarıda iki kiçik ikon (səs, tam ekran) çıxır və 2.5 saniyədən sonra itir.

Köhnə ünvanlar yönləndirilir: `/admin` -> `/demoday/live`, `/admin/pult` ->
`/demoday/pult`, `/admin/qr` -> `/demoday/qr`, `/admin/setup` -> `/demoday`,
`/team` və `/o/<slug>/team` -> `/komanda`, `/stage/control` -> `/demoday/pult`.
Təlim hissəsinin koordinator paneli `/panel`-dədir. DemoDay səhifələri tətbiqin
ümumi çərçivəsindədir (yan menyu "DemoDay" qrupu, telefonda alt panel və "Daha çox").

## Bal qaydaları (shared/scoring.ts ilə eyni)

- Standart meyarlar: Təqdimat qabiliyyəti 5, Komandanın qabiliyyəti 10,
  Biznes Model 10, Məhsul-Bazar uyğunluğu 10, Bazar 10, Təsir qabiliyyəti 5 (cəm 50).
- Münsifin cəmi = meyar ballarının cəmi; bal 1..max (tam ədəd).
- DemoDay balı = tam qiymət verən münsiflərin cəmlərinin ortası.
- Yekun = giriş balı (0..50, ayarda) + DemoDay balı = 100 (giriş balı söndürülə bilər).
- Yuvarlaqlaşdırma JS `Math.round` kimi (0.5 yuxarı), 2 rəqəm.
- Bərabərlikdə meyarlar sırası ilə ortalar müqayisə olunur; yenə bərabərdirsə yer
  paylaşılır. "Reytinq üçün minimum münsif"dən az qiymət alan komanda reytinqə düşmür.
- Kod: `crates/domain/src/demoday/scoring.rs`; Node testlərinin vektorları
  `scoring.rs` testlərində təkrarlanır.

## Taymer

Bir zaman xətti: `[0, pitch)` təqdimat, `[pitch, pitch+qa)` sual-cavab, sonra
"Vaxt bitdi". Server yalnız vəziyyəti saxlayır (`offset`, `anchor_at`,
`running`); hər ekran vaxtı `serverNow` ofseti ilə özü hesablayır, saniyəlik
yayım yoxdur. Standart 3:00 + 2:00. Son 5 saniyədə taymer ekranın ortasına
keçir (ayarda söndürülür), keçid anlarında qısa söz ("Sual-cavab", "Vaxt
bitdi") və səs (M ilə).

## Real vaxt

`/dd/ws` (Axum WebSocket). Qoşulanda tam vəziyyət (`hello`), sonra yalnız
dəyişikliklər (`stage`, `reveal`, `results`, `progress`, `presence`, `locked`,
`config`, `nudge`, `notice`, `bye`). Brauzer bağlantı itəndə 0.5..5 saniyə
fasilə ilə yenidən qoşulur, səhifə görünən olanda və ya internet qayıdanda tam
vəziyyəti yenidən alır. Origin yoxlanılır (CSWSH). Münsif qaralamasında yalnız
dolu meyar sayı koordinatora gedir, ballar yox.

## Münsifin oflayn növbəsi

Hər göndəriş `op_id` (20 simvol) ilə `localStorage`-a (`dd.outbox.v1`) yazılır,
sonra serverə göndərilir. Server eyni `op_id`-ni bir dəfə tətbiq edir
(`dd_score_ops`), təkrar gələndə `duplicate: true` qaytarır. Şəbəkə xətası olanda
əməliyyat növbədə qalır (hər 5 saniyədə və yenidən qoşulanda təkrar). Server
rədd edirsə (bağlı, səhv bal) əməliyyat növbədən çıxır və səbəb göstərilir.

## Fayllar

PDF qəbul olunur (maksimum 50 MB, ilk baytlar yoxlanılır). PPTX yalnız serverdə
LibreOffice (`soffice`) varsa qəbul olunur və PDF-ə çevrilir; yoxdursa panel və
komanda səhifəsi "Yalnız PDF" deyir. Slaydlar pdf.js (6.5.438, legacy build,
`public/dd/pdfjs`, Apache-2.0) ilə lokal göstərilir. QR kodlar serverdə SVG
(`qrcode` crate).

## İxrac

- Nəticələr XLSX (`rust_xlsxwriter`): reytinq, meyar ortaları, münsif x komanda cədvəli.
- Qiymət tarixçəsi XLSX.
- Nəticələr PDF: çap üçün HTML səhifə (`/dd/admin/results.html`, "Çap et / PDF"
  düyməsi). Saf Rust PDF kitabxanaları Azərbaycan hərfləri üçün şrift yerləşdirməni
  rahat etmədiyindən brauzerin çapı seçildi.

## Proqram reytinqi

DemoDay komandası F1 komandasına bağlıdırsa (`dd_teams.team_id`, "Proqramın
komandalarını gətir"), DemoDay nəticəsi proqram reytinqinə proqram çəkilərində
DemoDay çəkisi ilə daxil olur.

## İcazələr

- Bütün yoxlamalar serverdədir: koordinator yalnız öz təşkilatının cari
  proqramının DemoDay-ini görür; başqa id-lər 404 qaytarır.
- Münsif yalnız öz DemoDay-ini görür; komanda yalnız özünü.
- Arxiv proqram yalnız oxunur (yazı 409 `dd.err.archived`).
- Testlər: `crates/server/tests/demoday.rs` (başqa təşkilat 404, münsif başqa
  DemoDay-i görmür, arxiv yalnız oxunur, təkrar `op_id`, açıqlamaya qədər nəticə gizli).

## Yoxlama

```sh
source ~/projects/munsifim-ops/env.sh
cargo test --release -p domain -p server        # vahid + inteqrasiya + import
cargo leptos build --release
./target/release/munsifim seed --reset && ~/projects/munsifim-ops/srv.sh restart
DEMO_PASSWORD=... node tools/e2e-demoday.cjs   # :3200, SHOTS=... şəkillər
DEMO_PASSWORD=... node tools/loadtest-demoday.mjs   # 60 münsif + 5 ekran
```
