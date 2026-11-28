//! DemoDay strings (az, en). Kept apart from the main i18n table so the two
//! branches do not touch the same lines. Wording follows the munsif.im
//! glossary: münsif, meyar, bal, qiymət, təqdimat, sual-cavab, səhnə, pult.

use crate::i18n::Lang;

pub fn tr(l: Lang, key: &str) -> &'static str {
    match lookup(key) {
        Some((az, en)) => match l {
            Lang::Az => az,
            Lang::En => en,
        },
        None => "?",
    }
}

pub fn lookup(key: &str) -> Option<(&'static str, &'static str)> {
    Some(match key {
        // common
        "dd.loading" => ("Yüklənir...", "Loading..."),
        "dd.save" => ("Yadda saxla", "Save"),
        "dd.saved" => ("Yadda saxlanıldı.", "Saved."),
        "dd.cancel" => ("Ləğv et", "Cancel"),
        "dd.close" => ("Bağla", "Close"),
        "dd.edit" => ("Dəyiş", "Edit"),
        "dd.delete" => ("Sil", "Delete"),
        "dd.copy" => ("Kopyala", "Copy"),
        "dd.back" => ("Geri", "Back"),
        "dd.up" => ("Yuxarı", "Up"),
        "dd.down" => ("Aşağı", "Down"),
        "dd.print" => ("Çap et", "Print"),
        "dd.pages" => ("səhifə", "pages"),
        "dd.entry" => ("Giriş balı", "Entry score"),
        "dd.demo" => ("DemoDay", "DemoDay"),
        "dd.final" => ("Yekun", "Final"),
        "dd.rank" => ("Yer", "Rank"),
        "dd.jurors_n" => ("Münsif", "Judges"),
        "dd.archived" => ("(arxiv, yalnız oxumaq)", "(archived, read-only)"),
        "dd.ro" => (
            "Bu proqram arxivdədir: məlumatlar yalnız oxunur.",
            "This programme is archived: data is read-only.",
        ),
        "dd.conn.live" => ("Canlı", "Live"),
        "dd.conn.retry" => ("Bağlantı bərpa olunur...", "Reconnecting..."),
        "dd.phase.idle" => ("Hazır", "Ready"),
        "dd.phase.pitch" => ("Təqdimat", "Pitch"),
        "dd.phase.qa" => ("Sual-cavab", "Q&A"),
        "dd.phase.done" => ("Vaxt bitdi", "Time is up"),
        // coordinator navigation
        "dd.nav.setup" => ("Hazırlıq", "Setup"),
        "dd.nav.live" => ("Canlı panel", "Live panel"),
        "dd.nav.history" => ("Qiymət tarixçəsi", "Score history"),
        "dd.nav.qr" => ("QR kodlar", "QR codes"),
        "dd.nav.pult" => ("Pult", "Remote"),
        "dd.title.setup" => ("DemoDay hazırlığı", "DemoDay setup"),
        "dd.title.live" => ("DemoDay canlı panel", "DemoDay live panel"),
        "dd.title.history" => ("Qiymət tarixçəsi", "Score history"),
        "dd.gate.login" => ("Koordinator kimi daxil olun", "Sign in as a coordinator"),
        "dd.gate.login_sub" => (
            "DemoDay panelini proqramın koordinatoru idarə edir.",
            "The programme coordinator runs the DemoDay panel.",
        ),
        "dd.gate.enable" => ("Bu proqramda DemoDay hələ yoxdur", "No DemoDay in this programme yet"),
        "dd.gate.enable_sub" => (
            "DemoDay proqramın son mərhələsidir: münsiflər QR kodla daxil olur, komandalar səhnəyə çıxır, nəticə ekranda açıqlanır. 6 standart meyar əlavə olunacaq, sonra dəyişə bilərsiniz.",
            "DemoDay is the programme's final stage: judges sign in by QR code, teams pitch on stage, results are revealed on screen. 6 default criteria will be added; you can change them later.",
        ),
        "dd.gate.enable_btn" => ("DemoDay yarat", "Create DemoDay"),
        // tabs
        "dd.tab.settings" => ("Ümumi", "General"),
        "dd.tab.criteria" => ("Meyarlar", "Criteria"),
        "dd.tab.teams" => ("Komandalar", "Teams"),
        "dd.tab.jurors" => ("Münsiflər", "Judges"),
        "dd.tab.screens" => ("Ekranlar və ixrac", "Screens and export"),
        // settings
        "dd.set.name" => ("Ad", "Name"),
        "dd.set.date" => ("Tarix", "Date"),
        "dd.set.pitch" => ("Təqdimat müddəti (dəq:san)", "Pitch time (min:sec)"),
        "dd.set.qa" => ("Sual-cavab müddəti (dəq:san)", "Q&A time (min:sec)"),
        "dd.set.entry_max" => ("Giriş balının maksimumu", "Entry score maximum"),
        "dd.set.min_jurors" => ("Reytinq üçün minimum münsif", "Minimum judges for a rank"),
        "dd.set.reveal_top" => ("Açıqlamada yer sayı", "Places in the reveal"),
        "dd.set.reveal_batch" => ("Birlikdə açılan yerlər", "Places revealed together"),
        "dd.set.deadline" => ("Prezentasiya üçün son tarix", "Presentation deadline"),
        "dd.set.include_entry" => ("Giriş balı yekuna daxildir", "Entry score counts in the final"),
        "dd.set.show_total" => ("Münsif öz cəmini görür", "Judges see their own total"),
        "dd.set.materials" => ("Münsiflər prezentasiyanı və saytı görür", "Judges see presentation and site"),
        "dd.set.last5" => ("Son 5 saniyə effekti", "Last 5 seconds effect"),
        "dd.set.sound" => ("Səhnə ekranında səs", "Sound on the stage screen"),
        "dd.set.team_slides" => ("Komanda slaydları öz telefonundan çevirir", "Teams turn slides from their phone"),
        "dd.set.hide_scores" => ("Açıqlamada balları gizlət", "Hide scores in the reveal"),
        "dd.set.tags" => ("Rəy etiketləri (hər sətirdə bir)", "Feedback tags (one per line)"),
        "dd.set.scoring_note" => (
            "Yekun = giriş balı + DemoDay ortası. DemoDay ortası tam qiymət verən münsiflərin cəmlərinin ortasıdır. Bərabərlikdə meyarlar sırası ilə müqayisə olunur.",
            "Final = entry score + DemoDay average. The DemoDay average is the mean of complete judge totals. Ties are broken by the criteria in order.",
        ),
        // criteria
        "dd.crit.name" => ("Meyar", "Criterion"),
        "dd.crit.max" => ("Maks. bal", "Max score"),
        "dd.crit.desc" => ("İzah (münsif görür)", "Description (judges see it)"),
        "dd.crit.add" => ("Meyar əlavə et", "Add criterion"),
        "dd.crit.sum" => ("Maksimum cəm", "Maximum total"),
        "dd.crit.confirm_delete" => (
            "Meyar silinsin? Bu meyar üzrə verilmiş ballar da silinəcək.",
            "Delete the criterion? Scores given for it are deleted too.",
        ),
        // teams
        "dd.team.name" => ("Komanda", "Team"),
        "dd.team.project" => ("Layihə", "Project"),
        "dd.team.active" => ("Çıxış edir", "Pitches"),
        "dd.team.add" => ("Komanda əlavə et", "Add team"),
        "dd.team.bulk" => ("Siyahı ilə əlavə et", "Add from a list"),
        "dd.team.bulk_help" => (
            "Hər sətirdə bir komanda. Layihə adını ; ilə ayırın: Pycore; Ağıllı sayğac",
            "One team per line. Separate the project with ;: Pycore; Smart meter",
        ),
        "dd.team.bulk_add" => ("Əlavə et", "Add"),
        "dd.team.from_program" => ("Proqramın komandalarını gətir", "Bring the programme's teams"),
        "dd.team.pres" => ("Prezentasiya", "Presentation"),
        "dd.team.upload" => ("Fayl yüklə", "Upload file"),
        "dd.team.code" => ("Komanda kodu", "Team code"),
        "dd.team.code_make" => ("Link yarat", "Create link"),
        "dd.team.code_new" => ("Yeni link", "New link"),
        "dd.team.link_once" => (
            "Komanda linki. Yeni link yaradılanda köhnəsi işləmir.",
            "Team link. Creating a new link turns the old one off.",
        ),
        "dd.team.pptx_on" => (
            "PDF və PPTX qəbul olunur: PPTX serverdə PDF-ə çevrilir.",
            "PDF and PPTX are accepted: PPTX is converted to PDF on the server.",
        ),
        "dd.team.pptx_off" => (
            "Yalnız PDF qəbul olunur: bu serverdə LibreOffice yoxdur, PPTX çevrilə bilmir.",
            "Only PDF is accepted: LibreOffice is not installed on this server, PPTX cannot be converted.",
        ),
        "dd.team.confirm_delete" => (
            "Komanda silinsin? Ona verilmiş qiymətlər də silinəcək.",
            "Delete the team? Its scores are deleted too.",
        ),
        // jurors
        "dd.jur.name" => ("Münsif", "Judge"),
        "dd.jur.name_opt" => ("Ad (boş qalsa münsif özü yazır)", "Name (empty: the judge types it)"),
        "dd.jur.ttl" => ("QR müddəti", "QR validity"),
        "dd.jur.ttl24" => ("24 saat", "24 hours"),
        "dd.jur.ttl72" => ("3 gün", "3 days"),
        "dd.jur.add" => ("Münsif və QR", "Judge and QR"),
        "dd.jur.bulk" => ("Daxil olmayanlara yeni QR", "New QR for those not signed in"),
        "dd.jur.state" => ("Vəziyyət", "State"),
        "dd.jur.scored" => ("Qiymət", "Scores"),
        "dd.jur.claimed" => ("Daxil olub", "Signed in"),
        "dd.jur.invited" => ("QR gözləyir", "QR waiting"),
        "dd.jur.no_invite" => ("QR yoxdur", "No QR"),
        "dd.jur.off" => ("deaktiv", "off"),
        "dd.jur.new_qr" => ("Yeni QR", "New QR"),
        "dd.jur.disable" => ("Deaktiv et", "Turn off"),
        "dd.jur.enable" => ("Aktiv et", "Turn on"),
        "dd.jur.valid_until" => ("Etibarlıdır:", "Valid until"),
        "dd.jur.confirm_delete" => (
            "Münsif silinsin? Onun verdiyi qiymətlər də silinəcək.",
            "Delete the judge? Their scores are deleted too.",
        ),
        "dd.jur.shared" => ("Ümumi münsif QR-ı", "Shared judge QR"),
        "dd.jur.shared_help" => (
            "Bir QR, çox münsif: hər münsif skan edib adını yazır. Ekranda göstərmək üçün rahatdır, işi bitəndə bağlayın.",
            "One QR for many judges: each scans it and types a name. Handy on a screen; turn it off when done.",
        ),
        "dd.jur.shared_on" => ("Ümumi QR-ı aç", "Turn the shared QR on"),
        "dd.jur.shared_off" => ("Bağla", "Turn off"),
        // screens and export
        "dd.screens.help" => (
            "Ekranlarda düymə yoxdur. Proyektor və ya LED ekranda açın: F tam ekran, M səs. Klikerlə (sağ/sol, PageUp/PageDown) slaydları koordinator çevirir.",
            "Screens have no buttons. Open them on the projector or LED wall: F fullscreen, M sound. The coordinator turns slides with a clicker (left/right, PageUp/PageDown).",
        ),
        "dd.screens.stage_help" => (
            "Komandanın prezentasiyası, küncdə taymer dairəsi.",
            "The team's presentation with the timer ring in the corner.",
        ),
        "dd.screens.timer_help" => ("Yalnız böyük taymer.", "Only the big timer."),
        "dd.screens.speaker_help" => (
            "Çıxış edən üçün: taymer, cari və növbəti slayd.",
            "For the speaker: timer, current and next slide.",
        ),
        "dd.screens.reveal_help" => (
            "Nəticə açıqlaması. Siz açana qədər heç nə göstərmir.",
            "The results reveal. Shows nothing until you start it.",
        ),
        "dd.exports" => ("İxrac", "Export"),
        "dd.export.xlsx" => ("Nəticələr (XLSX)", "Results (XLSX)"),
        "dd.export.pdf" => ("Nəticələr (çap, PDF)", "Results (print, PDF)"),
        "dd.export.history" => ("Qiymət tarixçəsi (XLSX)", "Score history (XLSX)"),
        // live panel
        "dd.live.stage" => ("Səhnə", "Stage"),
        "dd.live.on_stage" => ("Səhnədə", "On stage"),
        "dd.live.nobody" => ("Səhnə boşdur", "The stage is empty"),
        "dd.live.prev" => ("Əvvəlki komanda", "Previous team"),
        "dd.live.next" => ("Növbəti komanda", "Next team"),
        "dd.live.clear" => ("Səhnəni boşalt", "Clear the stage"),
        "dd.live.screen" => ("Səhnə ekranı:", "Stage screen:"),
        "dd.live.mode_pres" => ("Prezentasiya", "Presentation"),
        "dd.live.mode_timer" => ("Taymer", "Timer"),
        "dd.live.slide_prev" => ("Əvvəlki slayd", "Previous slide"),
        "dd.live.slide_next" => ("Növbəti slayd", "Next slide"),
        "dd.live.lock" => ("Qiymətləndirməni bağla", "Close scoring"),
        "dd.live.order" => ("Çıxış sırası", "Running order"),
        "dd.live.has_pres" => ("prezentasiya var", "presentation ready"),
        "dd.live.no_pres" => ("prezentasiya yoxdur", "no presentation"),
        "dd.live.progress" => ("Münsiflər", "Judges"),
        "dd.live.nudge" => ("Səhnədəki komanda üçün xatırlat", "Remind about the team on stage"),
        "dd.live.online" => ("Onlayn", "Online"),
        "dd.live.offline" => ("Oflayn", "Offline"),
        "dd.live.results" => ("Nəticələr", "Results"),
        "dd.live.scores_in" => ("Qiymətlər:", "Scores:"),
        "dd.live.reveal" => ("Nəticə açıqlaması", "Results reveal"),
        "dd.final.title" => ("Yekun sıra", "Final order"),
        "dd.final.help" => (
            "Münsiflər yekun qərarda sıranı dəyişibsə, burada düzəldin. Nəticə açıqlaması bu sıra ilə gedir.",
            "If the judges changed the order in their final decision, set it here. The reveal follows this order."
        ),
        "dd.final.by_score" => ("Bal sırası", "By score"),
        "dd.final.manual" => ("Əl ilə dəyişilib", "Set by hand"),
        "dd.final.change" => ("Sıranı dəyiş", "Change order"),
        "dd.final.save" => ("Sıranı yadda saxla", "Save order"),
        "dd.final.reset" => ("Bal sırasına qaytar", "Back to score order"),
        "dd.live.reveal_help" => (
            "Başlayanda qiymətləndirmə bağlanır və nəticə donur. Yerlər nəticə ekranında bir-bir açılır.",
            "Starting closes scoring and freezes the results. Places open one by one on the results screen.",
        ),
        "dd.live.reveal_on" => ("Açıqlamaya başla", "Start the reveal"),
        "dd.live.reveal_confirm" => (
            "Qiymətləndirmə bağlansın və açıqlama başlasın?",
            "Close scoring and start the reveal?",
        ),
        "dd.live.reveal_next" => ("Növbəti addım", "Next step"),
        "dd.live.reveal_step" => ("Növbətini aç", "Reveal next"),
        "dd.live.reveal_done" => ("Bütün yerlər açıldı.", "All places are revealed."),
        "dd.live.reveal_reset" => ("Yenidən başla", "Start over"),
        "dd.live.reveal_reset_confirm" => (
            "Açıqlama sıfırlansın? Nəticə yenidən götürüləcək.",
            "Reset the reveal? Results are taken again.",
        ),
        "dd.live.reveal_off" => ("Ekrandan gizlət", "Hide from the screen"),
        "dd.live.reveal_stale" => (
            "Açıqlamadan sonra qiymətlər dəyişib. Yeni nəticə üçün \"Yenidən başla\".",
            "Scores changed after the reveal started. Use \"Start over\" for the new result.",
        ),
        // timer buttons
        "dd.t.start" => ("Başlat", "Start"),
        "dd.t.pause" => ("Fasilə", "Pause"),
        "dd.t.pitch" => ("Təqdimat", "Pitch"),
        "dd.t.qa" => ("Sual-cavab", "Q&A"),
        "dd.t.reset" => ("Sıfırla", "Reset"),
        // QR sheet
        "dd.qr.which" => ("Hansı kodlar", "Which codes"),
        "dd.qr.all" => ("Hamısı", "All"),
        "dd.qr.help" => (
            "A4 səhifəyə 6 kart. Münsif QR-ı bir dəfə işləyir; çapdan əvvəl \"Daxil olmayanlara yeni QR\" edin.",
            "6 cards per A4 page. A judge QR works once; make new QR codes before printing.",
        ),
        "dd.qr.no_jurors" => (
            "QR gözləyən münsif yoxdur. \"Münsiflər\" bölməsində yeni QR yaradın.",
            "No judge is waiting for a QR. Create new QR codes in \"Judges\".",
        ),
        "dd.qr.no_teams" => (
            "Linki olan komanda yoxdur. \"Komandalar\" bölməsində link yaradın.",
            "No team has a link yet. Create links in \"Teams\".",
        ),
        // history
        "dd.h.all_jurors" => ("Bütün münsiflər", "All judges"),
        "dd.h.all_teams" => ("Bütün komandalar", "All teams"),
        "dd.h.when" => ("Vaxt", "When"),
        "dd.h.what" => ("Nə oldu", "What"),
        "dd.h.values" => ("Ballar", "Scores"),
        "dd.h.total" => ("Cəm", "Total"),
        "dd.h.submit" => ("Qiymət verdi", "Scored"),
        "dd.h.update" => ("Qiyməti dəyişdi", "Changed a score"),
        "dd.h.team_delete" => ("Komanda silindi", "Team deleted"),
        "dd.h.juror_delete" => ("Münsif silindi", "Judge deleted"),
        "dd.h.crit_delete" => ("Meyar silindi", "Criterion deleted"),
        "dd.h.reset" => ("Qiymətlər silindi", "Scores deleted"),
        "dd.h.other" => ("Dəyişiklik", "Change"),
        // juror
        "dd.j.title" => ("Münsif paneli", "Judge panel"),
        "dd.j.join_title" => ("Münsif girişi", "Judge sign-in"),
        "dd.j.your_name" => ("Adınız və soyadınız", "Your full name"),
        "dd.j.enter" => ("Daxil ol", "Sign in"),
        "dd.j.once" => (
            "Bu QR bir dəfə işləyir. Giriş bu telefonda 7 gün qalır.",
            "This QR works once. You stay signed in on this phone for 7 days.",
        ),
        "dd.j.ask_new" => ("Koordinatordan yeni QR istəyin.", "Ask the coordinator for a new QR."),
        "dd.j.signed_out" => ("Giriş bitib", "Signed out"),
        "dd.j.scan_again" => (
            "Koordinatordan yeni QR istəyin və yenidən skan edin.",
            "Ask the coordinator for a new QR and scan it again.",
        ),
        "dd.j.on_stage" => ("Səhnədə", "On stage"),
        "dd.j.locked" => (
            "Qiymətləndirmə bağlıdır. Ballarınız yadda saxlanılıb.",
            "Scoring is closed. Your scores are saved.",
        ),
        "dd.j.nudge" => (
            "Koordinator səhnədəki komanda üçün qiymətinizi gözləyir.",
            "The coordinator is waiting for your score of the team on stage.",
        ),
        "dd.j.teams" => ("Komandalar", "Teams"),
        "dd.j.pick_team" => ("Komanda seçin.", "Pick a team."),
        "dd.j.presentation" => ("Prezentasiya", "Presentation"),
        "dd.j.site" => ("Sayt", "Site"),
        "dd.j.what" => ("Nəyə baxmalı", "What to look at"),
        "dd.j.tags" => ("Rəy etiketləri", "Feedback tags"),
        "dd.j.note" => ("Qeyd (istəyə görə, komanda görmür)", "Note (optional, teams do not see it)"),
        "dd.j.criteria" => ("meyar", "criteria"),
        "dd.j.send" => ("Qiyməti göndər", "Send score"),
        "dd.j.update" => ("Qiyməti yenilə", "Update score"),
        "dd.j.saved" => ("Qiymət qəbul olundu.", "Score received."),
        "dd.j.sending" => ("Göndərilir...", "Sending..."),
        "dd.j.queued" => (
            "İnternet yoxdur, qiymət telefonda saxlanılıb və bağlantı gələndə göndəriləcək",
            "No connection: the score is kept on this phone and sent when the connection is back",
        ),
        "dd.j.logout" => ("Hesabdan çıx", "Sign out"),
        "dd.join.invalid" => ("QR kod tanınmadı.", "The QR code is not recognised."),
        "dd.join.used" => ("Bu QR artıq istifadə olunub.", "This QR has already been used."),
        "dd.join.revoked" => ("Bu QR ləğv olunub.", "This QR has been revoked."),
        "dd.join.expired" => ("Bu QR-ın vaxtı bitib.", "This QR has expired."),
        "dd.join.closed" => ("Bu proqram bağlanıb.", "This programme is closed."),
        "dd.join.full" => ("Münsif sayı dolub.", "The judge list is full."),
        // team
        "dd.t.title" => ("Komanda səhifəsi", "Team page"),
        "dd.t.login_title" => ("Komanda girişi", "Team sign-in"),
        "dd.t.code" => ("Komanda kodu", "Team code"),
        "dd.t.code_help" => (
            "Kodu və ya linki koordinator verir. Link açılanda giriş avtomatik olur.",
            "The coordinator gives you the code or link. Opening the link signs you in.",
        ),
        "dd.t.enter" => ("Daxil ol", "Sign in"),
        "dd.t.signed_out" => ("Giriş bitib", "Signed out"),
        "dd.t.signed_out_help" => (
            "Komanda linkini yenidən açın və ya kodu yazın.",
            "Open the team link again or type the code.",
        ),
        "dd.t.on_stage" => ("Səhnədəsiniz. Uğurlar!", "You are on stage. Good luck!"),
        "dd.t.you_next" => ("Növbəti sizsiniz. Səhnəyə yaxınlaşın.", "You are next. Come to the stage."),
        "dd.t.ahead" => ("Sizdən əvvəl çıxış edən komanda sayı:", "Teams before you:"),
        "dd.t.position" => ("Çıxış sıranız:", "Your place in the order:"),
        "dd.t.presentation" => ("Prezentasiya", "Presentation"),
        "dd.t.deadline_in" => ("Son tarixə qalıb:", "Time to the deadline:"),
        "dd.t.deadline_over" => (
            "Son tarix keçib, yükləmə bağlıdır. Koordinatora yazın.",
            "The deadline has passed, uploads are closed. Write to the coordinator.",
        ),
        "dd.t.uploads_closed" => (
            "Yükləmə bağlıdır. Koordinatora yazın.",
            "Uploads are closed. Write to the coordinator.",
        ),
        "dd.t.upload" => ("Prezentasiya yüklə", "Upload presentation"),
        "dd.t.uploading" => ("Yüklənir...", "Uploading..."),
        "dd.t.formats_pdf" => ("Yalnız PDF, maksimum", "PDF only, up to"),
        "dd.t.formats_pptx" => ("PDF və ya PPTX, maksimum", "PDF or PPTX, up to"),
        "dd.t.order" => ("Çıxış sırası", "Running order"),
        "dd.t.profile" => ("Komanda haqqında", "About the team"),
        "dd.t.members" => ("Üzvlər (hər sətirdə bir)", "Members (one per line)"),
        "dd.t.site" => ("Sayt və ya demo linki", "Site or demo link"),
        "dd.t.notices" => ("Bildirişlər", "Notices"),
        // screens
        "dd.screen.stage" => ("Səhnə ekranı", "Stage screen"),
        "dd.screen.timer" => ("Taymer", "Timer"),
        "dd.screen.speaker" => ("Danışan ekranı", "Speaker screen"),
        "dd.screen.reveal" => ("Nəticə ekranı", "Results screen"),
        "dd.screen.next" => ("Növbəti çıxış", "Next up"),
        "dd.screen.slide" => ("Slayd", "Slide"),
        "dd.screen.current" => ("İndi ekranda", "On screen now"),
        "dd.screen.next_slide" => ("Növbəti slayd", "Next slide"),
        "dd.screen.time_up" => ("Vaxt bitdi", "Time is up"),
        "dd.screen.missing" => (
            "Bu ünvanda aktiv DemoDay yoxdur.",
            "There is no active DemoDay at this address.",
        ),
        "dd.screen.sound_on" => ("Səsi aç (M)", "Sound on (M)"),
        "dd.screen.sound_off" => ("Səsi bağla (M)", "Sound off (M)"),
        "dd.screen.fullscreen" => ("Tam ekran (F)", "Fullscreen (F)"),
        "dd.reveal.soon" => ("Nəticələr tezliklə", "Results soon"),
        "dd.reveal.place" => ("yer", "place"),
        // server errors
        "dd.err.generic" => ("Alınmadı. Yenidən cəhd edin.", "Something went wrong. Try again."),
        "dd.err.network" => (
            "Serverə qoşulmaq olmadı. İnterneti yoxlayın.",
            "Could not reach the server. Check the connection.",
        ),
        "dd.err.not_enabled" => ("Bu proqramda DemoDay yoxdur.", "There is no DemoDay in this programme."),
        "dd.err.archived" => (
            "Proqram arxivdədir, dəyişiklik olmur.",
            "The programme is archived; changes are not possible.",
        ),
        "dd.err.code" => (
            "Kod tanınmadı. Koordinatordan yeni link istəyin.",
            "The code is not recognised. Ask the coordinator for a new link.",
        ),
        "dd.err.deadline" => (
            "Son tarix keçib, yükləmə bağlıdır. Koordinatora yazın.",
            "The deadline has passed, uploads are closed. Write to the coordinator.",
        ),
        "dd.err.url" => ("Link https:// ilə başlamalıdır.", "The link must start with https://."),
        "dd.err.range" => ("Bal meyarın həddindən kənardır.", "A score is outside the criterion range."),
        "dd.err.missing" => ("Bütün meyarlara bal verin.", "Score every criterion."),
        "dd.err.values" => ("Ballar düzgün deyil.", "The scores are not valid."),
        "dd.err.team" => ("Komanda tapılmadı.", "Team not found."),
        "dd.err.locked" => (
            "Qiymətləndirmə bağlıdır. Koordinatora yazın.",
            "Scoring is closed. Write to the coordinator.",
        ),
        "dd.err.juror_name" => ("Adınızı yazın (2-80 hərf).", "Type your name (2-80 letters)."),
        "dd.err.file_type" => ("Yalnız PDF faylı qəbul olunur.", "Only a PDF file is accepted."),
        "dd.err.file_type_pptx" => ("Yalnız PDF və ya PPTX faylı qəbul olunur.", "Only a PDF or PPTX file is accepted."),
        "dd.err.file_size" => ("Fayl çox böyükdür.", "The file is too large."),
        "dd.err.file_required" => ("Fayl seçin.", "Choose a file."),
        "dd.err.no_teams" => ("Çıxış edən komanda yoxdur.", "No teams to pitch."),
        "dd.err.inactive" => ("Bu komanda çıxış etmir.", "This team does not pitch."),
        "dd.err.too_many" => ("Münsif sayı həddə çatıb.", "The judge limit is reached."),
        "dd.err.entry" => ("Giriş balı 0 ilə maksimum arasında olmalıdır.", "The entry score must be between 0 and the maximum."),
        "dd.err.name" => ("Ad boş ola bilməz.", "The name cannot be empty."),
        "dd.err.max" => ("Maksimum bal 1 ilə 100 arasında olmalıdır.", "The maximum must be between 1 and 100."),
        "dd.err.duration" => ("Müddət düzgün deyil.", "The time is not valid."),
        "dd.err.action" => ("Naməlum əməliyyat.", "Unknown action."),
        "dd.err.reveal_off" => ("Açıqlama başlamayıb.", "The reveal has not started."),
        "dd.err.no_stage" => ("Səhnə boşdur.", "The stage is empty."),
        "dd.err.mode" => ("Ekran rejimi düzgün deyil.", "Unknown screen mode."),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Copy rules: no long dashes, no " · " separators, straight quotes only.
    #[test]
    fn copy_rules() {
        let src = include_str!("i18n.rs");
        let body = &src[..src.find("#[cfg(test)]").unwrap()];
        for bad in [
            '\u{2014}', '\u{2013}', '\u{201C}', '\u{201D}', '\u{2018}', '\u{2019}', '\u{00AB}',
            '\u{00BB}',
        ] {
            assert!(!body.contains(bad), "forbidden character {bad:?}");
        }
        assert!(!body.contains(" \u{00B7} "));
    }

    #[test]
    fn every_used_key_exists() {
        let mut missing = Vec::new();
        for src in [
            include_str!("ui/admin.rs"),
            include_str!("ui/juror.rs"),
            include_str!("ui/team.rs"),
            include_str!("ui/screens.rs"),
            include_str!("ui/mod.rs"),
        ] {
            for part in src.split('"').skip(1).step_by(2) {
                if part.starts_with("dd.")
                    && part
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c == '.' || c == '_')
                    && lookup(part).is_none()
                    && !["dd.sound", "dd.outbox.v1"].contains(&part)
                {
                    missing.push(part.to_string());
                }
            }
        }
        assert!(missing.is_empty(), "missing keys: {missing:?}");
    }
}
