//! All UI strings (AZ default, EN). Components never hardcode visible text:
//! they call `t(lang, key)`. Server errors travel as `err.*` keys.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    Az,
    En,
}

impl Lang {
    pub fn from_code(s: &str) -> Lang {
        if s == "en" {
            Lang::En
        } else {
            Lang::Az
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Lang::Az => "az",
            Lang::En => "en",
        }
    }
}

/// Translate a key; unknown keys return "?" (tests make sure none are missing).
pub fn t(l: Lang, key: &str) -> &'static str {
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
        "common.loading" => ("Yüklənir...", "Loading..."),
        "common.skip" => ("Məzmuna keç", "Skip to content"),
        "common.program" => ("Proqram", "Programme"),
        "common.team" => ("Komanda", "Team"),
        "common.of" => ("cəmi", "of"),
        "common.save" => ("Yadda saxla", "Save"),
        "common.add" => ("Əlavə et", "Add"),
        "common.remove" => ("Sil", "Remove"),
        "common.name" => ("Ad", "Name"),
        "foot.tagline" => ("İnkubasiya proqramları üçün öyrənmə, tapşırıq və qiymətləndirmə", "Learning, tasks and evaluation for incubation programmes"),
        // nav
        "nav.main" => ("Əsas menyu", "Main menu"),
        "nav.home" => ("Əsas", "Home"),
        "nav.map" => ("Xəritə", "Map"),
        "nav.tasks" => ("Tapşırıqlar", "Tasks"),
        "nav.team" => ("Komanda", "Team"),
        "nav.ranking" => ("Reytinq", "Ranking"),
        "nav.profile" => ("Profil", "Profile"),
        "nav.review" => ("Yoxlama", "Review"),
        "nav.dashboard" => ("Panel", "Dashboard"),
        "nav.map_editor" => ("Xəritə redaktoru", "Map editor"),
        "nav.people" => ("İştirakçılar", "People"),
        "nav.programs" => ("Proqramlar", "Programmes"),
        "nav.root" => ("Platforma", "Platform"),
        "nav.settings" => ("Parametrlər", "Settings"),
        "nav.logout" => ("Çıxış", "Log out"),
        "nav.login" => ("Daxil ol", "Log in"),
        // not found
        "nf.title" => ("Səhifə tapılmadı", "Page not found"),
        "nf.text" => ("Ünvanı yoxlayın və ya əsas səhifəyə qayıdın.", "Check the address or go back to the start page."),
        "nf.back" => ("Əsas səhifə", "Start page"),
        // landing
        "land.meta_title" => ("munsif.im: inkubasiya proqramları üçün platforma", "munsif.im: a platform for incubation programmes"),
        "land.h1" => ("İnkubasiya proqramınızı bir yerdə idarə edin", "Run your incubation programme in one place"),
        "land.lead" => ("İştirakçılar bilik xəritəsində modulları keçir, tapşırıqları təhvil verir, mentorlar rubrika ilə yoxlayır. Reytinq hər balın haradan gəldiyini göstərir.", "Participants move through modules on a knowledge map and hand in tasks, mentors review them with a rubric. The ranking shows where every point comes from."),
        "land.cta_login" => ("Daxil ol", "Log in"),
        "land.cta_how" => ("Necə işləyir", "How it works"),
        "land.p1_title" => ("Öyrət", "Teach"),
        "land.p1_text" => ("Proqramın yolu bilik xəritəsidir: istiqamətlər, ön şərtli modullar, mövzular və yoxlama. Modul bitəndə XP və bacarıq balı yazılır.", "The programme path is a knowledge map: tracks, modules with prerequisites, topics and a check. Finishing a module adds XP and skill points."),
        "land.p2_title" => ("İcra etdir", "Get it done"),
        "land.p2_text" => ("Tapşırığı komandaya, fərdə və ya hamıya verin. Son tarix, çəki, rubrika və təhvil tarixçəsi bir səhifədədir.", "Assign a task to a team, a person or everyone. Due date, weight, rubric and hand-in history sit on one page."),
        "land.p3_title" => ("Ölç", "Measure"),
        "land.p3_text" => ("Mentor rubrika ilə bal və rəy verir. Reytinq modul XP, tapşırıq keyfiyyəti və vaxtında təhvildən yığılır, çəkiləri proqram təyin edir.", "Mentors score with a rubric and leave feedback. The ranking adds up module XP, task quality and on-time hand-ins, with weights set per programme."),
        "land.roles" => ("Kim nə edir", "Who does what"),
        "land.r_participant" => ("Xəritədə irəliləyir, tapşırıqları təhvil verir, profilində bacarıq radarını və yerini görür.", "Moves along the map, hands in tasks, sees the skill radar and rank on the profile."),
        "land.r_mentor" => ("Bağlı olduğu komandaların işlərini rubrika ilə yoxlayır, praktik işləri təsdiqləyir.", "Reviews the work of assigned teams with a rubric and verifies practical work."),
        "land.r_coordinator" => ("Proqramı, xəritəni və tapşırıqları qurur, paneldə riskli komandaları və irəliləyişi izləyir.", "Builds the programme, map and tasks, follows progress and at-risk teams on the dashboard."),
        "land.final" => ("Növbəti proqramınız munsif.im ilə idarə olunsun.", "Run your next programme with munsif.im."),
        // login / join
        "login.title" => ("Daxil ol", "Log in"),
        "login.sub" => ("İstifadəçi adı və şifrə ilə daxil olun.", "Log in with your username and password."),
        "login.username" => ("İstifadəçi adı", "Username"),
        "login.password" => ("Şifrə", "Password"),
        "login.submit" => ("Daxil ol", "Log in"),
        "login.invite_hint" => ("Hesabınız yoxdursa, koordinatordan dəvət linki istəyin.", "No account yet? Ask your coordinator for an invite link."),
        "join.title" => ("Proqrama qoşul", "Join the programme"),
        "join.org" => ("Təşkilat", "Organisation"),
        "join.role" => ("Rol", "Role"),
        "join.full_name" => ("Ad və soyad", "Full name"),
        "join.username_hint" => ("Latın hərfləri, rəqəmlər, nöqtə və ya alt xətt, 3-40 simvol.", "Latin letters, digits, dot or underscore, 3 to 40 characters."),
        "join.submit" => ("Hesab yarat", "Create account"),
        // roles
        "role.participant" => ("İştirakçı", "Participant"),
        "role.mentor" => ("Mentor", "Mentor"),
        "role.coordinator" => ("Koordinator", "Coordinator"),
        "role.root" => ("Platforma sahibi", "Platform owner"),
        // statuses
        "st.assigned" => ("Verildi", "Assigned"),
        "st.in_progress" => ("İcrada", "In progress"),
        "st.submitted" => ("Təhvil verildi", "Submitted"),
        "st.accepted" => ("Qəbul", "Accepted"),
        "st.revise" => ("Yenidən işlə", "Revise"),
        "st.overdue" => ("Gecikir", "Overdue"),
        "st.done" => ("Bitib", "Done"),
        "st.open" => ("Açıq", "Open"),
        "st.pending" => ("Təsdiq gözləyir", "Awaiting check"),
        "st.locked" => ("Kilidli", "Locked"),
        // home
        "home.title" => ("Bu həftə", "This week"),
        "home.xp" => ("XP", "XP"),
        "home.modules" => ("Modullar", "Modules"),
        "home.place" => ("Yer", "Rank"),
        "home.no_team" => ("Komanda yoxdur", "No team"),
        "home.due_soon" => ("Yaxın son tarixlər", "Due soon"),
        "home.nothing_due" => ("Açıq tapşırıq yoxdur.", "No open tasks."),
        "home.all_tasks" => ("Bütün tapşırıqlar", "All tasks"),
        "home.current_module" => ("Davam edən modul", "Current module"),
        "home.continue" => ("Davam et", "Continue"),
        "home.all_done" => ("Açıq modul qalmayıb.", "No open modules left."),
        "home.open_map" => ("Xəritəni aç", "Open the map"),
        "home.team_news" => ("Komanda xəbərləri", "Team news"),
        // activity
        "act.empty" => ("Hələ fəaliyyət yoxdur.", "No activity yet."),
        "act.login" => ("daxil oldu", "logged in"),
        "act.joined" => ("proqrama qoşuldu", "joined the programme"),
        "act.module_done" => ("modulu bitirdi", "finished a module"),
        "act.module_saved" => ("modulu yenilədi", "updated a module"),
        "act.quiz_failed" => ("testdən keçmədi", "did not pass a quiz"),
        "act.practical_sent" => ("praktik işi göndərdi", "sent practical work"),
        "act.practical_ok" => ("praktik işi təsdiqlədi", "verified practical work"),
        "act.practical_back" => ("praktik işi geri qaytardı", "sent practical work back"),
        "act.task_created" => ("tapşırıq verdi", "created a task"),
        "act.task_started" => ("tapşırığa başladı", "started a task"),
        "act.submitted" => ("təhvil verdi", "handed in"),
        "act.review_accepted" => ("işi qəbul etdi", "accepted work"),
        "act.review_revise" => ("işi yenidən işləməyə qaytardı", "asked for a revision"),
        "act.gate_approved" => ("mərhələ qapısını təsdiqlədi", "approved a milestone gate"),
        "act.team_created" => ("komanda yaratdı", "created a team"),
        "act.program_created" => ("proqram yaratdı", "created a programme"),
        "act.weights_changed" => ("reytinq çəkilərini dəyişdi", "changed ranking weights"),
        "act.org_created" => ("təşkilat yaratdı", "created an organisation"),
        // map / module
        "map.title" => ("Bilik xəritəsi", "Knowledge map"),
        "map.your_xp" => ("Sizin XP:", "Your XP:"),
        "map.overview" => ("Proqramın bütün modulları", "All modules of the programme"),
        "module.requires" => ("Ön şərt:", "Requires:"),
        "module.locked" => ("Bu modul kilidlidir: əvvəl ön şərt modullarını bitirin.", "This module is locked: finish its prerequisites first."),
        "module.topics" => ("Mövzular və materiallar", "Topics and materials"),
        "module.marked" => ("İşarələnib:", "Marked:"),
        "module.open_material" => ("Materialı aç", "Open material"),
        "module.check" => ("Yoxlama", "Check"),
        "module.quiz_hint" => ("Hər sual üçün bir cavab seçin. Keçid balı 60%.", "Pick one answer per question. Pass mark is 60%."),
        "module.last_score" => ("Son nəticə:", "Last result:"),
        "module.score" => ("Nəticə:", "Result:"),
        "module.passed" => ("Modul bitdi.", "Module finished."),
        "module.failed" => ("Keçid balı alınmadı, yenidən cəhd edin.", "Below the pass mark, try again."),
        "module.send_quiz" => ("Cavabları göndər", "Send answers"),
        "module.your_answer" => ("Sizin cavabınız", "Your answer"),
        "module.pending_hint" => ("Mentor işinizi yoxlayandan sonra modul bitmiş sayılacaq.", "The module counts as done once a mentor checks your work."),
        "module.practical_text" => ("Nə etdiniz", "What you did"),
        "module.practical_url" => ("Link (istəyə görə)", "Link (optional)"),
        "module.send_practical" => ("Praktik işi göndər", "Send practical work"),
        "module.none_hint" => ("Bütün mövzuları işarələyin, sonra modulu bitirin.", "Mark every topic, then finish the module."),
        "module.finish" => ("Modulu bitir", "Finish module"),
        "module.done_note" => ("Modul bitib, XP hesabınıza yazılıb.", "Module done, XP added to your account."),
        "module.skills" => ("Bacarıqlar", "Skills"),
        "item.topic" => ("Mövzu", "Topic"),
        "item.material" => ("Material", "Material"),
        "item.quiz" => ("Test sualı", "Quiz question"),
        "item.practical" => ("Praktik iş", "Practical"),
        "check.none" => ("Mövzular", "Topics"),
        "check.quiz" => ("Test", "Quiz"),
        "check.practical" => ("Praktik iş", "Practical"),
        // tasks
        "tasks.title" => ("Tapşırıqlar", "Tasks"),
        "tasks.sub" => ("Sizə və komandanıza verilən işlər", "Work assigned to you and your team"),
        "tasks.open" => ("Açıq", "Open"),
        "tasks.closed" => ("Qəbul olunub", "Accepted"),
        "tasks.empty" => ("Tapşırıq yoxdur.", "No tasks."),
        "tasks.none_closed" => ("Hələ qəbul olunmuş iş yoxdur.", "Nothing accepted yet."),
        "tasks.due" => ("Son tarix", "Due"),
        "tasks.team_task" => ("Komanda tapşırığı", "Team task"),
        "tasks.my_task" => ("Fərdi tapşırıq", "Individual task"),
        "tasks.late" => ("Gec", "Late"),
        "task.about" => ("Təsvir", "Description"),
        "task.no_due" => ("Son tarix yoxdur", "No due date"),
        "task.assignee" => ("Kimə", "Assigned to"),
        "task.weight" => ("Çəki", "Weight"),
        "task.kind" => ("Təhvil növü", "Hand-in type"),
        "task.rubric" => ("Rubrika", "Rubric"),
        "task.handin" => ("Təhvil", "Hand in"),
        "task.start" => ("İşə başladım", "Start work"),
        "task.link" => ("Link", "Link"),
        "task.text" => ("Mətn", "Text"),
        "task.submit" => ("Təhvil ver", "Hand in"),
        "task.file" => ("Fayl", "File"),
        "task.file_hint" => ("PDF, şəkil, ZIP, ofis faylı; maksimum", "PDF, image, ZIP, office file; at most"),
        "task.upload" => ("Faylı yüklə", "Upload file"),
        "task.waiting_review" => ("Təhvil verilib, mentor yoxlaması gözlənilir.", "Handed in, waiting for a mentor review."),
        "task.accepted_note" => ("İş qəbul olunub.", "The work is accepted."),
        "task.no_submit" => ("Bu tapşırıq indi təhvil gözləmir.", "This task does not take hand-ins right now."),
        "task.staff_view" => ("İşləri yoxlama bölməsində görəcəksiniz.", "You will find hand-ins in the review section."),
        "task.history" => ("Təhvil və rəy tarixçəsi", "Hand-ins and feedback"),
        "task.no_history" => ("Hələ təhvil yoxdur.", "No hand-ins yet."),
        "assign.team" => ("Komanda", "Team"),
        "assign.user" => ("Fərd", "Person"),
        "assign.all" => ("Hamı", "Everyone"),
        "sk.any" => ("İstənilən", "Any"),
        "sk.link" => ("Link", "Link"),
        "sk.text" => ("Mətn", "Text"),
        "sk.file" => ("Fayl", "File"),
        // ranking
        "rank.title" => ("Reytinq", "Ranking"),
        "rank.people" => ("Fərdi", "Individual"),
        "rank.teams" => ("Komandalar", "Teams"),
        "rank.name" => ("Ad", "Name"),
        "rank.score" => ("Bal", "Score"),
        "rank.points" => ("bal", "points"),
        "rank.c_xp" => ("Modul XP", "Module XP"),
        "rank.c_quality" => ("Tapşırıq keyfiyyəti", "Task quality"),
        "rank.c_on_time" => ("Vaxtında təhvil", "On time"),
        "rank.explain" => ("Hər sütunda altdakı rəqəm bu hissədən gələn baldır. Keyfiyyət rubrika ilə yoxlanmış tapşırıqlardan, gecikən və təhvil verilməyən tapşırıq 0 sayılır.", "The small number in each column is the points from that part. Quality comes from rubric reviews; overdue work with no hand-in counts as 0."),
        // profile / settings / team
        "profile.skills" => ("Bacarıq radarı", "Skill radar"),
        "profile.no_skills" => ("Bu proqramda bacarıq yoxdur.", "No skills in this programme."),
        "profile.badges" => ("Nişanlar", "Badges"),
        "profile.no_badges" => ("Hələ nişan yoxdur.", "No badges yet."),
        "profile.breakdown" => ("Bal haradan gəlir", "Where the score comes from"),
        "profile.modules" => ("Bitmiş modullar", "Finished modules"),
        "profile.no_modules" => ("Hələ bitmiş modul yoxdur.", "No finished modules yet."),
        "profile.tasks" => ("Tapşırıq tarixçəsi", "Task history"),
        "badge.first_module" => ("İlk modul", "First module"),
        "badge.five_modules" => ("Beş modul", "Five modules"),
        "badge.punctual" => ("Həmişə vaxtında", "Always on time"),
        "badge.leader" => ("Reytinqdə birinci", "Top of the ranking"),
        "settings.title" => ("Parametrlər", "Settings"),
        "settings.prefs" => ("Dil və görünüş", "Language and theme"),
        "settings.lang" => ("Dil", "Language"),
        "settings.theme" => ("Tema", "Theme"),
        "settings.light" => ("İşıqlı", "Light"),
        "settings.dark" => ("Tünd", "Dark"),
        "settings.password" => ("Şifrəni dəyiş", "Change password"),
        "settings.current" => ("Hazırkı şifrə", "Current password"),
        "settings.new" => ("Yeni şifrə (ən az 8 simvol)", "New password (at least 8 characters)"),
        "settings.change" => ("Şifrəni dəyiş", "Change password"),
        "settings.pw_changed" => ("Şifrə dəyişdi. Digər cihazlardakı sessiyalar bağlandı.", "Password changed. Sessions on other devices were closed."),
        "team.progress" => ("Xəritə irəliləyişi", "Map progress"),
        "team.members" => ("Üzvlər", "Members"),
        "team.mentors" => ("Mentorlar", "Mentors"),
        "team.modules_short" => ("modul", "modules"),
        "team.gates" => ("Mərhələ qapıları", "Milestone gates"),
        "team.no_gates" => ("Mərhələ qapısı təyin olunmayıb.", "No milestone gates set."),
        "team.approve" => ("Qapını təsdiqlə", "Approve gate"),
        "team.tasks" => ("Komanda tapşırıqları", "Team tasks"),
        "gate.blocked" => ("Tələblər qalıb", "Requirements left"),
        "gate.ready" => ("Təsdiqə hazırdır", "Ready for approval"),
        "gate.approved" => ("Keçilib", "Passed"),
        // review
        "review.title" => ("Yoxlama", "Review"),
        "review.sub" => ("Bağlı olduğunuz komandaların təhvilləri", "Hand-ins of your assigned teams"),
        "review.waiting" => ("Yoxlama gözləyir", "Waiting for review"),
        "review.empty" => ("Yoxlanacaq iş yoxdur.", "Nothing to review."),
        "review.my_teams" => ("Komandalarım", "My teams"),
        "review.practicals" => ("Praktik işlər", "Practical work"),
        "review.no_practicals" => ("Təsdiq gözləyən praktik iş yoxdur.", "No practical work waiting."),
        "review.verify" => ("Təsdiqlə", "Verify"),
        "review.send_back" => ("Geri qaytar", "Send back"),
        "review.recent" => ("Son yoxlamalar", "Recent reviews"),
        "review.none_done" => ("Hələ yoxlama yoxdur.", "No reviews yet."),
        "review.owner" => ("Kimdən", "From"),
        "review.submission" => ("Təhvil", "Hand-in"),
        "review.score" => ("Rubrika ilə qiymət", "Rubric scoring"),
        "review.pick" => ("Seçin", "Pick"),
        "review.comment" => ("Rəy", "Feedback"),
        "review.accept" => ("Qəbul et", "Accept"),
        "review.revise" => ("Yenidən işləməyə qaytar", "Ask for revision"),
        "review.already" => ("Bu versiya artıq yoxlanıb və ya daha yeni versiya var.", "This version is already reviewed or a newer one exists."),
        "review.history" => ("Əvvəlki versiyalar", "Earlier versions"),
        // dashboard
        "dash.title" => ("Proqram paneli", "Programme dashboard"),
        "dash.export" => ("Reytinq CSV", "Ranking CSV"),
        "dash.participants" => ("İştirakçı", "Participants"),
        "dash.teams" => ("Komanda", "Teams"),
        "dash.mentors" => ("Mentor", "Mentors"),
        "dash.modules" => ("Modul", "Modules"),
        "dash.tasks" => ("Tapşırıq", "Tasks"),
        "dash.waiting" => ("Yoxlama gözləyir", "Waiting reviews"),
        "dash.heatmap" => ("İrəliləyiş xəritəsi", "Progress heatmap"),
        "dash.heatmap_hint" => ("Xanada modulu bitirən komanda üzvlərinin payı göstərilir.", "Each cell shows the share of team members who finished the module."),
        "dash.at_risk" => ("Riskli", "At risk"),
        "dash.no_risk" => ("Riskli komanda və ya iştirakçı yoxdur.", "No teams or people at risk."),
        "dash.recent" => ("Son fəaliyyət", "Recent activity"),
        "risk.overdue" => ("gecikən tapşırıq", "overdue tasks"),
        "risk.inactive" => ("7 gündür aktivlik yoxdur, son", "no activity for 7 days, last"),
        "risk.never" => ("hələ aktivlik yoxdur", "no activity yet"),
        // programmes
        "prog.title" => ("Proqramlar", "Programmes"),
        "prog.list" => ("Təşkilatın proqramları", "Programmes of the organisation"),
        "prog.current" => ("açıq", "open"),
        "prog.archived" => ("arxiv", "archived"),
        "prog.open" => ("Aç", "Open"),
        "prog.archive" => ("Arxivə köçür", "Archive"),
        "prog.restore" => ("Arxivdən çıxar", "Restore"),
        "prog.weights" => ("Reytinq çəkiləri", "Ranking weights"),
        "prog.weights_hint" => ("Çəkilər cəmə görə normallaşdırılır. DemoDay balı sonrakı mərhələdə qoşulacaq.", "Weights are normalised by their sum. The DemoDay score joins in a later phase."),
        "prog.new" => ("Yeni proqram", "New programme"),
        "prog.kind" => ("Növ", "Type"),
        "prog.starts" => ("Başlayır", "Starts"),
        "prog.ends" => ("Bitir", "Ends"),
        "prog.create" => ("Proqram yarat", "Create programme"),
        "kind.incubation" => ("İnkubasiya", "Incubation"),
        "kind.acceleration" => ("Akselerasiya", "Acceleration"),
        "kind.hackathon" => ("Hakaton", "Hackathon"),
        "kind.practicum" => ("Praktikum", "Practicum"),
        "kind.bootcamp" => ("Bootcamp", "Bootcamp"),
        // map editor
        "editor.title" => ("Xəritə redaktoru", "Map editor"),
        "editor.sub" => ("İstiqamətlər, modullar, ön şərtlər, mövzular və bacarıq çəkiləri", "Tracks, modules, prerequisites, topics and skill weights"),
        "editor.preview" => ("Xəritəyə bax", "View map"),
        "editor.tracks" => ("İstiqamətlər", "Tracks"),
        "editor.new_track" => ("Yeni istiqamət", "New track"),
        "editor.new_module" => ("Yeni modul", "New module"),
        "editor.modules" => ("Modullar", "Modules"),
        "editor.edit" => ("Düzəliş", "Edit"),
        "editor.prereqs" => ("Ön şərtlər", "Prerequisites"),
        "editor.add_prereq" => ("Ön şərt əlavə et", "Add prerequisite"),
        "editor.skill_weights" => ("Bacarıq çəkiləri", "Skill weights"),
        "editor.items" => ("Mövzular və yoxlama", "Topics and check"),
        "editor.item_kind" => ("Növ", "Type"),
        "editor.item_title" => ("Başlıq və ya sual", "Title or question"),
        "editor.item_body" => ("Mətn", "Text"),
        "editor.item_url" => ("Link", "Link"),
        "editor.quiz_options" => ("Test variantları (hər sətirdə bir)", "Quiz options (one per line)"),
        "editor.quiz_answer" => ("Düzgün variantın nömrəsi", "Number of the right option"),
        "editor.add_item" => ("Əlavə et", "Add"),
        "editor.track" => ("İstiqamət", "Track"),
        "editor.title_f" => ("Başlıq", "Title"),
        "editor.summary" => ("Qısa təsvir", "Summary"),
        "editor.col" => ("Sütun", "Column"),
        "editor.row" => ("Sətir", "Row"),
        "editor.check" => ("Yoxlama", "Check"),
        // tasks admin
        "tadmin.title" => ("Tapşırıqlar və rubrikalar", "Tasks and rubrics"),
        "tadmin.list" => ("Verilmiş tapşırıqlar", "Assigned tasks"),
        "tadmin.subs" => ("Yoxlanıb / təhvil", "Reviewed / handed in"),
        "tadmin.new" => ("Yeni tapşırıq", "New task"),
        "tadmin.desc" => ("Təsvir", "Description"),
        "tadmin.no_rubric" => ("Rubrikasız", "No rubric"),
        "tadmin.create" => ("Tapşırıq ver", "Assign task"),
        "tadmin.rubrics" => ("Rubrikalar", "Rubrics"),
        "tadmin.new_rubric" => ("Yeni rubrika", "New rubric"),
        "tadmin.criteria" => ("Meyarlar", "Criteria"),
        "tadmin.criteria_hint" => ("Hər sətirdə: Meyar | maksimum bal | çəki", "One per line: Criterion | max score | weight"),
        // people
        "people.title" => ("İştirakçılar və komandalar", "People and teams"),
        "people.invites" => ("Dəvətlər", "Invites"),
        "people.no_team" => ("Komandasız", "No team"),
        "people.max_uses" => ("Neçə nəfər istifadə edə bilər", "How many people can use it"),
        "people.create_invite" => ("Dəvət linki yarat", "Create invite link"),
        "people.invite_ready" => ("Dəvət hazırdır:", "Invite ready:"),
        "people.teams" => ("Komandalar", "Teams"),
        "people.members_short" => ("üzv", "members"),
        "people.new_team" => ("Yeni komanda", "New team"),
        "people.assign_mentor" => ("Mentor təyin et", "Assign a mentor"),
        "people.assign" => ("Təyin et", "Assign"),
        "people.members" => ("Proqram üzvləri", "Programme members"),
        "people.milestone" => ("Yeni mərhələ qapısı", "New milestone gate"),
        "people.milestone_hint" => ("Tələb olunan modul və tapşırıqların nömrələrini vergüllə yazın (xəritə redaktorunda və tapşırıq linklərində görünür).", "Enter the ids of required modules and tasks separated by commas (shown in the editor and task links)."),
        "people.ms_modules" => ("Modul nömrələri", "Module ids"),
        "people.ms_tasks" => ("Tapşırıq nömrələri", "Task ids"),
        // root
        "root.title" => ("Platforma", "Platform"),
        "root.sub" => ("Təşkilatlar və koordinatorlar", "Organisations and coordinators"),
        "root.orgs" => ("Təşkilatlar", "Organisations"),
        "root.inactive" => ("deaktiv", "inactive"),
        "root.programs" => ("proqram", "programmes"),
        "root.users" => ("istifadəçi", "users"),
        "root.activate" => ("Aktiv et", "Activate"),
        "root.deactivate" => ("Deaktiv et", "Deactivate"),
        "root.new_org" => ("Yeni təşkilat və koordinator", "New organisation and coordinator"),
        "root.slug" => ("Qısa ad (slug)", "Short name (slug)"),
        "root.coord_name" => ("Koordinatorun adı", "Coordinator name"),
        "root.create" => ("Yarat", "Create"),
        "root.created" => ("Təşkilat yaradıldı.", "Organisation created."),
        // errors
        "err.unauthorized" => ("Daxil olmaq lazımdır.", "Please log in."),
        "err.forbidden" => ("Bu əməliyyat üçün icazəniz yoxdur.", "You are not allowed to do this."),
        "err.not_found" => ("Tapılmadı.", "Not found."),
        "err.internal" => ("Xəta baş verdi, bir az sonra yenidən cəhd edin.", "Something went wrong, try again shortly."),
        "err.network" => ("Serverə qoşulmaq alınmadı.", "Could not reach the server."),
        "err.duplicate" => ("Bu ad artıq var.", "This name already exists."),
        "err.bad_login" => ("İstifadəçi adı və ya şifrə yanlışdır.", "Wrong username or password."),
        "err.bad_current_password" => ("Hazırkı şifrə yanlışdır.", "Current password is wrong."),
        "err.password_short" => ("Şifrə ən az 8 simvol olmalıdır.", "Password must have at least 8 characters."),
        "err.bad_username" => ("İstifadəçi adı uyğun deyil.", "Username is not valid."),
        "err.username_taken" => ("Bu istifadəçi adı artıq istifadə olunur.", "This username is taken."),
        "err.name_required" => ("Ad yazın.", "Enter a name."),
        "err.title_required" => ("Başlıq yazın.", "Enter a title."),
        "err.text_required" => ("Mətn yazın.", "Enter some text."),
        "err.link_required" => ("Link əlavə edin.", "Add a link."),
        "err.file_required" => ("Fayl yükləyin.", "Upload a file."),
        "err.submission_empty" => ("Link, mətn və ya fayl əlavə edin.", "Add a link, text or a file."),
        "err.bad_url" => ("Link https:// ilə başlamalıdır.", "The link must start with https://."),
        "err.no_program" => ("Aktiv proqram yoxdur.", "No active programme."),
        "err.archived" => ("Proqram arxivdədir, yalnız baxmaq olar.", "The programme is archived and read-only."),
        "err.module_locked" => ("Modul kilidlidir.", "The module is locked."),
        "err.module_finished" => ("Modul artıq bitib və ya yoxlamadadır.", "The module is finished or being checked."),
        "err.items_left" => ("Əvvəl bütün mövzuları işarələyin.", "Mark every topic first."),
        "err.check_required" => ("Bu modulun öz yoxlaması var.", "This module has its own check."),
        "err.bad_transition" => ("Tapşırığın indiki vəziyyətində bu mümkün deyil.", "Not possible in the task's current state."),
        "err.score_missing" => ("Bütün meyarlara bal verin.", "Score every criterion."),
        "err.score_range" => ("Bal meyarın şkalasından kənardadır.", "A score is outside the scale."),
        "err.score_unknown" => ("Naməlum meyar.", "Unknown criterion."),
        "err.comment_required" => ("Yenidən işləmə üçün rəy yazın.", "Write feedback when asking for a revision."),
        "err.cycle" => ("Bu ön şərt dövr yaradır.", "This prerequisite would create a cycle."),
        "err.bad_number" => ("Rəqəm uyğun deyil.", "Number is out of range."),
        "err.bad_kind" => ("Növ uyğun deyil.", "Invalid type."),
        "err.bad_quiz" => ("Ən az iki variant və düzgün cavabın nömrəsi lazımdır.", "Add at least two options and the number of the right one."),
        "err.bad_criteria" => ("Meyarları \"Ad | bal | çəki\" şəklində yazın.", "Write criteria as \"Name | score | weight\"."),
        "err.bad_assignee" => ("Kimə veriləcəyini seçin.", "Choose an assignee."),
        "err.bad_role" => ("Rol uyğun deyil.", "Invalid role."),
        "err.not_mentor" => ("Seçilən şəxs mentor deyil.", "The selected person is not a mentor."),
        "err.bad_weights" => ("Çəkilər 0 ilə 100 arasında olmalı, cəmi sıfırdan böyük.", "Weights must be 0 to 100 with a positive sum."),
        "err.bad_slug" => ("Qısa ad yalnız kiçik latın hərfləri, rəqəm və defisdən ibarət olsun.", "Use lowercase latin letters, digits and hyphens."),
        "err.gate_blocked" => ("Komanda bu qapının tələblərini hələ ödəmir.", "The team does not meet this gate's requirements yet."),
        "err.file_type" => ("Bu fayl növü qəbul olunmur.", "This file type is not accepted."),
        "err.file_size" => ("Fayl çox böyükdür.", "The file is too large."),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCES: &[&str] = &[
        include_str!("ui/mod.rs"),
        include_str!("ui/admin.rs"),
        include_str!("ui/auth.rs"),
        include_str!("ui/landing.rs"),
        include_str!("ui/learn.rs"),
        include_str!("ui/profile.rs"),
        include_str!("ui/review.rs"),
        include_str!("ui/tasks.rs"),
    ];

    /// Every `"group.key"` literal used in UI code has a translation.
    #[test]
    fn all_static_keys_translated() {
        let groups = [
            "common", "nav", "nf", "land", "login", "join", "role", "st", "home", "act", "map",
            "module", "item", "check", "tasks", "task", "assign", "sk", "rank", "profile", "badge",
            "settings", "team", "gate", "review", "dash", "risk", "prog", "kind", "editor",
            "tadmin", "people", "root", "err", "foot",
        ];
        let mut missing = Vec::new();
        for src in SOURCES {
            for part in src.split('"').skip(1).step_by(2) {
                if let Some((g, rest)) = part.split_once('.') {
                    if groups.contains(&g)
                        && !rest.is_empty()
                        && rest
                            .chars()
                            .all(|c| c.is_ascii_lowercase() || c == '_' || c.is_ascii_digit())
                        && lookup(part).is_none()
                    {
                        missing.push(part.to_string());
                    }
                }
            }
        }
        assert!(missing.is_empty(), "missing translations: {missing:?}");
    }

    #[test]
    fn dynamic_keys_translated() {
        for s in [
            "assigned",
            "in_progress",
            "submitted",
            "accepted",
            "revise",
            "overdue",
            "done",
            "open",
            "pending",
            "locked",
        ] {
            assert!(lookup(&format!("st.{s}")).is_some(), "st.{s}");
        }
        for r in ["participant", "mentor", "coordinator", "root"] {
            assert!(lookup(&format!("role.{r}")).is_some());
        }
        for g in ["blocked", "ready", "approved"] {
            assert!(lookup(&format!("gate.{g}")).is_some());
        }
        for a in [
            "module_done",
            "module_saved",
            "quiz_failed",
            "practical_sent",
            "practical_ok",
            "practical_back",
            "task_created",
            "task_started",
            "submitted",
            "review_accepted",
            "review_revise",
            "gate_approved",
            "team_created",
            "program_created",
            "weights_changed",
            "org_created",
            "joined",
        ] {
            assert!(lookup(&format!("act.{a}")).is_some(), "act.{a}");
        }
    }

    /// Server error keys used in services are translated.
    #[test]
    fn server_error_keys_translated() {
        let srcs = [
            include_str!("ssr/mod.rs"),
            include_str!("ssr/auth.rs"),
            include_str!("ssr/svc/mod.rs"),
            include_str!("ssr/svc/account.rs"),
            include_str!("ssr/svc/admin.rs"),
            include_str!("ssr/svc/learn.rs"),
            include_str!("ssr/svc/review.rs"),
            include_str!("ssr/svc/tasks.rs"),
            include_str!("api.rs"),
        ];
        for src in srcs {
            for part in src.split('"').skip(1).step_by(2) {
                if (part.starts_with("err.")
                    || part.starts_with("badge.")
                    || part.starts_with("risk."))
                    && part
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c == '_' || c == '.')
                {
                    assert!(lookup(part).is_some(), "missing {part}");
                }
            }
        }
    }

    /// Copy rules: no long dashes, no middle-dot separators, no curly quotes.
    #[test]
    fn copy_rules() {
        let src = include_str!("i18n.rs");
        let table = src.split("#[cfg(test)]").next().unwrap();
        for bad in [
            '\u{2014}', '\u{2013}', '\u{201C}', '\u{201D}', '\u{2018}', '\u{2019}', '\u{00B7}',
        ] {
            assert!(!table.contains(bad), "forbidden char {bad:?}");
        }
    }

    #[test]
    fn lang_codes() {
        assert_eq!(Lang::from_code("en"), Lang::En);
        assert_eq!(Lang::from_code("xx"), Lang::Az);
        assert_eq!(Lang::En.code(), "en");
        assert_eq!(t(Lang::En, "nav.map"), "Map");
        assert_eq!(t(Lang::Az, "nope.nope"), "?");
    }
}
