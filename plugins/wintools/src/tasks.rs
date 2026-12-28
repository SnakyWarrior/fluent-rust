//! Task Scheduler: every scheduled task with its state, run, ended, turned off, deleted; new ones of the simple kinds.
use crate::{board::{self, Board, Command, Fail, Field, Row}, events::field, gui::*};
use windows::{Win32::{Foundation::{VARIANT_BOOL, VARIANT_TRUE}, System::{Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx}, TaskScheduler::*, Variant::VARIANT}}, core::BSTR};
use winrust_common::{t, tf};

const RUN: usize = 1;
const END: usize = 2;
const TOGGLE: usize = 3;
const DELETE: usize = 4;
const NEW: usize = 5;

const RUNNING: u32 = 1;
const OFF: u32 = 2;

impl From<windows::core::Error> for Fail {
    fn from(e: windows::core::Error) -> Self { Fail { denied: e.code().0 as u32 == 0x8007_0005, text: e.message() } }
}

fn service() -> Result<ITaskService, Fail> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED); // already done on this thread: fine
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let v = VARIANT::default();
        s.Connect(&v, &v, &v, &v)?;
        Ok(s)
    }
}

/// An OLE date (days since 30 December 1899, local time) as "2026-12-27 09:30"; nothing for "never".
fn date(d: f64) -> String {
    if d < 36_526.0 { return String::new(); } // before 2000: Windows says 30 November 1999 for a task that never ran
    let minutes = (d * 1440.0).round() as i64;
    let (y, m, day) = civil(minutes.div_euclid(1440) - 25569);
    let of_day = minutes.rem_euclid(1440);
    format!("{y:04}-{m:02}-{day:02} {:02}:{:02}", of_day / 60, of_day % 60)
}

/// Days since 1970 as year, month, day (Howard Hinnant's algorithm).
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m, doy - (153 * mp + 2) / 5 + 1)
}

fn at_logon() -> &'static str { t!("При входе в систему", "At sign-in", ar: "عند تسجيل الدخول", ja: "サインイン時", pt: "Ao entrar", zh: "登录时", es: "Al iniciar sesión", de: "Bei Anmeldung", fr: "À l’ouverture de session", tr: "Oturum açıldığında", tw: "登入時", ko: "로그인할 때", uk: "Під час входу", pl: "Przy logowaniu") }
fn daily() -> &'static str { t!("Ежедневно", "Every day", ar: "يوميًا", ja: "毎日", pt: "Todos os dias", zh: "每天", es: "Todos los días", de: "Täglich", fr: "Tous les jours", tr: "Her gün", tw: "每天", ko: "매일", uk: "Щодня", pl: "Codziennie") }
fn once() -> &'static str { t!("Один раз", "Once", ar: "مرة واحدة", ja: "1 回", pt: "Uma vez", zh: "一次", es: "Una vez", de: "Einmal", fr: "Une fois", tr: "Bir kez", tw: "一次", ko: "한 번", uk: "Один раз", pl: "Raz") }

/// What starts the task, from its definition.
fn triggers(xml: &str) -> String {
    let kinds = [
        ("<BootTrigger", t!("При запуске компьютера", "At startup", ar: "عند بدء التشغيل", ja: "起動時", pt: "Na inicialização", zh: "启动时", es: "Al iniciar el equipo", de: "Beim Start", fr: "Au démarrage", tr: "Başlangıçta", tw: "啟動時", ko: "시작할 때", uk: "Під час запуску", pl: "Przy uruchamianiu")),
        ("<LogonTrigger", at_logon()),
        ("<CalendarTrigger", t!("По расписанию", "On a schedule", ar: "وفق جدول", ja: "スケジュール", pt: "Com agendamento", zh: "按计划", es: "Según una programación", de: "Nach Zeitplan", fr: "Selon une planification", tr: "Zamanlamaya göre", tw: "依排程", ko: "일정에 따라", uk: "За розкладом", pl: "Według harmonogramu")),
        ("<TimeTrigger", t!("В заданное время", "At a time", ar: "في وقت محدد", ja: "指定時刻", pt: "Em um horário", zh: "在指定时间", es: "A una hora", de: "Zu einer Zeit", fr: "À une heure donnée", tr: "Belirli bir saatte", tw: "在指定時間", ko: "지정한 시간", uk: "У заданий час", pl: "O określonej godzinie")),
        ("<EventTrigger", t!("По событию", "On an event", ar: "عند حدث", ja: "イベント時", pt: "Em um evento", zh: "发生事件时", es: "Al producirse un evento", de: "Bei einem Ereignis", fr: "Sur un événement", tr: "Bir olayda", tw: "發生事件時", ko: "이벤트 발생 시", uk: "За подією", pl: "Po zdarzeniu")),
        ("<IdleTrigger", t!("При простое", "When idle", ar: "عند الخمول", ja: "アイドル時", pt: "Quando ocioso", zh: "空闲时", es: "En inactividad", de: "Bei Leerlauf", fr: "En cas d’inactivité", tr: "Boştayken", tw: "閒置時", ko: "유휴 상태일 때", uk: "Під час простою", pl: "Podczas bezczynności")),
        ("<SessionStateChangeTrigger", t!("При смене сеанса", "On session change", ar: "عند تغيّر الجلسة", ja: "セッションの変更時", pt: "Ao mudar a sessão", zh: "会话更改时", es: "Al cambiar la sesión", de: "Bei Sitzungswechsel", fr: "Au changement de session", tr: "Oturum değiştiğinde", tw: "工作階段變更時", ko: "세션 변경 시", uk: "Під час зміни сеансу", pl: "Przy zmianie sesji")),
    ];
    kinds.into_iter().filter(|k| xml.contains(k.0)).map(|k| k.1).collect::<Vec<_>>().join(", ")
}

