use chrono::{Datelike, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};
use std::fmt::Display;

mod it;
mod pt;
mod nl;
mod sv;
mod da;
mod nb;
mod fi;
mod cs;
mod sk;
mod hu;
mod ro;
mod bg;
mod el;
mod hr;
mod sr;
mod sl;
mod lt;
mod lv;
mod et;
mod tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Lang {
    En,
    De,
    Pl,
    Fr,
    Es,
    Ru,
    Uk,
    Be,
    Zh,
    It,
    Pt,
    Nl,
    Sv,
    Da,
    Nb,
    Fi,
    Cs,
    Sk,
    Hu,
    Ro,
    Bg,
    El,
    Hr,
    Sr,
    Sl,
    Lt,
    Lv,
    Et,
    Tr,
}

impl Lang {
    pub const ALL: [Lang; 29] = [
        Lang::En,
        Lang::Cs,
        Lang::Da,
        Lang::De,
        Lang::Et,
        Lang::Es,
        Lang::Fr,
        Lang::Hr,
        Lang::It,
        Lang::Lv,
        Lang::Lt,
        Lang::Hu,
        Lang::Nl,
        Lang::Nb,
        Lang::Pl,
        Lang::Pt,
        Lang::Ro,
        Lang::Sk,
        Lang::Sl,
        Lang::Sr,
        Lang::Fi,
        Lang::Sv,
        Lang::Tr,
        Lang::El,
        Lang::Be,
        Lang::Bg,
        Lang::Ru,
        Lang::Uk,
        Lang::Zh,
    ];

    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::De => "Deutsch",
            Lang::Pl => "Polski",
            Lang::Fr => "Français",
            Lang::Es => "Español",
            Lang::Ru => "Русский",
            Lang::Uk => "Українська",
            Lang::Be => "Беларуская",
            Lang::Zh => "简体中文",
            Lang::It => "Italiano",
            Lang::Pt => "Português",
            Lang::Nl => "Nederlands",
            Lang::Sv => "Svenska",
            Lang::Da => "Dansk",
            Lang::Nb => "Norsk bokmål",
            Lang::Fi => "Suomi",
            Lang::Cs => "Čeština",
            Lang::Sk => "Slovenčina",
            Lang::Hu => "Magyar",
            Lang::Ro => "Română",
            Lang::Bg => "Български",
            Lang::El => "Ελληνικά",
            Lang::Hr => "Hrvatski",
            Lang::Sr => "Srpski",
            Lang::Sl => "Slovenščina",
            Lang::Lt => "Lietuvių",
            Lang::Lv => "Latviešu",
            Lang::Et => "Eesti",
            Lang::Tr => "Türkçe",
        }
    }

    pub fn from_locale(tag: &str) -> Lang {
        let primary = tag.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
        match primary.as_str() {
            "de" => Lang::De,
            "pl" => Lang::Pl,
            "fr" => Lang::Fr,
            "es" => Lang::Es,
            "ru" => Lang::Ru,
            "uk" => Lang::Uk,
            "be" => Lang::Be,
            "zh" => Lang::Zh,
            "it" => Lang::It,
            "pt" => Lang::Pt,
            "nl" => Lang::Nl,
            "sv" => Lang::Sv,
            "da" => Lang::Da,
            "fi" => Lang::Fi,
            "cs" => Lang::Cs,
            "sk" => Lang::Sk,
            "hu" => Lang::Hu,
            "ro" => Lang::Ro,
            "bg" => Lang::Bg,
            "el" => Lang::El,
            "hr" => Lang::Hr,
            "sr" => Lang::Sr,
            "sl" => Lang::Sl,
            "lt" => Lang::Lt,
            "lv" => Lang::Lv,
            "et" => Lang::Et,
            "tr" => Lang::Tr,
            "nb" | "no" | "nn" => Lang::Nb,
            _ => Lang::En,
        }
    }

    fn idx(self) -> usize {
        self as usize
    }

    fn locale(self) -> Option<&'static Locale> {
        Some(match self {
            Lang::It => &it::LOCALE,
            Lang::Pt => &pt::LOCALE,
            Lang::Nl => &nl::LOCALE,
            Lang::Sv => &sv::LOCALE,
            Lang::Da => &da::LOCALE,
            Lang::Nb => &nb::LOCALE,
            Lang::Fi => &fi::LOCALE,
            Lang::Cs => &cs::LOCALE,
            Lang::Sk => &sk::LOCALE,
            Lang::Hu => &hu::LOCALE,
            Lang::Ro => &ro::LOCALE,
            Lang::Bg => &bg::LOCALE,
            Lang::El => &el::LOCALE,
            Lang::Hr => &hr::LOCALE,
            Lang::Sr => &sr::LOCALE,
            Lang::Sl => &sl::LOCALE,
            Lang::Lt => &lt::LOCALE,
            Lang::Lv => &lv::LOCALE,
            Lang::Et => &et::LOCALE,
            Lang::Tr => &tr::LOCALE,
            _ => return None,
        })
    }
}