fn state_text(s: TASK_STATE) -> &'static str {
    match s {
        TASK_STATE_READY => t!("Готово", "Ready", ar: "جاهز", ja: "準備完了", pt: "Pronto", zh: "就绪", es: "Listo", de: "Bereit", fr: "Prêt", tr: "Hazır", tw: "就緒", ko: "준비", uk: "Готово", pl: "Gotowe"),
        TASK_STATE_RUNNING => t!("Выполняется", "Running", ar: "قيد التشغيل", ja: "実行中", pt: "Em execução", zh: "正在运行", es: "En ejecución", de: "Wird ausgeführt", fr: "En cours", tr: "Çalışıyor", tw: "執行中", ko: "실행 중", uk: "Виконується", pl: "Uruchomione"),
        TASK_STATE_DISABLED => t!("Отключено", "Disabled", ar: "معطل", ja: "無効", pt: "Desabilitado", zh: "禁用", es: "Deshabilitado", de: "Deaktiviert", fr: "Désactivé", tr: "Devre dışı", tw: "已停用", ko: "사용 안 함", uk: "Вимкнено", pl: "Wyłączone"),
        TASK_STATE_QUEUED => t!("В очереди", "Queued", ar: "في قائمة الانتظار", ja: "キューに登録済み", pt: "Na fila", zh: "已排队", es: "En cola", de: "In Warteschlange", fr: "En file d’attente", tr: "Kuyrukta", tw: "已排入佇列", ko: "대기 중", uk: "У черзі", pl: "W kolejce"),
        _ => "",
    }
}

fn unescape(s: &str) -> String { s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&") }
fn escape(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }

unsafe fn row(t: &IRegisteredTask) -> windows::core::Result<Row> {
    unsafe {
        let (path, state) = (t.Path()?.to_string(), t.State()?);
        let xml = t.Xml().map(|x| x.to_string()).unwrap_or_default();
        let get = |tag| field(&xml, tag, None).map(|s| unescape(s.trim())).unwrap_or_default();
        let result = t.LastTaskResult().unwrap_or(0) as u32;
        let last = date(t.LastRunTime().unwrap_or(0.0));
        let command = [get("Command"), get("Arguments")].join(" ");
        // some of Windows' tasks name a text in a file instead of telling it
        let about = Some(get("Description")).filter(|d| !d.starts_with("$(")).unwrap_or_default();
        let author = Some(get("Author")).filter(|d| !d.starts_with("$(")).unwrap_or_default();
        let result = if last.is_empty() { String::new() } else { format!("0x{result:X}") };
        Ok(Row {
            cells: vec![t.Name()?.to_string(), state_text(state).into(), triggers(&xml), date(t.NextRunTime().unwrap_or(0.0)), last, result],
            about: [about, author, path.clone(), command].iter().filter(|s| !s.trim().is_empty()).map(|s| s.trim().to_string()).collect::<Vec<_>>().join("\n"),
            key: path,
            state: match state { TASK_STATE_RUNNING => RUNNING, TASK_STATE_DISABLED => OFF, _ => 0 }, ..Row::default()
        })
    }
}

fn load() -> Result<Vec<Row>, Fail> {
    let s = service()?;
    let mut rows = vec![];
    unsafe {
        let mut todo = vec![s.GetFolder(&BSTR::from("\\"))?];
        while let Some(f) = todo.pop() {
            // a folder that is not for this user is left out
            if let Ok(all) = f.GetTasks(TASK_ENUM_HIDDEN.0) {
                for i in 1..=all.Count().unwrap_or(0) {
                    if let Ok(t) = all.get_Item(&VARIANT::from(i)) && let Ok(r) = row(&t) { rows.push(r); }
                }
            }
            if let Ok(all) = f.GetFolders(0) {
                for i in 1..=all.Count().unwrap_or(0) {
                    if let Ok(f) = all.get_Item(&VARIANT::from(i)) { todo.push(f); }
                }
            }
        }
    }
    Ok(rows)
}

fn on(id: usize, r: &Row) -> bool {
    match id {
        RUN => r.state == 0,
        END => r.state == RUNNING,
        _ => true,
    }
}

/// Hours and minutes of "9:05".
fn clock(s: &str) -> Option<(u32, u32)> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some((h, m))
}

/// "2026-12-27", a day there is.
fn day(s: &str) -> Option<String> {
    let v: Vec<i64> = s.trim().split('-').map(str::parse).collect::<Result<_, _>>().ok()?;
    let &[y, m, d] = v.as_slice() else { return None };
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let long = match m { 1 | 3 | 5 | 7 | 8 | 10 | 12 => 31, 4 | 6 | 9 | 11 => 30, 2 => 28 + leap as i64, _ => return None };
    ((2000..10_000).contains(&y) && (1..=long).contains(&d)).then(|| format!("{y:04}-{m:02}-{d:02}"))
}

/// The answers of the form: name, program, arguments, when (0 sign-in, 1 daily, 2 once), date, time.
fn definition(v: &[String], user: &str) -> Option<String> {
    let start = || Some(format!("<StartBoundary>{}T{:02}:{:02}:00</StartBoundary>", day(&v[4])?, clock(&v[5])?.0, clock(&v[5])?.1));
    let trigger = match v[3].as_str() {
        "0" => format!("<LogonTrigger><UserId>{}</UserId></LogonTrigger>", escape(user)),
        "1" => format!("<CalendarTrigger>{}<ScheduleByDay><DaysInterval>1</DaysInterval></ScheduleByDay></CalendarTrigger>", start()?),
        _ => format!("<TimeTrigger>{}</TimeTrigger>", start()?),
    };
    let args = if v[2].trim().is_empty() { String::new() } else { format!("<Arguments>{}</Arguments>", escape(v[2].trim())) };
    Some(format!(
        r#"<?xml version="1.0" encoding="UTF-16"?><Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task"><RegistrationInfo><Author>{0}</Author></RegistrationInfo><Triggers>{trigger}</Triggers><Principals><Principal id="Author"><UserId>{0}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals><Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><StartWhenAvailable>true</StartWhenAvailable><ExecutionTimeLimit>PT0S</ExecutionTimeLimit></Settings><Actions Context="Author"><Exec><Command>{1}</Command>{args}</Exec></Actions></Task>"#,
        escape(user), escape(v[1].trim().trim_matches('"'))
    ))
}

fn user() -> String { format!("{}\\{}", std::env::var("USERDOMAIN").unwrap_or_default(), std::env::var("USERNAME").unwrap_or_default()) }