struct Locale {
    tr: fn(T) -> &'static str,
    months: [&'static str; 12],
    months_gen: [&'static str; 12],
    weekdays: [&'static str; 7],
    weekdays_short: [&'static str; 7],
    long_date: &'static str,
    day_month: &'static str,
    month_year: &'static str,
}

impl Locale {
    fn format(&self, pattern: &str, d: NaiveDate) -> String {
        let m = (d.month() - 1) as usize;
        pattern
            .replace("{wd}", self.weekdays[d.weekday().num_days_from_monday() as usize])
            .replace("{mg}", self.months_gen[m])
            .replace("{m}", self.months[m])
            .replace("{d}", &d.day().to_string())
            .replace("{y}", &d.year().to_string())
    }
}

#[derive(Clone, Copy, Debug)]
pub enum T {
    Today,
    Tomorrow,
    AllDay,
    NoEvents,
    NoEventsAhead,
    NoTitle,
    Now,
    InMinutes,
    Join,
    Welcome,
    AddAccount,
    Settings,
    Back,
    Refresh,
    Syncing,
    Offline,
    Updated,
    NotSynced,
    Pin,
    Hide,
    ShowHide,
    Quit,
    Accounts,
    General,
    Language,
    SystemDefault,
    Theme,
    Dark,
    Light,
    WeekStart,
    TimeFormat,
    H24,
    H12,
    DaysToShow,
    SyncEvery,
    Minutes,
    StartWithWindows,
    ShowInTaskbar,
    Remove,
    Connect,
    SignIn,
    Cancel,
    WaitingBrowser,
    Connecting,
    ServerUrl,
    Username,
    Password,
    AppleId,
    AppPassword,
    ICloudHint,
    CalDavHint,
    IcsUrl,
    DisplayName,
    Preset,
    Custom,
    ProvGoogleDesc,
    ProvMicrosoftDesc,
    ProvICloudDesc,
    ProvCalDavDesc,
    ProvIcs,
    ProvIcsDesc,
    DevCreds,
    DevCredsHint,
    DevGuide,
    ClientId,
    ClientSecret,
    SignedInPage,
    About,
    AboutText,
    GoToToday,
    PrevMonth,
    NextMonth,
    SyncErrors,
    Calendars,
    ChooseProvider,
    Appearance,
    AccentColor,
    Clock,
    Off,
    ClockMinutes,
    ClockSeconds,
    Behavior,
    CloseToTray,
    StartHidden,
    Hotkey,
    PressKeys,
    Change,
    NoneValue,
    HotkeyInUse,
    ReplaceClock,
    ReplaceClockHint,
    ReplaceClockUnsupported,
    ResetPosition,
    Notifications,
    Remind,
    AtStart,
    MinBefore,
    TestNotification,
    TestNotificationBody,
    Meetings,
    JitsiServers,
    JitsiServersHint,
    MeetingHosts,
    MeetingHostsHint,
    OpenAppFolder,
    NewEvent,
    NewEventAt,
    ViewMode,
    ViewMonth,
    ViewWeek,
    ViewDay,
    Previous,
    Next,
    RemoveAccountAsk,
    Repeat,
    RepeatNone,
    RepeatDaily,
    RepeatWeekdays,
    RepeatWeekly,
    RepeatMonthly,
    RepeatYearly,
    RepeatKeep,
    EditRecurringAsk,
    DeleteRecurringAsk,
    OnlyThisEvent,
    AllEvents,
    Reminder,
    ReminderNone,
    HoursBefore,
    DaysBefore,
    WeeksBefore,
    CalendarAlarms,
    AllDayNotice,
    WeekNumbers,
    CalendarColor,
    ProviderColor,
    Backup,
    ExportSettings,
    ImportSettings,
    BackupHint,
    SettingsExported,
    SettingsImported,
    ImportSkipped,
    BackupFailed,
    ProvHolidays,
    ProvHolidaysDesc,
    Country,
    CheckUpdatesAuto,
    CheckNow,
    Checking,
    UpToDate,
    UpdateAvailable,
    Download,
    ReleaseNotes,
    UpdateCheckFailed,
    EventTitle,
    Location,
    Description,
    Calendar,
    Starts,
    Ends,
    Create,
    Saving,
    OnlineMeeting,
    CustomLink,
    NoWritable,
    OpenInBrowser,
    EndBeforeStart,
    EventCreated,
    CopyLink,
    EditEvent,
    Edit,
    Delete,
    ConfirmDelete,
    Save,
    EventUpdated,
    EventDeleted,
    RecurringNoEdit,
    LinkCopied,
}

pub fn tr(lang: Lang, key: T) -> &'static str {
    match lang.locale() {
        Some(l) => (l.tr)(key),
        None => table(key)[lang.idx()],
    }
}

pub fn trf(lang: Lang, key: T, arg: impl Display) -> String {
    tr(lang, key).replacen("{}", &arg.to_string(), 1)
}

#[rustfmt::skip]
fn table(key: T) -> [&'static str; 9] {
    use T::*;
    match key {
        Today => ["Today", "Heute", "Dzisiaj", "Aujourd'hui", "Hoy", "Сегодня", "Сьогодні", "Сёння", "今天"],
        Tomorrow => ["Tomorrow", "Morgen", "Jutro", "Demain", "Mañana", "Завтра", "Завтра", "Заўтра", "明天"],
        AllDay => ["All day", "Ganztägig", "Cały dzień", "Journée", "Todo el día", "Весь день", "Увесь день", "Увесь дзень", "全天"],
        NoEvents => ["No events", "Keine Termine", "Brak wydarzeń", "Aucun événement", "Sin eventos", "Нет событий", "Немає подій", "Няма падзей", "无日程"],
        NoEventsAhead => [
            "No events in the next {} days",
            "Keine Termine in den nächsten {} Tagen",
            "Brak wydarzeń w ciągu najbliższych {} dni",
            "Aucun événement dans les {} prochains jours",
            "Sin eventos en los próximos {} días",
            "Нет событий на ближайшие дни: {}",
            "Немає подій на найближчі дні: {}",
            "Няма падзей на бліжэйшыя дні: {}",
            "未来 {} 天内无日程",
        ],
        NoTitle => ["(No title)", "(Kein Titel)", "(Bez tytułu)", "(Sans titre)", "(Sin título)", "(Без названия)", "(Без назви)", "(Без назвы)", "（无标题）"],
        Now => ["Now", "Jetzt", "Teraz", "En cours", "Ahora", "Сейчас", "Зараз", "Зараз", "进行中"],
        InMinutes => ["in {} min", "in {} Min.", "za {} min", "dans {} min", "en {} min", "через {} мин", "за {} хв", "праз {} хв", "{} 分钟后"],
        Join => ["Join", "Beitreten", "Dołącz", "Rejoindre", "Unirse", "Войти", "Увійти", "Увайсці", "加入"],
        Welcome => [
            "Connect a calendar to see your schedule here.",
            "Verbinde einen Kalender, um deine Termine hier zu sehen.",
            "Połącz kalendarz, aby zobaczyć tutaj swój plan.",
            "Connectez un calendrier pour voir votre agenda ici.",
            "Conecta un calendario para ver tu agenda aquí.",
            "Подключите календарь, чтобы видеть здесь своё расписание.",
            "Підключіть календар, щоб бачити тут свій розклад.",
            "Падключыце каляндар, каб бачыць тут свой расклад.",
            "连接日历即可在此查看您的日程。",
        ],
        AddAccount => ["Add account", "Konto hinzufügen", "Dodaj konto", "Ajouter un compte", "Añadir cuenta", "Добавить аккаунт", "Додати обліковий запис", "Дадаць уліковы запіс", "添加账户"],
        Settings => ["Settings", "Einstellungen", "Ustawienia", "Paramètres", "Configuración", "Настройки", "Налаштування", "Налады", "设置"],
        Back => ["Back", "Zurück", "Wstecz", "Retour", "Atrás", "Назад", "Назад", "Назад", "返回"],
        Refresh => ["Refresh", "Aktualisieren", "Odśwież", "Actualiser", "Actualizar", "Обновить", "Оновити", "Абнавіць", "刷新"],
        Offline => ["No connection · data from {}", "Keine Verbindung · Daten von {}", "Brak połączenia · dane z {}", "Pas de connexion · données de {}", "Sin conexión · datos de {}", "Нет сети · данные от {}", "Немає мережі · дані від {}", "Няма сеткі · даныя ад {}", "无网络连接 · 数据更新于 {}"],
        Syncing => ["Syncing…", "Synchronisiere…", "Synchronizacja…", "Synchronisation…", "Sincronizando…", "Синхронизация…", "Синхронізація…", "Сінхранізацыя…", "正在同步…"],
        Updated => ["Updated {}", "Aktualisiert {}", "Zaktualizowano {}", "Mis à jour à {}", "Actualizado {}", "Обновлено в {}", "Оновлено о {}", "Абноўлена ў {}", "更新于 {}"],
        NotSynced => ["Not synced yet", "Noch nicht synchronisiert", "Jeszcze nie zsynchronizowano", "Pas encore synchronisé", "Aún no sincronizado", "Ещё не синхронизировано", "Ще не синхронізовано", "Яшчэ не сінхранізавана", "尚未同步"],
        Pin => ["Keep on top", "Im Vordergrund halten", "Zawsze na wierzchu", "Toujours au premier plan", "Siempre visible", "Поверх всех окон", "Поверх усіх вікон", "Па-над усімі вокнамі", "置顶"],
        Hide => ["Hide", "Ausblenden", "Ukryj", "Masquer", "Ocultar", "Скрыть", "Сховати", "Схаваць", "隐藏"],
        ShowHide => ["Show / hide", "Ein-/ausblenden", "Pokaż / ukryj", "Afficher / masquer", "Mostrar / ocultar", "Показать / скрыть", "Показати / сховати", "Паказаць / схаваць", "显示/隐藏"],
        Quit => ["Quit", "Beenden", "Zakończ", "Quitter", "Salir", "Выход", "Вихід", "Выхад", "退出"],
        Accounts => ["Accounts", "Konten", "Konta", "Comptes", "Cuentas", "Аккаунты", "Облікові записи", "Уліковыя запісы", "账户"],
        General => ["General", "Allgemein", "Ogólne", "Général", "General", "Общие", "Загальні", "Агульныя", "常规"],
        Language => ["Language", "Sprache", "Język", "Langue", "Idioma", "Язык", "Мова", "Мова", "语言"],
        SystemDefault => ["System default", "Systemstandard", "Domyślne systemu", "Par défaut du système", "Predeterminado del sistema", "Как в системе", "Як у системі", "Як у сістэме", "跟随系统"],
        Theme => ["Theme", "Design", "Motyw", "Thème", "Tema", "Тема", "Тема", "Тэма", "主题"],
        Dark => ["Dark", "Dunkel", "Ciemny", "Sombre", "Oscuro", "Тёмная", "Темна", "Цёмная", "深色"],
        Light => ["Light", "Hell", "Jasny", "Clair", "Claro", "Светлая", "Світла", "Светлая", "浅色"],
        WeekStart => ["First day of week", "Erster Wochentag", "Pierwszy dzień tygodnia", "Premier jour de la semaine", "Primer día de la semana", "Первый день недели", "Перший день тижня", "Першы дзень тыдня", "每周第一天"],
        TimeFormat => ["Time format", "Zeitformat", "Format czasu", "Format de l'heure", "Formato de hora", "Формат времени", "Формат часу", "Фармат часу", "时间格式"],
        H24 => ["24-hour", "24 Stunden", "24-godzinny", "24 heures", "24 horas", "24-часовой", "24-годинний", "24-гадзінны", "24 小时制"],
        H12 => ["12-hour", "12 Stunden", "12-godzinny", "12 heures", "12 horas", "12-часовой", "12-годинний", "12-гадзінны", "12 小时制"],
        DaysToShow => ["Days in agenda", "Tage in der Agenda", "Dni w agendzie", "Jours dans l'agenda", "Días en la agenda", "Дней в списке", "Днів у списку", "Дзён у спісе", "日程显示天数"],
        SyncEvery => ["Sync every", "Synchronisieren alle", "Synchronizuj co", "Synchroniser toutes les", "Sincronizar cada", "Синхронизация каждые", "Синхронізація кожні", "Сінхранізацыя кожныя", "同步间隔"],
        Minutes => [" min", " Min.", " min", " min", " min", " мин", " хв", " хв", " 分钟"],
        StartWithWindows => ["Start with Windows", "Mit Windows starten", "Uruchamiaj z systemem Windows", "Lancer au démarrage de Windows", "Iniciar con Windows", "Запускать вместе с Windows", "Запускати разом із Windows", "Запускаць разам з Windows", "开机自启动"],
        ShowInTaskbar => [
            "Show in taskbar (after restart)",
            "In Taskleiste anzeigen (nach Neustart)",
            "Pokaż na pasku zadań (po restarcie)",
            "Afficher dans la barre des tâches (après redémarrage)",
            "Mostrar en la barra de tareas (tras reiniciar)",
            "Показывать на панели задач (после перезапуска)",
            "Показувати на панелі завдань (після перезапуску)",
            "Паказваць на панэлі задач (пасля перазапуску)",
            "在任务栏显示（重启后生效）",
        ],
        Remove => ["Remove", "Entfernen", "Usuń", "Supprimer", "Eliminar", "Удалить", "Видалити", "Выдаліць", "移除"],
        Connect => ["Connect", "Verbinden", "Połącz", "Connecter", "Conectar", "Подключить", "Підключити", "Падключыць", "连接"],
        SignIn => ["Sign in with browser", "Im Browser anmelden", "Zaloguj się w przeglądarce", "Se connecter via le navigateur", "Iniciar sesión en el navegador", "Войти через браузер", "Увійти через браузер", "Увайсці праз браўзер", "在浏览器中登录"],
        Cancel => ["Cancel", "Abbrechen", "Anuluj", "Annuler", "Cancelar", "Отмена", "Скасувати", "Скасаваць", "取消"],
        WaitingBrowser => [
            "Finish signing in in your browser…",
            "Schließe die Anmeldung im Browser ab…",
            "Dokończ logowanie w przeglądarce…",
            "Terminez la connexion dans votre navigateur…",
            "Completa el inicio de sesión en el navegador…",
            "Завершите вход в браузере…",
            "Завершіть вхід у браузері…",
            "Завяршыце ўваход у браўзеры…",
            "请在浏览器中完成登录…",
        ],
        Connecting => ["Connecting…", "Verbinde…", "Łączenie…", "Connexion…", "Conectando…", "Подключение…", "Підключення…", "Падключэнне…", "正在连接…"],
        ServerUrl => ["Server URL", "Server-URL", "Adres serwera", "URL du serveur", "URL del servidor", "Адрес сервера", "Адреса сервера", "Адрас сервера", "服务器地址"],
        Username => ["Username", "Benutzername", "Nazwa użytkownika", "Nom d'utilisateur", "Usuario", "Имя пользователя", "Ім'я користувача", "Імя карыстальніка", "用户名"],
        Password => ["Password", "Passwort", "Hasło", "Mot de passe", "Contraseña", "Пароль", "Пароль", "Пароль", "密码"],
        AppleId => ["Apple ID (email)", "Apple-ID (E-Mail)", "Apple ID (e-mail)", "Identifiant Apple (e-mail)", "ID de Apple (correo)", "Apple ID (эл. почта)", "Apple ID (ел. пошта)", "Apple ID (эл. пошта)", "Apple ID（邮箱）"],
        AppPassword => ["App-specific password", "App-spezifisches Passwort", "Hasło do aplikacji", "Mot de passe pour app", "Contraseña de app", "Пароль приложения", "Пароль застосунку", "Пароль праграмы", "App 专用密码"],
        ICloudHint => [
            "Create an app-specific password at account.apple.com → Sign-In and Security.",
            "Erstelle ein app-spezifisches Passwort unter account.apple.com → Anmeldung und Sicherheit.",
            "Utwórz hasło do aplikacji na account.apple.com → Logowanie i bezpieczeństwo.",
            "Créez un mot de passe pour app sur account.apple.com → Connexion et sécurité.",
            "Crea una contraseña de app en account.apple.com → Inicio de sesión y seguridad.",
            "Создайте пароль приложения на account.apple.com → «Вход и безопасность».",
            "Створіть пароль застосунку на account.apple.com → «Вхід і безпека».",
            "Стварыце пароль праграмы на account.apple.com → «Уваход і бяспека».",
            "请在 account.apple.com 的「登录与安全」中创建 App 专用密码。",
        ],
        CalDavHint => [
            "Works with Nextcloud, Fastmail, Yahoo, mailbox.org, Zoho, Radicale, Baïkal and any other CalDAV server. Use an app password where the provider offers one.",
            "Funktioniert mit Nextcloud, Fastmail, Yahoo, mailbox.org, Zoho, Radicale, Baïkal und jedem anderen CalDAV-Server. Nutze ein App-Passwort, falls verfügbar.",
            "Działa z Nextcloud, Fastmail, Yahoo, mailbox.org, Zoho, Radicale, Baïkal i każdym innym serwerem CalDAV. Użyj hasła aplikacji, jeśli dostawca je oferuje.",
            "Fonctionne avec Nextcloud, Fastmail, Yahoo, mailbox.org, Zoho, Radicale, Baïkal et tout autre serveur CalDAV. Utilisez un mot de passe d'application si possible.",
            "Funciona con Nextcloud, Fastmail, Yahoo, mailbox.org, Zoho, Radicale, Baïkal y cualquier otro servidor CalDAV. Usa una contraseña de aplicación si está disponible.",
            "Работает с Nextcloud, Fastmail, Yahoo, mailbox.org, Zoho, Radicale, Baïkal и любым другим CalDAV-сервером. Используйте пароль приложения, если он есть.",
            "Працює з Nextcloud, Fastmail, Yahoo, mailbox.org, Zoho, Radicale, Baïkal та будь-яким іншим CalDAV-сервером. Використовуйте пароль застосунку, якщо він є.",
            "Працуе з Nextcloud, Fastmail, Yahoo, mailbox.org, Zoho, Radicale, Baïkal і любым іншым CalDAV-серверам. Выкарыстоўвайце пароль праграмы, калі ён ёсць.",
            "支持 Nextcloud、Fastmail、Yahoo、mailbox.org、Zoho、Radicale、Baïkal 及其他任何 CalDAV 服务器。如服务商提供应用专用密码，请使用它。",
        ],
        IcsUrl => [
            "Calendar address (https://, webcal:// or a file path)",
            "Kalenderadresse (https://, webcal:// oder Dateipfad)",
            "Adres kalendarza (https://, webcal:// lub ścieżka pliku)",
            "Adresse du calendrier (https://, webcal:// ou chemin de fichier)",
            "Dirección del calendario (https://, webcal:// o ruta de archivo)",
            "Адрес календаря (https://, webcal:// или путь к файлу)",
            "Адреса календаря (https://, webcal:// або шлях до файлу)",
            "Адрас календара (https://, webcal:// або шлях да файла)",
            "日历地址（https://、webcal:// 或文件路径）",
        ],
        DisplayName => ["Name (optional)", "Name (optional)", "Nazwa (opcjonalnie)", "Nom (facultatif)", "Nombre (opcional)", "Название (необязательно)", "Назва (необов'язково)", "Назва (неабавязкова)", "名称（可选）"],
        Preset => ["Provider", "Anbieter", "Dostawca", "Fournisseur", "Proveedor", "Провайдер", "Провайдер", "Правайдар", "服务商"],
        Custom => ["Custom", "Benutzerdefiniert", "Własny", "Personnalisé", "Personalizado", "Другой", "Інший", "Іншы", "自定义"],
        ProvGoogleDesc => ["Gmail and Google Workspace", "Gmail und Google Workspace", "Gmail i Google Workspace", "Gmail et Google Workspace", "Gmail y Google Workspace", "Gmail и Google Workspace", "Gmail і Google Workspace", "Gmail і Google Workspace", "Gmail 和 Google Workspace"],
        ProvMicrosoftDesc => [
            "Outlook.com, Hotmail, Microsoft 365 work or school",
            "Outlook.com, Hotmail, Microsoft 365 (Arbeit oder Schule)",
            "Outlook.com, Hotmail, Microsoft 365 (praca lub szkoła)",
            "Outlook.com, Hotmail, Microsoft 365 professionnel ou scolaire",
            "Outlook.com, Hotmail, Microsoft 365 trabajo o escuela",
            "Outlook.com, Hotmail, Microsoft 365 (рабочий или учебный)",
            "Outlook.com, Hotmail, Microsoft 365 (робочий або навчальний)",
            "Outlook.com, Hotmail, Microsoft 365 (працоўны або навучальны)",
            "Outlook.com、Hotmail、Microsoft 365 工作或学校账户",
        ],
        ProvICloudDesc => ["Apple Calendar", "Apple Kalender", "Kalendarz Apple", "Calendrier Apple", "Calendario de Apple", "Календарь Apple", "Календар Apple", "Каляндар Apple", "Apple 日历"],
        ProvCalDavDesc => ["Nextcloud, Fastmail, Yahoo, mailbox.org…", "Nextcloud, Fastmail, Yahoo, mailbox.org…", "Nextcloud, Fastmail, Yahoo, mailbox.org…", "Nextcloud, Fastmail, Yahoo, mailbox.org…", "Nextcloud, Fastmail, Yahoo, mailbox.org…", "Nextcloud, Fastmail, Yahoo, mailbox.org…", "Nextcloud, Fastmail, Yahoo, mailbox.org…", "Nextcloud, Fastmail, Yahoo, mailbox.org…", "Nextcloud、Fastmail、Yahoo、mailbox.org…"],
        ProvIcs => ["Internet calendar (ICS)", "Internetkalender (ICS)", "Kalendarz internetowy (ICS)", "Calendrier Internet (ICS)", "Calendario de Internet (ICS)", "Интернет-календарь (ICS)", "Інтернет-календар (ICS)", "Інтэрнэт-каляндар (ICS)", "网络日历（ICS）"],
        ProvIcsDesc => [
            "Subscribe to a .ics or webcal link",
            "Einen .ics- oder webcal-Link abonnieren",
            "Subskrybuj link .ics lub webcal",
            "S'abonner à un lien .ics ou webcal",
            "Suscribirse a un enlace .ics o webcal",
            "Подписка на ссылку .ics или webcal",
            "Підписка на посилання .ics або webcal",
            "Падпіска на спасылку .ics або webcal",
            "订阅 .ics 或 webcal 链接",
        ],
        DevCreds => ["Developer credentials (OAuth)", "Entwickler-Zugangsdaten (OAuth)", "Dane deweloperskie (OAuth)", "Identifiants développeur (OAuth)", "Credenciales de desarrollador (OAuth)", "Учётные данные разработчика (OAuth)", "Облікові дані розробника (OAuth)", "Уліковыя даныя распрацоўшчыка (OAuth)", "开发者凭据（OAuth）"],
        DevCredsHint => [
            "Google and Microsoft sign-in needs your own free OAuth client ID. README.pdf explains step by step how to get one.",
            "Die Anmeldung bei Google und Microsoft benötigt eine eigene, kostenlose OAuth-Client-ID. README.pdf erklärt Schritt für Schritt, wie du sie bekommst.",
            "Logowanie do Google i Microsoft wymaga własnego, darmowego identyfikatora klienta OAuth. README.pdf krok po kroku wyjaśnia, jak go uzyskać.",
            "La connexion Google et Microsoft nécessite votre propre ID client OAuth (gratuit). README.pdf explique pas à pas comment l'obtenir.",
            "El inicio de sesión de Google y Microsoft necesita tu propio ID de cliente OAuth (gratis). README.pdf explica paso a paso cómo obtenerlo.",
            "Для входа через Google и Microsoft нужен свой бесплатный OAuth client ID. В README.pdf по шагам описано, как его получить.",
            "Для входу через Google і Microsoft потрібен власний безкоштовний OAuth client ID. У README.pdf покроково описано, як його отримати.",
            "Для ўваходу праз Google і Microsoft патрэбны свой бясплатны OAuth client ID. У README.pdf па кроках апісана, як яго атрымаць.",
            "Google 和 Microsoft 登录需要你自己的免费 OAuth 客户端 ID。README.pdf 逐步说明了获取方法。",
        ],
        DevGuide => ["Setup guide (English)", "Einrichtungsanleitung (Englisch)", "Instrukcja konfiguracji (po angielsku)", "Guide de configuration (en anglais)", "Guía de configuración (en inglés)", "Инструкция по настройке (на английском)", "Інструкція з налаштування (англійською)", "Інструкцыя па наладзе (па-англійску)", "设置指南（英文）"],
        ClientId => ["Client ID", "Client-ID", "Identyfikator klienta", "ID client", "ID de cliente", "ID клиента", "ID клієнта", "ID кліента", "客户端 ID"],
        ClientSecret => ["Client secret", "Client-Geheimnis", "Klucz tajny klienta", "Secret client", "Secreto de cliente", "Секрет клиента", "Секрет клієнта", "Сакрэт кліента", "客户端密钥"],
        SignedInPage => [
            "Signed in. You can close this tab and return to Calendar Widget.",
            "Angemeldet. Du kannst diesen Tab schließen und zu Calendar Widget zurückkehren.",
            "Zalogowano. Możesz zamknąć tę kartę i wrócić do Calendar Widget.",
            "Connecté. Vous pouvez fermer cet onglet et revenir à Calendar Widget.",
            "Sesión iniciada. Puedes cerrar esta pestaña y volver a Calendar Widget.",
            "Вход выполнен. Можно закрыть вкладку и вернуться в Calendar Widget.",
            "Вхід виконано. Можна закрити вкладку й повернутися до Calendar Widget.",
            "Уваход выкананы. Можна закрыць укладку і вярнуцца ў Calendar Widget.",
            "登录成功。您可以关闭此标签页并返回 Calendar Widget。",
        ],
        About => ["About", "Über", "O programie", "À propos", "Acerca de", "О программе", "Про програму", "Пра праграму", "关于"],
        AboutText => [
            "Fast, lightweight calendar widget. Your sign-in data stays on this PC, encrypted with Windows DPAPI.",
            "Schnelles, schlankes Kalender-Widget. Deine Anmeldedaten bleiben auf diesem PC, verschlüsselt mit Windows DPAPI.",
            "Szybki, lekki widżet kalendarza. Dane logowania pozostają na tym komputerze, zaszyfrowane przez Windows DPAPI.",
            "Widget de calendrier rapide et léger. Vos identifiants restent sur ce PC, chiffrés avec Windows DPAPI.",
            "Widget de calendario rápido y ligero. Tus credenciales se quedan en este PC, cifradas con Windows DPAPI.",
            "Быстрый и лёгкий виджет календаря. Данные входа хранятся на этом ПК и зашифрованы Windows DPAPI.",
            "Швидкий і легкий віджет календаря. Дані входу зберігаються на цьому ПК і зашифровані Windows DPAPI.",
            "Хуткі і лёгкі віджэт календара. Даныя ўваходу захоўваюцца на гэтым ПК і зашыфраваныя Windows DPAPI.",
            "快速、轻量的日历小组件。登录数据仅保存在本机，并使用 Windows DPAPI 加密。",
        ],
        GoToToday => ["Go to today", "Zu heute", "Przejdź do dzisiaj", "Aller à aujourd'hui", "Ir a hoy", "К сегодняшнему дню", "До сьогодні", "Да сённяшняга дня", "回到今天"],
        PrevMonth => ["Previous month", "Vorheriger Monat", "Poprzedni miesiąc", "Mois précédent", "Mes anterior", "Предыдущий месяц", "Попередній місяць", "Папярэдні месяц", "上个月"],
        NextMonth => ["Next month", "Nächster Monat", "Następny miesiąc", "Mois suivant", "Mes siguiente", "Следующий месяц", "Наступний місяць", "Наступны месяц", "下个月"],
        SyncErrors => ["Some accounts failed to sync", "Einige Konten konnten nicht synchronisiert werden", "Nie udało się zsynchronizować niektórych kont", "Certains comptes n'ont pas pu être synchronisés", "Algunas cuentas no se pudieron sincronizar", "Не удалось синхронизировать некоторые аккаунты", "Не вдалося синхронізувати деякі облікові записи", "Не атрымалася сінхранізаваць некаторыя ўліковыя запісы", "部分账户同步失败"],
        Calendars => ["Calendars", "Kalender", "Kalendarze", "Calendriers", "Calendarios", "Календари", "Календарі", "Календары", "日历"],
        ChooseProvider => ["Choose a calendar service", "Kalenderdienst auswählen", "Wybierz usługę kalendarza", "Choisissez un service de calendrier", "Elige un servicio de calendario", "Выберите сервис календаря", "Оберіть сервіс календаря", "Абярыце сэрвіс календара", "选择日历服务"],
        Appearance => ["Appearance", "Darstellung", "Wygląd", "Apparence", "Apariencia", "Оформление", "Оформлення", "Афармленне", "外观"],
        AccentColor => ["Accent color", "Akzentfarbe", "Kolor akcentu", "Couleur d'accentuation", "Color de acento", "Цвет акцента", "Колір акценту", "Колер акцэнту", "强调色"],
        Clock => ["Clock in header", "Uhr in der Kopfzeile", "Zegar w nagłówku", "Horloge dans l'en-tête", "Reloj en el encabezado", "Часы в заголовке", "Годинник у заголовку", "Гадзіннік у загалоўку", "标题栏时钟"],
        Off => ["Off", "Aus", "Wyłączone", "Désactivé", "Desactivado", "Выкл.", "Вимк.", "Выкл.", "关闭"],
        ClockMinutes => ["Hours and minutes", "Stunden und Minuten", "Godziny i minuty", "Heures et minutes", "Horas y minutos", "Часы и минуты", "Години й хвилини", "Гадзіны і хвіліны", "时和分"],
        ClockSeconds => ["With seconds", "Mit Sekunden", "Z sekundami", "Avec les secondes", "Con segundos", "С секундами", "Із секундами", "З секундамі", "显示秒"],
        Behavior => ["Behavior", "Verhalten", "Zachowanie", "Comportement", "Comportamiento", "Поведение", "Поведінка", "Паводзіны", "行为"],
        CloseToTray => ["Hide to tray when closed", "Beim Schließen in den Infobereich", "Ukrywaj w zasobniku po zamknięciu", "Masquer dans la zone de notification à la fermeture", "Ocultar en la bandeja al cerrar", "Сворачивать в трей при закрытии", "Ховати в трей під час закриття", "Хаваць у трэй пры закрыцці", "关闭时隐藏到托盘"],
        StartHidden => ["Start hidden in tray", "Versteckt im Infobereich starten", "Uruchamiaj ukryty w zasobniku", "Démarrer masqué dans la zone de notification", "Iniciar oculto en la bandeja", "Запускать скрытым в трее", "Запускати прихованим у треї", "Запускаць схаваным у трэі", "启动时隐藏在托盘"],
        Hotkey => ["Show / hide shortcut", "Tastenkürzel ein-/ausblenden", "Skrót pokaż / ukryj", "Raccourci afficher / masquer", "Atajo mostrar / ocultar", "Горячая клавиша показать / скрыть", "Гаряча клавіша показати / сховати", "Гарачая клавіша паказаць / схаваць", "显示/隐藏快捷键"],
        PressKeys => ["Press keys…", "Tasten drücken…", "Naciśnij klawisze…", "Appuyez sur les touches…", "Pulsa las teclas…", "Нажмите клавиши…", "Натисніть клавіші…", "Націсніце клавішы…", "请按下按键…"],
        Change => ["Change", "Ändern", "Zmień", "Modifier", "Cambiar", "Изменить", "Змінити", "Змяніць", "更改"],
        NoneValue => ["None", "Keine", "Brak", "Aucun", "Ninguno", "Нет", "Немає", "Няма", "无"],
        HotkeyInUse => ["This shortcut is taken by another app", "Dieses Kürzel wird von einer anderen App verwendet", "Ten skrót jest zajęty przez inną aplikację", "Ce raccourci est utilisé par une autre application", "Otra aplicación ya usa este atajo", "Это сочетание занято другой программой", "Цю комбінацію вже зайняла інша програма", "Гэтае спалучэнне занятае іншай праграмай", "该快捷键已被其他程序占用"],
        ReplaceClock => ["Open on taskbar clock click", "Bei Klick auf die Taskleistenuhr öffnen", "Otwieraj po kliknięciu zegara na pasku zadań", "Ouvrir en cliquant sur l'horloge de la barre des tâches", "Abrir al hacer clic en el reloj de la barra de tareas", "Открывать по клику на часы в панели задач", "Відкривати кліком на годинник на панелі завдань", "Адкрываць па кліку на гадзіннік на панэлі задач", "点击任务栏时钟时打开"],
        ReplaceClockHint => [
            "Shows this widget instead of the Windows calendar flyout.",
            "Zeigt dieses Widget statt des Windows-Kalenders.",
            "Pokazuje ten widżet zamiast kalendarza Windows.",
            "Affiche ce widget à la place du calendrier Windows.",
            "Muestra este widget en lugar del calendario de Windows.",
            "Показывает этот виджет вместо календаря Windows.",
            "Показує цей віджет замість календаря Windows.",
            "Паказвае гэты віджэт замест календара Windows.",
            "用此小组件代替 Windows 日历弹窗。",
        ],
        ReplaceClockUnsupported => [
            "Not available: this taskbar has no classic clock control.",
            "Nicht verfügbar: Diese Taskleiste hat keine klassische Uhr.",
            "Niedostępne: ten pasek zadań nie ma klasycznego zegara.",
            "Indisponible : cette barre des tâches n'a pas d'horloge classique.",
            "No disponible: esta barra de tareas no tiene un reloj clásico.",
            "Недоступно: в этой панели задач нет классических часов.",
            "Недоступно: на цій панелі завдань немає класичного годинника.",
            "Недаступна: на гэтай панэлі задач няма класічнага гадзінніка.",
            "不可用：此任务栏没有经典时钟控件。",
        ],
        ResetPosition => ["Reset window position", "Fensterposition zurücksetzen", "Przywróć pozycję okna", "Réinitialiser la position de la fenêtre", "Restablecer la posición de la ventana", "Сбросить положение окна", "Скинути положення вікна", "Скінуць становішча акна", "重置窗口位置"],
        Notifications => ["Notifications", "Benachrichtigungen", "Powiadomienia", "Notifications", "Notificaciones", "Уведомления", "Сповіщення", "Апавяшчэнні", "通知"],
        Remind => ["Remind me", "Erinnern", "Przypomnij", "Me rappeler", "Recordarme", "Напоминать", "Нагадувати", "Нагадваць", "提醒"],
        AtStart => ["At start time", "Zum Beginn", "W chwili rozpoczęcia", "À l'heure de début", "A la hora de inicio", "В момент начала", "У момент початку", "У момант пачатку", "开始时"],
        MinBefore => ["{} min before", "{} Min. vorher", "{} min wcześniej", "{} min avant", "{} min antes", "За {} мин", "За {} хв", "За {} хв", "提前 {} 分钟"],
        TestNotification => ["Send test notification", "Testbenachrichtigung senden", "Wyślij powiadomienie testowe", "Envoyer une notification de test", "Enviar notificación de prueba", "Отправить тестовое уведомление", "Надіслати тестове сповіщення", "Адправіць тэставае апавяшчэнне", "发送测试通知"],
        TestNotificationBody => ["Reminders will look like this.", "So sehen Erinnerungen aus.", "Tak będą wyglądać przypomnienia.", "Les rappels ressembleront à ceci.", "Así se verán los recordatorios.", "Так будут выглядеть напоминания.", "Так виглядатимуть нагадування.", "Так будуць выглядаць напаміны.", "提醒将如此显示。"],
        Meetings => ["Online meetings", "Online-Besprechungen", "Spotkania online", "Réunions en ligne", "Reuniones en línea", "Онлайн-встречи", "Онлайн-зустрічі", "Анлайн-сустрэчы", "在线会议"],
        JitsiServers => ["Jitsi Meet servers", "Jitsi-Meet-Server", "Serwery Jitsi Meet", "Serveurs Jitsi Meet", "Servidores de Jitsi Meet", "Серверы Jitsi Meet", "Сервери Jitsi Meet", "Серверы Jitsi Meet", "Jitsi Meet 服务器"],
        JitsiServersHint => [
            "Your own Jitsi servers, separated by commas. Each appears as a meeting option for new events; empty means meet.jit.si.",
            "Eigene Jitsi-Server, durch Kommas getrennt. Jeder erscheint als Besprechungsoption für neue Termine; leer bedeutet meet.jit.si.",
            "Własne serwery Jitsi rozdzielone przecinkami. Każdy pojawia się jako opcja spotkania dla nowych wydarzeń; puste oznacza meet.jit.si.",
            "Vos serveurs Jitsi, séparés par des virgules. Chacun apparaît comme option de réunion pour les nouveaux événements ; vide signifie meet.jit.si.",
            "Tus servidores de Jitsi separados por comas. Cada uno aparece como opción de reunión para nuevos eventos; vacío significa meet.jit.si.",
            "Свои серверы Jitsi через запятую. Каждый появится как вариант встречи в новых событиях; если пусто — meet.jit.si.",
            "Власні сервери Jitsi через кому. Кожен з'явиться як варіант зустрічі в нових подіях; якщо порожньо — meet.jit.si.",
            "Свае серверы Jitsi праз коску. Кожны з'явіцца як варыянт сустрэчы ў новых падзеях; калі пуста — meet.jit.si.",
            "你自己的 Jitsi 服务器，用逗号分隔。每个都会作为新日程的会议选项出现；留空则为 meet.jit.si。",
        ],
        MeetingHosts => ["Meeting services", "Besprechungsdienste", "Usługi spotkań", "Services de réunion", "Servicios de reuniones", "Сервисы встреч", "Сервіси зустрічей", "Сэрвісы сустрэч", "会议服务"],
        MeetingHostsHint => [
            "Domains separated by commas (BigBlueButton, Nextcloud Talk, a company Zoom…). Links to them get a Join button. Zoom, Teams, Google Meet, Webex and Jitsi servers are recognised already.",
            "Domains durch Kommas getrennt (BigBlueButton, Nextcloud Talk, Firmen-Zoom …). Links dorthin erhalten eine Beitreten-Schaltfläche. Zoom, Teams, Google Meet, Webex und Jitsi-Server werden bereits erkannt.",
            "Domeny rozdzielone przecinkami (BigBlueButton, Nextcloud Talk, firmowy Zoom…). Linki do nich dostają przycisk Dołącz. Zoom, Teams, Google Meet, Webex i serwery Jitsi są rozpoznawane domyślnie.",
            "Domaines séparés par des virgules (BigBlueButton, Nextcloud Talk, Zoom d'entreprise…). Leurs liens ont un bouton Rejoindre. Zoom, Teams, Google Meet, Webex et les serveurs Jitsi sont déjà reconnus.",
            "Dominios separados por comas (BigBlueButton, Nextcloud Talk, Zoom de empresa…). Sus enlaces tienen botón Unirse. Zoom, Teams, Google Meet, Webex y los servidores de Jitsi ya se reconocen.",
            "Домены через запятую (BigBlueButton, Nextcloud Talk, корпоративный Zoom…). Ссылки на них получают кнопку «Войти». Zoom, Teams, Google Meet, Webex и серверы Jitsi распознаются и так.",
            "Домени через кому (BigBlueButton, Nextcloud Talk, корпоративний Zoom…). Посилання на них отримують кнопку «Увійти». Zoom, Teams, Google Meet, Webex і сервери Jitsi розпізнаються й так.",
            "Дамены праз коску (BigBlueButton, Nextcloud Talk, карпаратыўны Zoom…). Спасылкі на іх атрымліваюць кнопку «Увайсці». Zoom, Teams, Google Meet, Webex і серверы Jitsi распазнаюцца і так.",
            "用逗号分隔的域名（BigBlueButton、Nextcloud Talk、公司 Zoom 等）。指向它们的链接会显示“加入”按钮。Zoom、Teams、Google Meet、Webex 和 Jitsi 服务器已默认识别。",
        ],
        OpenAppFolder => ["Open app folder", "App-Ordner öffnen", "Otwórz folder aplikacji", "Ouvrir le dossier de l'application", "Abrir carpeta de la aplicación", "Открыть папку приложения", "Відкрити теку застосунку", "Адкрыць тэчку праграмы", "打开应用文件夹"],
        NewEventAt => ["New event at {}", "Neuer Termin um {}", "Nowe wydarzenie o {}", "Nouvel événement à {}", "Nuevo evento a las {}", "Новое событие в {}", "Нова подія о {}", "Новая падзея а {}", "在 {} 新建日程"],
        ViewMode => ["View", "Ansicht", "Widok", "Affichage", "Vista", "Вид", "Вигляд", "Выгляд", "视图"],
        ViewMonth => ["Month", "Monat", "Miesiąc", "Mois", "Mes", "Месяц", "Місяць", "Месяц", "月"],
        ViewWeek => ["Week", "Woche", "Tydzień", "Semaine", "Semana", "Неделя", "Тиждень", "Тыдзень", "周"],
        ViewDay => ["Day", "Tag", "Dzień", "Jour", "Día", "День", "День", "Дзень", "日"],
        Previous => ["Previous", "Zurück", "Wstecz", "Précédent", "Anterior", "Назад", "Назад", "Назад", "上一个"],
        WeekNumbers => ["Show week numbers", "Kalenderwochen anzeigen", "Pokazuj numery tygodni", "Afficher les numéros de semaine", "Mostrar números de semana", "Показывать номера недель", "Показувати номери тижнів", "Паказваць нумары тыдняў", "显示周数"],
        CalendarColor => ["Calendar color", "Kalenderfarbe", "Kolor kalendarza", "Couleur du calendrier", "Color del calendario", "Цвет календаря", "Колір календаря", "Колер календара", "日历颜色"],
        ProviderColor => ["Provider's color", "Farbe des Anbieters", "Kolor dostawcy", "Couleur du fournisseur", "Color del proveedor", "Цвет провайдера", "Колір провайдера", "Колер правайдара", "提供方颜色"],
        Backup => ["Backup", "Sicherung", "Kopia zapasowa", "Sauvegarde", "Copia de seguridad", "Резервная копия", "Резервна копія", "Рэзервовая копія", "备份"],
        ExportSettings => ["Export settings…", "Einstellungen exportieren…", "Eksportuj ustawienia…", "Exporter les paramètres…", "Exportar ajustes…", "Экспорт настроек…", "Експорт налаштувань…", "Экспарт налад…", "导出设置…"],
        ImportSettings => ["Import settings…", "Einstellungen importieren…", "Importuj ustawienia…", "Importer les paramètres…", "Importar ajustes…", "Импорт настроек…", "Імпорт налаштувань…", "Імпарт налад…", "导入设置…"],
        BackupHint => ["Passwords and sign-ins are not exported: on another PC, accounts that need them are added again.", "Passwörter und Anmeldungen werden nicht exportiert: Auf einem anderen PC werden solche Konten neu hinzugefügt.", "Hasła i logowania nie są eksportowane: na innym komputerze takie konta trzeba dodać ponownie.", "Les mots de passe et connexions ne sont pas exportés : sur un autre PC, ces comptes sont à rajouter.", "Las contraseñas e inicios de sesión no se exportan: en otro PC esas cuentas se añaden de nuevo.", "Пароли и входы в аккаунты не экспортируются: на другом ПК такие аккаунты нужно добавить заново.", "Паролі та входи в акаунти не експортуються: на іншому ПК такі акаунти треба додати знову.", "Паролі і ўваходы ў акаўнты не экспартуюцца: на іншым ПК такія акаўнты трэба дадаць нанова.", "密码和登录信息不会导出：在另一台电脑上需要重新添加这些账户。"],
        SettingsExported => ["Settings saved to {}", "Einstellungen gespeichert unter {}", "Ustawienia zapisano w {}", "Paramètres enregistrés dans {}", "Ajustes guardados en {}", "Настройки сохранены в {}", "Налаштування збережено в {}", "Налады захаваны ў {}", "设置已保存到 {}"],
        SettingsImported => ["Settings imported", "Einstellungen importiert", "Ustawienia zaimportowane", "Paramètres importés", "Ajustes importados", "Настройки импортированы", "Налаштування імпортовано", "Налады імпартаваны", "设置已导入"],
        ImportSkipped => ["Settings imported. Add these accounts again (they need a password or sign-in): {}", "Einstellungen importiert. Diese Konten bitte neu hinzufügen (Passwort oder Anmeldung nötig): {}", "Ustawienia zaimportowane. Dodaj ponownie te konta (wymagają hasła lub logowania): {}", "Paramètres importés. Rajoutez ces comptes (mot de passe ou connexion requis) : {}", "Ajustes importados. Vuelve a añadir estas cuentas (requieren contraseña o inicio de sesión): {}", "Настройки импортированы. Добавьте заново эти аккаунты (нужен пароль или вход): {}", "Налаштування імпортовано. Додайте знову ці акаунти (потрібен пароль або вхід): {}", "Налады імпартаваны. Дадайце нанова гэтыя акаўнты (патрэбны пароль або ўваход): {}", "设置已导入。请重新添加以下账户（需要密码或登录）：{}"],
        BackupFailed => ["Could not complete: {}", "Fehlgeschlagen: {}", "Nie udało się: {}", "Échec : {}", "No se pudo completar: {}", "Не удалось: {}", "Не вдалося: {}", "Не атрымалася: {}", "操作失败：{}"],
        ProvHolidays => ["Public holidays", "Feiertage", "Święta państwowe", "Jours fériés", "Días festivos", "Праздники", "Свята", "Святы", "法定节假日"],
        ProvHolidaysDesc => ["Official holidays of a country, no sign-in needed", "Gesetzliche Feiertage eines Landes, ohne Anmeldung", "Oficjalne święta danego kraju, bez logowania", "Jours fériés officiels d'un pays, sans connexion", "Festivos oficiales de un país, sin iniciar sesión", "Официальные праздники страны, без входа в аккаунт", "Офіційні свята країни, без входу в акаунт", "Афіцыйныя святы краіны, без уваходу ў акаўнт", "某个国家的官方节假日，无需登录"],
        Country => ["Country", "Land", "Kraj", "Pays", "País", "Страна", "Країна", "Краіна", "国家/地区"],
        CheckUpdatesAuto => ["Check for updates automatically", "Automatisch nach Updates suchen", "Automatycznie sprawdzaj aktualizacje", "Rechercher les mises à jour automatiquement", "Buscar actualizaciones automáticamente", "Проверять обновления автоматически", "Перевіряти оновлення автоматично", "Правяраць абнаўленні аўтаматычна", "自动检查更新"],
        CheckNow => ["Check now", "Jetzt prüfen", "Sprawdź teraz", "Vérifier maintenant", "Comprobar ahora", "Проверить сейчас", "Перевірити зараз", "Праверыць зараз", "立即检查"],
        Checking => ["Checking…", "Wird geprüft…", "Sprawdzanie…", "Vérification…", "Comprobando…", "Проверка…", "Перевірка…", "Праверка…", "正在检查…"],
        UpToDate => ["You have the latest version", "Sie haben die neueste Version", "Masz najnowszą wersję", "Vous avez la dernière version", "Tienes la última versión", "У вас последняя версия", "У вас остання версія", "У вас апошняя версія", "已是最新版本"],
        UpdateAvailable => ["Version {} is available", "Version {} ist verfügbar", "Dostępna jest wersja {}", "La version {} est disponible", "La versión {} está disponible", "Доступна версия {}", "Доступна версія {}", "Даступная версія {}", "有新版本 {} 可用"],
        Download => ["Download", "Herunterladen", "Pobierz", "Télécharger", "Descargar", "Скачать", "Завантажити", "Спампаваць", "下载"],
        ReleaseNotes => ["What's new", "Neuerungen", "Co nowego", "Nouveautés", "Novedades", "Что нового", "Що нового", "Што новага", "更新内容"],
        UpdateCheckFailed => ["Could not check for updates: {}", "Update-Prüfung fehlgeschlagen: {}", "Nie udało się sprawdzić aktualizacji: {}", "Impossible de vérifier les mises à jour : {}", "No se pudo buscar actualizaciones: {}", "Не удалось проверить обновления: {}", "Не вдалося перевірити оновлення: {}", "Не атрымалася праверыць абнаўленні: {}", "无法检查更新：{}"],
        Repeat => ["Repeat", "Wiederholen", "Powtarzaj", "Répéter", "Repetir", "Повтор", "Повтор", "Паўтор", "重复"],
        RepeatNone => ["Does not repeat", "Keine Wiederholung", "Nie powtarza się", "Ne se répète pas", "No se repite", "Не повторять", "Не повторювати", "Не паўтараць", "不重复"],
        RepeatDaily => ["Every day", "Jeden Tag", "Codziennie", "Tous les jours", "Cada día", "Каждый день", "Щодня", "Кожны дзень", "每天"],
        RepeatWeekdays => ["Every weekday (Mon–Fri)", "Jeden Werktag (Mo–Fr)", "W dni robocze (pn–pt)", "Tous les jours ouvrés (lun–ven)", "Cada día laborable (lun–vie)", "По будням (пн–пт)", "У будні (пн–пт)", "Па буднях (пн–пт)", "每个工作日（周一至周五）"],
        RepeatWeekly => ["Every week", "Jede Woche", "Co tydzień", "Toutes les semaines", "Cada semana", "Каждую неделю", "Щотижня", "Кожны тыдзень", "每周"],
        RepeatMonthly => ["Every month", "Jeden Monat", "Co miesiąc", "Tous les mois", "Cada mes", "Каждый месяц", "Щомісяця", "Кожны месяц", "每月"],
        RepeatYearly => ["Every year", "Jedes Jahr", "Co roku", "Tous les ans", "Cada año", "Каждый год", "Щороку", "Кожны год", "每年"],
        RepeatKeep => ["As it is now", "Wie bisher", "Bez zmian", "Comme maintenant", "Como ahora", "Как сейчас", "Як зараз", "Як цяпер", "保持不变"],
        EditRecurringAsk => ["This is a recurring event. What do you want to change?", "Das ist ein Serientermin. Was möchten Sie ändern?", "To wydarzenie cykliczne. Co chcesz zmienić?", "C'est un événement périodique. Que voulez-vous modifier ?", "Es un evento periódico. ¿Qué quieres cambiar?", "Это повторяющееся событие. Что изменить?", "Це повторювана подія. Що змінити?", "Гэта падзея, якая паўтараецца. Што змяніць?", "这是重复日程。要修改哪些？"],
        DeleteRecurringAsk => ["This is a recurring event. What do you want to delete?", "Das ist ein Serientermin. Was möchten Sie löschen?", "To wydarzenie cykliczne. Co chcesz usunąć?", "C'est un événement périodique. Que voulez-vous supprimer ?", "Es un evento periódico. ¿Qué quieres eliminar?", "Это повторяющееся событие. Что удалить?", "Це повторювана подія. Що видалити?", "Гэта падзея, якая паўтараецца. Што выдаліць?", "这是重复日程。要删除哪些？"],
        OnlyThisEvent => ["Only this event", "Nur diesen Termin", "Tylko to wydarzenie", "Uniquement cet événement", "Solo este evento", "Только это событие", "Лише цю подію", "Толькі гэтую падзею", "仅此日程"],
        AllEvents => ["All events in the series", "Alle Termine der Serie", "Wszystkie wydarzenia z serii", "Tous les événements de la série", "Todos los eventos de la serie", "Все события серии", "Усі події серії", "Усе падзеі серыі", "该系列的所有日程"],
        Reminder => ["Reminder", "Erinnerung", "Przypomnienie", "Rappel", "Recordatorio", "Напоминание", "Нагадування", "Напамін", "提醒"],
        ReminderNone => ["None", "Keine", "Brak", "Aucun", "Ninguno", "Нет", "Немає", "Няма", "无"],
        HoursBefore => ["{} h before", "{} Std. vorher", "{} godz. wcześniej", "{} h avant", "{} h antes", "За {} ч", "За {} год", "За {} гадз", "提前 {} 小时"],
        DaysBefore => ["{} d before", "{} Tg. vorher", "{} dn. wcześniej", "{} j avant", "{} d antes", "За {} дн.", "За {} дн.", "За {} дз.", "提前 {} 天"],
        WeeksBefore => ["{} wk before", "{} Wo. vorher", "{} tyg. wcześniej", "{} sem. avant", "{} sem. antes", "За {} нед.", "За {} тиж.", "За {} тыд.", "提前 {} 周"],
        CalendarAlarms => ["Use reminders set in the calendar", "Erinnerungen aus dem Kalender verwenden", "Używaj przypomnień z kalendarza", "Utiliser les rappels du calendrier", "Usar los recordatorios del calendario", "Использовать напоминания из календаря", "Використовувати нагадування з календаря", "Выкарыстоўваць напаміны з календара", "使用日历中设置的提醒"],
        AllDayNotice => ["Notify about today's all-day events", "Heutige ganztägige Termine melden", "Powiadamiaj o dzisiejszych wydarzeniach całodniowych", "Signaler les événements du jour sur toute la journée", "Avisar de los eventos de todo el día de hoy", "Сообщать о событиях на весь день", "Повідомляти про події на весь день", "Паведамляць пра падзеі на ўвесь дзень", "提醒今天的全天日程"],
        RemoveAccountAsk => ["Remove “{}”? Its events will disappear from the widget.", "„{}“ entfernen? Die Termine verschwinden aus dem Widget.", "Usunąć „{}”? Wydarzenia znikną z widżetu.", "Supprimer « {} » ? Ses événements disparaîtront du widget.", "¿Eliminar «{}»? Sus eventos desaparecerán del widget.", "Удалить «{}»? Его события пропадут из виджета.", "Видалити «{}»? Його події зникнуть з віджета.", "Выдаліць «{}»? Яго падзеі знікнуць з віджэта.", "移除“{}”？其日程将从小组件中消失。"],
        Next => ["Next", "Weiter", "Dalej", "Suivant", "Siguiente", "Вперёд", "Вперед", "Наперад", "下一个"],
        NewEvent => ["New event", "Neuer Termin", "Nowe wydarzenie", "Nouvel événement", "Nuevo evento", "Новое событие", "Нова подія", "Новая падзея", "新建日程"],
        EventTitle => ["Title", "Titel", "Tytuł", "Titre", "Título", "Название", "Назва", "Назва", "标题"],
        Location => ["Location", "Ort", "Miejsce", "Lieu", "Ubicación", "Место", "Місце", "Месца", "地点"],
        Description => ["Description", "Beschreibung", "Opis", "Description", "Descripción", "Описание", "Опис", "Апісанне", "描述"],
        Calendar => ["Calendar", "Kalender", "Kalendarz", "Calendrier", "Calendario", "Календарь", "Календар", "Каляндар", "日历"],
        Starts => ["Starts", "Beginn", "Początek", "Début", "Inicio", "Начало", "Початок", "Пачатак", "开始"],
        Ends => ["Ends", "Ende", "Koniec", "Fin", "Fin", "Конец", "Кінець", "Канец", "结束"],
        Create => ["Create", "Erstellen", "Utwórz", "Créer", "Crear", "Создать", "Створити", "Стварыць", "创建"],
        Saving => ["Saving…", "Speichere…", "Zapisywanie…", "Enregistrement…", "Guardando…", "Сохранение…", "Збереження…", "Захаванне…", "正在保存…"],
        OnlineMeeting => ["Online meeting", "Online-Besprechung", "Spotkanie online", "Réunion en ligne", "Reunión en línea", "Онлайн-встреча", "Онлайн-зустріч", "Анлайн-сустрэча", "在线会议"],
        CustomLink => ["Custom link", "Eigener Link", "Własny link", "Lien personnalisé", "Enlace personalizado", "Своя ссылка", "Власне посилання", "Свая спасылка", "自定义链接"],
        NoWritable => [
            "None of your calendars allows creating events. Connect Google, Outlook, iCloud or a CalDAV server.",
            "Keiner deiner Kalender erlaubt neue Termine. Verbinde Google, Outlook, iCloud oder einen CalDAV-Server.",
            "Żaden z kalendarzy nie pozwala tworzyć wydarzeń. Połącz Google, Outlook, iCloud lub serwer CalDAV.",
            "Aucun de vos calendriers ne permet de créer des événements. Connectez Google, Outlook, iCloud ou un serveur CalDAV.",
            "Ninguno de tus calendarios permite crear eventos. Conecta Google, Outlook, iCloud o un servidor CalDAV.",
            "Ни один календарь не позволяет создавать события. Подключите Google, Outlook, iCloud или CalDAV-сервер.",
            "Жоден календар не дозволяє створювати події. Підключіть Google, Outlook, iCloud або CalDAV-сервер.",
            "Ніводзін каляндар не дазваляе ствараць падзеі. Падключыце Google, Outlook, iCloud або CalDAV-сервер.",
            "没有可创建日程的日历。请连接 Google、Outlook、iCloud 或 CalDAV 服务器。",
        ],
        OpenInBrowser => ["Open in browser", "Im Browser öffnen", "Otwórz w przeglądarce", "Ouvrir dans le navigateur", "Abrir en el navegador", "Открыть в браузере", "Відкрити в браузері", "Адкрыць у браўзеры", "在浏览器中打开"],
        EndBeforeStart => ["The end must be after the start.", "Das Ende muss nach dem Beginn liegen.", "Koniec musi być po początku.", "La fin doit être après le début.", "El final debe ser posterior al inicio.", "Конец должен быть позже начала.", "Кінець має бути пізніше за початок.", "Канец мусіць быць пазней за пачатак.", "结束时间必须晚于开始时间。"],
        EditEvent => ["Edit event", "Termin bearbeiten", "Edytuj wydarzenie", "Modifier l'événement", "Editar evento", "Изменить событие", "Редагувати подію", "Змяніць падзею", "编辑日程"],
        Edit => ["Edit", "Bearbeiten", "Edytuj", "Modifier", "Editar", "Изменить", "Редагувати", "Змяніць", "编辑"],
        Delete => ["Delete", "Löschen", "Usuń", "Supprimer", "Eliminar", "Удалить", "Видалити", "Выдаліць", "删除"],
        ConfirmDelete => ["Delete? Click again", "Löschen? Erneut klicken", "Usunąć? Kliknij ponownie", "Supprimer ? Cliquez encore", "¿Eliminar? Haz clic otra vez", "Удалить? Нажмите ещё раз", "Видалити? Натисніть ще раз", "Выдаліць? Націсніце яшчэ раз", "删除？再次点击"],
        Save => ["Save", "Speichern", "Zapisz", "Enregistrer", "Guardar", "Сохранить", "Зберегти", "Захаваць", "保存"],
        EventUpdated => ["Event updated", "Termin aktualisiert", "Zaktualizowano wydarzenie", "Événement modifié", "Evento actualizado", "Событие изменено", "Подію змінено", "Падзея зменена", "日程已更新"],
        EventDeleted => ["Event deleted", "Termin gelöscht", "Usunięto wydarzenie", "Événement supprimé", "Evento eliminado", "Событие удалено", "Подію видалено", "Падзея выдалена", "日程已删除"],
        RecurringNoEdit => [
            "Recurring events can't be edited here yet – use your calendar app.",
            "Serientermine können hier noch nicht bearbeitet werden – nutze deine Kalender-App.",
            "Wydarzeń cyklicznych nie można tu jeszcze edytować – użyj aplikacji kalendarza.",
            "Les événements récurrents ne sont pas encore modifiables ici – utilisez votre application d'agenda.",
            "Los eventos periódicos aún no se pueden editar aquí; usa tu aplicación de calendario.",
            "Повторяющиеся события пока нельзя изменить здесь – используйте приложение календаря.",
            "Повторювані події поки не можна змінити тут – скористайтеся застосунком календаря.",
            "Паўторныя падзеі пакуль нельга змяніць тут – скарыстайцеся праграмай календара.",
            "重复日程暂不能在此编辑，请使用你的日历应用。",
        ],
        CopyLink => ["Copy link", "Link kopieren", "Kopiuj link", "Copier le lien", "Copiar enlace", "Копировать ссылку", "Копіювати посилання", "Скапіяваць спасылку", "复制链接"],
        LinkCopied => ["Link copied", "Link kopiert", "Skopiowano link", "Lien copié", "Enlace copiado", "Ссылка скопирована", "Посилання скопійовано", "Спасылка скапіявана", "链接已复制"],
        EventCreated => ["Event created", "Termin erstellt", "Utworzono wydarzenie", "Événement créé", "Evento creado", "Событие создано", "Подію створено", "Падзея створана", "日程已创建"],
    }
}

#[rustfmt::skip]
const MONTHS: [[&str; 12]; 9] = [
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
    ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"],
    ["styczeń", "luty", "marzec", "kwiecień", "maj", "czerwiec", "lipiec", "sierpień", "wrzesień", "październik", "listopad", "grudzień"],
    ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"],
    ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"],
    ["январь", "февраль", "март", "апрель", "май", "июнь", "июль", "август", "сентябрь", "октябрь", "ноябрь", "декабрь"],
    ["січень", "лютий", "березень", "квітень", "травень", "червень", "липень", "серпень", "вересень", "жовтень", "листопад", "грудень"],
    ["студзень", "люты", "сакавік", "красавік", "май", "чэрвень", "ліпень", "жнівень", "верасень", "кастрычнік", "лістапад", "снежань"],
    ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"],
];

#[rustfmt::skip]
const MONTHS_GEN_PL: [&str; 12] = ["stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca", "lipca", "sierpnia", "września", "października", "listopada", "grudnia"];
#[rustfmt::skip]
const MONTHS_GEN_RU: [&str; 12] = ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"];
#[rustfmt::skip]
const MONTHS_GEN_UK: [&str; 12] = ["січня", "лютого", "березня", "квітня", "травня", "червня", "липня", "серпня", "вересня", "жовтня", "листопада", "грудня"];
#[rustfmt::skip]
const MONTHS_GEN_BE: [&str; 12] = ["студзеня", "лютага", "сакавіка", "красавіка", "мая", "чэрвеня", "ліпеня", "жніўня", "верасня", "кастрычніка", "лістапада", "снежня"];

#[rustfmt::skip]
const WEEKDAYS: [[&str; 7]; 9] = [
    ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"],
    ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"],
    ["poniedziałek", "wtorek", "środa", "czwartek", "piątek", "sobota", "niedziela"],
    ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"],
    ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"],
    ["понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье"],
    ["понеділок", "вівторок", "середа", "четвер", "пʼятниця", "субота", "неділя"],
    ["панядзелак", "аўторак", "серада", "чацвер", "пятніца", "субота", "нядзеля"],
    ["星期一", "星期二", "星期三", "星期四", "星期五", "星期六", "星期日"],
];

#[rustfmt::skip]
const WEEKDAYS_SHORT: [[&str; 7]; 9] = [
    ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"],
    ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"],
    ["Pn", "Wt", "Śr", "Cz", "Pt", "So", "Nd"],
    ["lu", "ma", "me", "je", "ve", "sa", "di"],
    ["lu", "ma", "mi", "ju", "vi", "sá", "do"],
    ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"],
    ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Нд"],
    ["Пн", "Аў", "Ср", "Чц", "Пт", "Сб", "Нд"],
    ["一", "二", "三", "四", "五", "六", "日"],
];

pub fn weekday_long(lang: Lang, wd: Weekday) -> &'static str {
    if let Some(l) = lang.locale() {
        return l.weekdays[wd.num_days_from_monday() as usize];
    }
    WEEKDAYS[lang.idx()][wd.num_days_from_monday() as usize]
}

pub fn weekday_short(lang: Lang, wd: Weekday) -> &'static str {
    if let Some(l) = lang.locale() {
        return l.weekdays_short[wd.num_days_from_monday() as usize];
    }
    WEEKDAYS_SHORT[lang.idx()][wd.num_days_from_monday() as usize]
}

fn month_nom(lang: Lang, month: u32) -> &'static str {
    if let Some(l) = lang.locale() {
        return l.months[(month - 1) as usize];
    }
    MONTHS[lang.idx()][(month - 1) as usize]
}