fn wrong(v: &[String]) -> Result<(), String> {
    let name = v[0].trim();
    if name.is_empty() || name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) {
        return Err(t!("Введите имя без знаков \\ / : * ? \" < > |", "Enter a name without \\ / : * ? \" < > |", ar: "أدخل اسمًا من دون \\ / : * ? \" < > |", ja: "\\ / : * ? \" < > | を含まない名前を入力してください", pt: "Digite um nome sem \\ / : * ? \" < > |", zh: "请输入不含 \\ / : * ? \" < > | 的名称", es: "Escriba un nombre sin \\ / : * ? \" < > |", de: "Geben Sie einen Namen ohne \\ / : * ? \" < > | ein", fr: "Entrez un nom sans \\ / : * ? \" < > |", tr: "\\ / : * ? \" < > | içermeyen bir ad girin", tw: "請輸入不含 \\ / : * ? \" < > | 的名稱", ko: "\\ / : * ? \" < > | 없이 이름을 입력하세요", uk: "Введіть ім’я без знаків \\ / : * ? \" < > |", pl: "Wpisz nazwę bez znaków \\ / : * ? \" < > |").into());
    }
    if v[1].trim().is_empty() {
        return Err(t!("Выберите программу", "Choose a program", ar: "اختر برنامجًا", ja: "プログラムを選択してください", pt: "Escolha um programa", zh: "请选择程序", es: "Elija un programa", de: "Wählen Sie ein Programm", fr: "Choisissez un programme", tr: "Bir program seçin", tw: "請選擇程式", ko: "프로그램을 선택하세요", uk: "Виберіть програму", pl: "Wybierz program").into());
    }
    definition(v, "").map(|_| ()).ok_or_else(|| t!("Дата пишется как 2026-12-31, время как 09:30", "Write the date as 2026-12-31 and the time as 09:30", ar: "اكتب التاريخ بالشكل 2026-12-31 والوقت بالشكل 09:30", ja: "日付は 2026-12-31、時刻は 09:30 の形式で入力してください", pt: "Escreva a data como 2026-12-31 e a hora como 09:30", zh: "日期请写成 2026-12-31，时间请写成 09:30", es: "Escriba la fecha como 2026-12-31 y la hora como 09:30", de: "Datum als 2026-12-31 und Uhrzeit als 09:30 eingeben", fr: "Écrivez la date comme 2026-12-31 et l’heure comme 09:30", tr: "Tarihi 2026-12-31, saati 09:30 biçiminde yazın", tw: "日期請寫成 2026-12-31，時間請寫成 09:30", ko: "날짜는 2026-12-31, 시간은 09:30 형식으로 입력하세요", uk: "Дата пишеться як 2026-12-31, час як 09:30", pl: "Datę wpisz jako 2026-12-31, a godzinę jako 09:30").into())
}

fn today() -> String {
    let mut n = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut n) };
    format!("{:04}-{:02}-{:02}", n.wYear, n.wMonth, n.wDay)
}

fn ask(h: HWND, id: usize, row: Option<&Row>) -> Option<String> {
    match id {
        NEW => {
            let fields = [
                Field::Line(t!("Имя", "Name", ar: "الاسم", ja: "名前", pt: "Nome", zh: "名称", es: "Nombre", de: "Name", fr: "Nom", tr: "Ad", tw: "名稱", ko: "이름", uk: "Ім’я", pl: "Nazwa"), String::new()),
                Field::File(t!("Программа", "Program", ar: "البرنامج", ja: "プログラム", pt: "Programa", zh: "程序", es: "Programa", de: "Programm", fr: "Programme", tr: "Program", tw: "程式", ko: "프로그램", uk: "Програма", pl: "Program"), String::new()),
                Field::Line(t!("Аргументы", "Arguments", ar: "الوسيطات", ja: "引数", pt: "Argumentos", zh: "参数", es: "Argumentos", de: "Argumente", fr: "Arguments", tr: "Bağımsız değişkenler", tw: "引數", ko: "인수", uk: "Аргументи", pl: "Argumenty"), String::new()),
                Field::Pick(t!("Когда", "When", ar: "متى", ja: "実行のタイミング", pt: "Quando", zh: "何时", es: "Cuándo", de: "Wann", fr: "Quand", tr: "Ne zaman", tw: "何時", ko: "시기", uk: "Коли", pl: "Kiedy"), &[at_logon(), daily(), once()], 1),
                Field::Line(t!("Начиная с даты", "Starting on", ar: "بدءًا من", ja: "開始日", pt: "A partir de", zh: "开始日期", es: "A partir del", de: "Ab dem", fr: "À partir du", tr: "Başlangıç tarihi", tw: "開始日期", ko: "시작 날짜", uk: "Починаючи з", pl: "Od dnia"), today()),
                Field::Line(t!("Время", "Time", ar: "الوقت", ja: "時刻", pt: "Hora", zh: "时间", es: "Hora", de: "Uhrzeit", fr: "Heure", tr: "Saat", tw: "時間", ko: "시간", uk: "Час", pl: "Godzina"), "09:00".into()),
            ];
            board::form(h, new_label(), &fields, wrong).map(|v| v.join("\n"))
        }
        DELETE => {
            let name = &row?.cells[0];
            confirm(h, &tf!("Удалить задачу «{}»? Вернуть её нельзя.", "Delete the task {}? It cannot be brought back.", ar: "هل تريد حذف المهمة {}؟ لا يمكن استعادتها.", ja: "タスク {} を削除しますか? 元に戻すことはできません。", pt: "Excluir a tarefa {}? Não é possível recuperá-la.", zh: "是否删除任务 {}？删除后无法恢复。", es: "¿Eliminar la tarea {}? No se puede recuperar.", de: "Aufgabe {} löschen? Sie kann nicht wiederhergestellt werden.", fr: "Supprimer la tâche {} ? Elle ne pourra pas être récupérée.", tr: "{} görevi silinsin mi? Geri getirilemez.", tw: "要刪除工作 {} 嗎？刪除後無法復原。", ko: "{} 작업을 삭제할까요? 되돌릴 수 없습니다.", uk: "Видалити завдання {}? Повернути його не можна.", pl: "Usunąć zadanie {}? Nie można go przywrócić.", name)).then(String::new)
        }
        TOGGLE => row.map(|r| (r.state == OFF).to_string()), // what it becomes
        _ => Some(String::new()),
    }
}

fn act(id: usize, path: &str, answer: &str) -> Result<(), Fail> {
    let root = unsafe { service()?.GetFolder(&BSTR::from("\\")) }?;
    let v = VARIANT::default();
    unsafe {
        if id == NEW {
            let a: Vec<String> = answer.split('\n').map(Into::into).collect();
            let Some(xml) = definition(&a, &user()) else { return Ok(()) };
            // TASK_CREATE: a task of this name stays as it is, and the user is told
            root.RegisterTask(&BSTR::from(a[0].trim()), &BSTR::from(xml), TASK_CREATE.0, &v, &v, TASK_LOGON_INTERACTIVE_TOKEN, &v)?;
            return Ok(());
        }
        if id == DELETE { return Ok(root.DeleteTask(&BSTR::from(path), 0)?); }
        let task = root.GetTask(&BSTR::from(path))?;
        match id {
            RUN => _ = task.Run(&v)?,
            END => task.Stop(0)?,
            _ => task.SetEnabled(if answer == "true" { VARIANT_TRUE } else { VARIANT_BOOL(0) })?,
        }
    }
    Ok(())
}

fn new_label() -> &'static str { t!("Создать", "New task", ar: "مهمة جديدة", ja: "新しいタスク", pt: "Nova tarefa", zh: "新建任务", es: "Nueva tarea", de: "Neue Aufgabe", fr: "Nouvelle tâche", tr: "Yeni görev", tw: "新增工作", ko: "새 작업", uk: "Створити", pl: "Nowe zadanie") }