fn month_gen(lang: Lang, month: u32) -> &'static str {
    let i = (month - 1) as usize;
    match lang {
        Lang::Pl => MONTHS_GEN_PL[i],
        Lang::Ru => MONTHS_GEN_RU[i],
        Lang::Uk => MONTHS_GEN_UK[i],
        Lang::Be => MONTHS_GEN_BE[i],
        _ => month_nom(lang, month),
    }
}

pub fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

pub fn month_year(lang: Lang, d: NaiveDate) -> String {
    if let Some(l) = lang.locale() {
        return capitalize(&l.format(l.month_year, d));
    }
    let m = month_nom(lang, d.month());
    let y = d.year();
    match lang {
        Lang::Zh => format!("{y}年{m}"),
        Lang::Es => capitalize(&format!("{m} de {y}")),
        _ => capitalize(&format!("{m} {y}")),
    }
}

pub fn long_date(lang: Lang, d: NaiveDate) -> String {
    let wd = weekday_long(lang, d.weekday());
    let day = d.day();
    let m = d.month();
    match lang {
        Lang::En => format!("{wd}, {} {day}", month_nom(lang, m)),
        Lang::De => format!("{wd}, {day}. {}", month_nom(lang, m)),
        Lang::Fr => format!("{wd} {day} {}", month_nom(lang, m)),
        Lang::Es => format!("{wd}, {day} de {}", month_nom(lang, m)),
        Lang::Pl | Lang::Ru | Lang::Uk | Lang::Be => format!("{wd}, {day} {}", month_gen(lang, m)),
        Lang::Zh => format!("{m}月{day}日 {wd}"),
        _ => lang.locale().map(|l| l.format(l.long_date, d)).unwrap_or_default(),
    }
}

pub fn day_month(lang: Lang, d: NaiveDate) -> String {
    let day = d.day();
    let m = d.month();
    match lang {
        Lang::En => format!("{} {day}", month_nom(lang, m)),
        Lang::De => format!("{day}. {}", month_nom(lang, m)),
        Lang::Fr => format!("{day} {}", month_nom(lang, m)),
        Lang::Es => format!("{day} de {}", month_nom(lang, m)),
        Lang::Pl | Lang::Ru | Lang::Uk | Lang::Be => format!("{day} {}", month_gen(lang, m)),
        Lang::Zh => format!("{m}月{day}日"),
        _ => lang.locale().map(|l| l.format(l.day_month, d)).unwrap_or_default(),
    }
}