pub fn run() {
    board::run(Board {
        tool: "tasks",
        title: t!("Планировщик заданий", "Task Scheduler", ar: "جدولة المهام", ja: "タスク スケジューラ", pt: "Agendador de Tarefas", zh: "任务计划程序", es: "Programador de tareas", de: "Aufgabenplanung", fr: "Planificateur de tâches", tr: "Görev Zamanlayıcı", tw: "工作排程器", ko: "작업 스케줄러", uk: "Планувальник завдань", pl: "Harmonogram zadań"),
        cols: vec![
            (t!("Имя", "Name", ar: "الاسم", ja: "名前", pt: "Nome", zh: "名称", es: "Nombre", de: "Name", fr: "Nom", tr: "Ad", tw: "名稱", ko: "이름", uk: "Ім’я", pl: "Nazwa"), 310),
            (t!("Состояние", "Status", ar: "الحالة", ja: "状態", pt: "Status", zh: "状态", es: "Estado", de: "Status", fr: "État", tr: "Durum", tw: "狀態", ko: "상태", uk: "Стан", pl: "Stan"), 110),
            (t!("Запускается", "Starts", ar: "يبدأ", ja: "トリガー", pt: "Inicia", zh: "触发器", es: "Se inicia", de: "Startet", fr: "Démarre", tr: "Başlar", tw: "觸發程序", ko: "트리거", uk: "Запускається", pl: "Uruchamia się"), 210),
            (t!("Следующий запуск", "Next run", ar: "التشغيل التالي", ja: "次回の実行", pt: "Próxima execução", zh: "下次运行", es: "Próxima ejecución", de: "Nächste Ausführung", fr: "Prochaine exécution", tr: "Sonraki çalışma", tw: "下次執行", ko: "다음 실행", uk: "Наступний запуск", pl: "Następne uruchomienie"), 135),
            (t!("Прошлый запуск", "Last run", ar: "آخر تشغيل", ja: "前回の実行", pt: "Última execução", zh: "上次运行", es: "Última ejecución", de: "Letzte Ausführung", fr: "Dernière exécution", tr: "Son çalışma", tw: "上次執行", ko: "마지막 실행", uk: "Останній запуск", pl: "Ostatnie uruchomienie"), 135),
            (t!("Результат", "Result", ar: "النتيجة", ja: "結果", pt: "Resultado", zh: "结果", es: "Resultado", de: "Ergebnis", fr: "Résultat", tr: "Sonuç", tw: "結果", ko: "결과", uk: "Результат", pl: "Wynik"), 90),
        ],
        places: vec![],
        commands: vec![
            Command { id: NEW, glyph: "\u{E710}", label: new_label(), row: false },
            Command { id: RUN, glyph: "\u{E768}", label: t!("Выполнить", "Run", ar: "تشغيل", ja: "実行", pt: "Executar", zh: "运行", es: "Ejecutar", de: "Ausführen", fr: "Exécuter", tr: "Çalıştır", tw: "執行", ko: "실행", uk: "Виконати", pl: "Uruchom"), row: true },
            Command { id: END, glyph: "\u{E71A}", label: t!("Завершить", "End", ar: "إنهاء", ja: "終了", pt: "Encerrar", zh: "结束", es: "Finalizar", de: "Beenden", fr: "Terminer", tr: "Bitir", tw: "結束", ko: "끝내기", uk: "Завершити", pl: "Zakończ"), row: true },
            Command { id: TOGGLE, glyph: "\u{E7E8}", label: t!("Вкл./откл.", "Turn on or off", ar: "تشغيل أو إيقاف", ja: "有効/無効", pt: "Ativar ou desativar", zh: "启用/禁用", es: "Activar o desactivar", de: "Ein- oder ausschalten", fr: "Activer ou désactiver", tr: "Aç veya kapat", tw: "啟用/停用", ko: "켜기/끄기", uk: "Увімкнути чи вимкнути", pl: "Włącz lub wyłącz"), row: true },
            Command { id: DELETE, glyph: "\u{E74D}", label: t!("Удалить", "Delete", ar: "حذف", ja: "削除", pt: "Excluir", zh: "删除", es: "Eliminar", de: "Löschen", fr: "Supprimer", tr: "Sil", tw: "刪除", ko: "삭제", uk: "Видалити", pl: "Usuń"), row: true },
        ],
        open: 0, sort: 0, arg: String::new(), idle: String::new, watch: None, load, on, ask, act,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_of_the_scheduler_are_read() {
        assert_eq!(date(0.0), "");
        assert_eq!(date(36_494.0), "", "30 November 1999 stands for never");
        assert_eq!(date(36_526.0), "2000-01-01 00:00");
        assert_eq!(date(45_351.75), "2024-02-29 18:00");
        assert_eq!(date(45_351.999_99), "2024-03-01 00:00", "rounded to the minute over midnight");
    }

    #[test]
    fn a_new_task_needs_a_day_and_an_hour_there_are() {
        assert_eq!((clock("9:05"), clock("24:00"), clock("12"), clock("7:60")), (Some((9, 5)), None, None, None));
        assert_eq!(day("2028-2-29").as_deref(), Some("2028-02-29"));
        for bad in ["2027-02-29", "2027-13-01", "2027-01", "x", "2027-04-31"] { assert_eq!(day(bad), None, "{bad}"); }
        let v = |when: &str, date: &str| ["a", "\"C:\\a & b.exe\"", " -x \"1\" ", when, date, "09:30"].map(String::from);
        let xml = definition(&v("1", "2027-01-02"), "PC\\me").unwrap();
        assert!(xml.contains("<Command>C:\\a &amp; b.exe</Command><Arguments>-x &quot;1&quot;</Arguments>") && xml.contains("2027-01-02T09:30:00") && xml.contains("ScheduleByDay"));
        assert!(definition(&v("2", "nope"), "u").is_none());
        assert!(definition(&v("0", "nope"), "u").is_some(), "at sign-in there is no date");
        assert_eq!(unescape(&escape("a<b & \"c\"")), "a<b & \"c\"");
    }

    #[test]
    fn the_tasks_of_this_pc_are_read() {
        assert!(load().ok().expect("a list").iter().any(|r| r.key.starts_with("\\Microsoft\\Windows\\")));
    }
}
