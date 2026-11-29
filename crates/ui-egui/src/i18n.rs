//! Interface text in Italian and English.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    It,
    En,
}

impl Lang {
    /// The language of the system: the usual environment variables when set (so that
    /// `LANG=en_US.UTF-8` overrides the desktop), otherwise the language of the user interface as
    /// the system reports it (Windows and macOS do not set those variables). English otherwise.
    pub fn from_system() -> Self {
        let env =
            ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|k| std::env::var(k).ok()).find(|v| !v.is_empty());
        let tag = env.or_else(sys_locale::get_locale).unwrap_or_default();
        Self::from_tag(&tag)
    }

    /// The language for a locale name or language tag: `it`, `it-IT`, `it_CH.UTF-8`…
    pub fn from_tag(tag: &str) -> Self {
        let primary = tag.split(['-', '_', '.', '@']).next().unwrap_or_default();
        if primary.eq_ignore_ascii_case("it") { Lang::It } else { Lang::En }
    }

    /// An error of the diary folder, in this language.
    pub fn describe(self, e: &diarycraft_file::Error) -> String {
        use diarycraft_file::Error;
        let it = self == Lang::It;
        match e {
            Error::Io { path, source } => format!("{}: {source}", path.display()),
            Error::NotAFolder(p) if it => format!("{} non è una cartella", p.display()),
            Error::NotAFolder(p) => format!("{} is not a folder", p.display()),
            Error::Config { path, message } if it => {
                format!("{}: le impostazioni del diario non si possono leggere ({message})", path.display())
            }
            Error::Config { path, message } => {
                format!("{}: the diary settings cannot be read ({message})", path.display())
            }
            Error::TooNew { found } if it => format!(
                "Questo diario è stato scritto da una versione più recente di DiaryCraft (formato {found}); questa versione legge fino al formato {}.",
                diarycraft_model::FORMAT_VERSION
            ),
            Error::TooNew { found } => format!(
                "This diary was written by a newer DiaryCraft (format {found}); this version reads up to format {}.",
                diarycraft_model::FORMAT_VERSION
            ),
            Error::TooLarge { path } if it => format!("{}: la voce supera i 16 MB e non viene aperta", path.display()),
            Error::TooLarge { path } => format!("{}: the entry is larger than 16 MB and is not opened", path.display()),
            Error::BadName { name, reason } if it => format!("«{name}»: {}", bad_name_it(*reason)),
            Error::BadName { name, reason } => format!("\"{name}\": {reason}"),
            Error::NoSubject(name) if it => format!("Il soggetto «{name}» non c'è"),
            Error::NoSubject(name) => format!("There is no subject \"{name}\""),
            Error::NotSorted { number, reason: diarycraft_engine::speed_list::NotSorted::NoThought } if it => {
                format!("La speed list non ha un pensiero numero {number}")
            }
            Error::NotSorted { number, reason: diarycraft_engine::speed_list::NotSorted::AlreadySorted } if it => {
                format!("Il pensiero {number} è già stato smistato")
            }
            Error::NotSorted { number, reason } => format!("Thought {number}: {reason}"),
            Error::DayChanged(_) if it => {
                "Il giorno è cambiato sul disco da quando è stato letto: non è stato scritto nulla.".to_owned()
            }
            Error::DayChanged(_) => "The day changed on disk since it was read: nothing was written.".to_owned(),
        }
    }

    /// The headings of a new subject's purpose and principles page, in this language.
    pub fn template(self) -> diarycraft_engine::subject::Template<'static> {
        let s = self.strings();
        diarycraft_engine::subject::Template {
            purpose: s.pp_purpose,
            principles: s.pp_principles,
            includes: s.pp_includes,
            excludes: s.pp_excludes,
        }
    }

    pub fn strings(self) -> &'static Strings {
        match self {
            Lang::It => &IT,
            Lang::En => &EN,
        }
    }
}

fn bad_name_it(reason: diarycraft_engine::subject::BadName) -> String {
    use diarycraft_engine::subject::{BadName, MAX_NAME};
    match reason {
        BadName::Empty => "il nome è vuoto".into(),
        BadName::TooLong => format!("il nome supera i {MAX_NAME} caratteri"),
        BadName::Character(c) if c.is_control() => "il nome contiene un carattere di controllo".into(),
        BadName::Character(c) => format!("il nome contiene «{c}», che i nomi dei file non ammettono"),
        BadName::Dots => "il nome non può cominciare o finire con un punto".into(),
        BadName::Blanks => "il nome non può cominciare o finire con uno spazio".into(),
        BadName::Reserved => "Windows riserva questo nome a un dispositivo".into(),
    }
}

pub struct Strings {
    pub file: &'static str,
    pub open_diary: &'static str,
    pub open_recent: &'static str,
    pub close_diary: &'static str,
    pub quit: &'static str,
    pub language: &'static str,
    pub theme: &'static str,
    pub theme_system: &'static str,
    pub theme_light: &'static str,
    pub theme_dark: &'static str,
    pub week_start: &'static str,
    pub week_start_hint: &'static str,
    pub monday: &'static str,
    pub sunday: &'static str,
    pub today: &'static str,
    pub search_hint: &'static str,
    pub capture_hint: &'static str,
    pub capture_tip: &'static str,
    pub captured: &'static str,
    pub capture_locked: &'static str,
    pub global_shortcut: &'static str,
    pub global_shortcut_hint: &'static str,
    pub shortcut_refused: &'static str,
    pub change_shortcut: &'static str,
    pub change_shortcut_title: &'static str,
    pub change_shortcut_body: &'static str,
    pub use_shortcut: &'static str,
    pub default_shortcut: &'static str,
    pub no_results: &'static str,
    pub recent_entries: &'static str,
    pub results: &'static str,
    pub empty_title: &'static str,
    pub empty_body: &'static str,
    pub use_suggested: &'static str,
    pub choose_other: &'static str,
    pub saved: &'static str,
    pub pending: &'static str,
    pub pending_manual: &'static str,
    pub autosave: &'static str,
    pub autosave_hint: &'static str,
    pub save: &'static str,
    pub discard: &'static str,
    pub cancel: &'static str,
    pub unsaved_title: &'static str,
    pub unsaved_body: &'static str,
    pub words: &'static str,
    pub attach: &'static str,
    pub attachments: &'static str,
    pub open_folder: &'static str,
    pub conflict_title: &'static str,
    pub conflict_body: &'static str,
    pub use_disk: &'static str,
    pub keep_mine: &'static str,
    pub compare: &'static str,
    pub disk_version: &'static str,
    pub my_version: &'static str,
    pub close: &'static str,
    pub conflict_copies: &'static str,
    pub reloaded: &'static str,
    pub legacy_encoding: &'static str,
    pub write: &'static str,
    pub preview: &'static str,
    pub subjects: &'static str,
    pub no_subjects: &'static str,
    pub new_subject_hint: &'static str,
    pub add: &'static str,
    pub new_note_hint: &'static str,
    pub pp_name: &'static str,
    pub back_to_days: &'static str,
    pub note_conflict_body: &'static str,
    pub pp_purpose: &'static str,
    pub pp_principles: &'static str,
    pub pp_includes: &'static str,
    pub pp_excludes: &'static str,
    pub subject_exists: &'static str,
    pub notes: &'static str,
    pub thoughts: &'static str,
    pub sort_open: &'static str,
    pub sort_tip: &'static str,
    pub sort_title: &'static str,
    pub sort: &'static str,
    pub subject: &'static str,
    pub note: &'static str,
    pub sort_note_hint: &'static str,
    pub sort_no_subjects: &'static str,
    pub thought_word: &'static str,
    pub sorted_into: &'static str,
    pub sort_locked: &'static str,
    pub sort_note_unsaved: &'static str,
    pub sort_changed: &'static str,
    /// Short dates in lists, as `chrono` formats them.
    pub short_date: &'static str,
    pub months: [&'static str; 12],
    pub weekdays: [&'static str; 7],
    pub weekdays_long: [&'static str; 7],
}

pub static IT: Strings = Strings {
    file: "File",
    open_diary: "Apri cartella del diario…",
    use_suggested: "Usa questa cartella",
    choose_other: "Scegli un'altra cartella…",
    open_recent: "Diari recenti",
    close_diary: "Chiudi diario",
    quit: "Esci",
    language: "Lingua",
    theme: "Tema",
    theme_system: "Come il sistema",
    theme_light: "Chiaro",
    theme_dark: "Scuro",
    week_start: "Primo giorno della settimana",
    week_start_hint: "Vale per questo diario, su ogni computer che lo apre",
    monday: "Lunedì",
    sunday: "Domenica",
    today: "Oggi",
    subjects: "Soggetti",
    no_subjects: "Ancora nessun soggetto: scrivine il nome qui sotto.",
    new_subject_hint: "Nuovo soggetto",
    add: "Aggiungi",
    new_note_hint: "Nuova nota",
    pp_name: "Scopo e principi",
    back_to_days: "Torna ai giorni",
    note_conflict_body: "La nota è cambiata sul disco mentre la scrivevi, da un altro computer o programma: è rimasta com'era e il tuo testo è nella copia",
    pp_purpose: "Scopo",
    pp_principles: "Principi",
    pp_includes: "Cosa comprende",
    pp_excludes: "Cosa lascia fuori",
    subject_exists: "C'era già un soggetto con questo nome: è stato aperto",
    notes: "Note",
    thoughts: "Pensieri del giorno",
    sort_open: "Smista…",
    sort_tip: "Sposta il pensiero in una nota di un soggetto. La riga resta nel giorno, con il collegamento alla nota; il giorno viene salvato.",
    sort_title: "Smista il pensiero",
    sort: "Smista",
    subject: "Soggetto",
    note: "Nota",
    sort_note_hint: "Si crea se non c'è",
    sort_no_subjects: "Il diario non ha ancora soggetti: creane uno nell'elenco a sinistra.",
    thought_word: "Pensiero",
    sorted_into: "smistato in",
    sort_locked: "Prima risolvi il conflitto del giorno, poi smista.",
    sort_note_unsaved: "La nota ha modifiche non salvate: salvala prima di smistarci un pensiero.",
    sort_changed: "Il pensiero è cambiato mentre il modulo era aperto: non è stato smistato. Riapri Smista… per vederlo com'è ora.",
    search_hint: "Cerca nel diario",
    capture_hint: "Pensiero veloce",
    capture_tip: "Invio lo aggiunge alla speed list di oggi. «spunto: testo» dà lo spunto (da una a tre parole), una @parola finale il soggetto.",
    captured: "Aggiunto alla speed list di oggi, numero",
    capture_locked: "Prima risolvi il conflitto di oggi: il pensiero è rimasto nel campo",
    global_shortcut: "Scorciatoia da qualunque programma",
    global_shortcut_hint: "Mentre DiaryCraft è aperto, la scorciatoia porta la finestra davanti con il cursore in «Pensiero veloce»; dopo l'Invio la finestra torna dietro. Vale solo per questo computer.",
    shortcut_refused: "La scorciatoia da qualunque programma non è disponibile su questo sistema o è già usata da un altro programma",
    change_shortcut: "Cambia scorciatoia…",
    change_shortcut_title: "Scorciatoia da qualunque programma",
    change_shortcut_body: "Premi la nuova combinazione: una lettera, una cifra, un tasto funzione o lo spazio, con Ctrl, Alt o ⌘ (anche con Maiusc). Esc annulla.",
    use_shortcut: "Usa questa",
    default_shortcut: "Predefinita",
    no_results: "Nessuna voce contiene queste parole.",
    recent_entries: "Ultime voci",
    results: "Risultati",
    empty_title: "Nessun diario aperto",
    empty_body: "Un diario è una cartella: ogni giorno è un file di testo Markdown in anno/mese. DiaryCraft propone la cartella qui sotto; puoi sceglierne un'altra, vuota per cominciare o quella di un diario che hai già. Può stare in una cartella sincronizzata (OneDrive, Google Drive, Dropbox, Syncthing) per usarlo da più computer.",
    saved: "Salvato",
    pending: "Modifiche non ancora salvate",
    pending_manual: "Modifiche non salvate: premi Salva",
    autosave: "Salvataggio automatico",
    autosave_hint: "Acceso: la voce si salva un secondo dopo che smetti di scrivere. Spento: si salva solo con Salva (Ctrl+S, ⌘S sul Mac); le modifiche restano in memoria anche cambiando giorno, e se chiudi senza salvare DiaryCraft lo chiede.",
    save: "Salva",
    discard: "Non salvare",
    cancel: "Annulla",
    unsaved_title: "Modifiche non salvate",
    unsaved_body: "Queste voci hanno modifiche non salvate:",
    words: "parole",
    attach: "Allega file…",
    attachments: "Allegati",
    open_folder: "Apri la cartella",
    conflict_title: "Questa voce è stata cambiata altrove",
    conflict_body: "Mentre la scrivevi, il file è stato cambiato da un altro computer o programma. DiaryCraft non l'ha sovrascritto: il tuo testo è salvato in",
    use_disk: "Usa la versione sul disco",
    keep_mine: "Tieni la mia",
    compare: "Confronta",
    disk_version: "Sul disco",
    my_version: "La mia",
    close: "Chiudi",
    conflict_copies: "copie di conflitto nel diario",
    reloaded: "Voce ricaricata: era stata cambiata altrove",
    legacy_encoding: "File in codifica Windows-1252: alla prossima modifica sarà salvato in UTF-8.",
    write: "Scrivi",
    preview: "Anteprima",
    short_date: "%d/%m/%Y",
    months: [
        "gennaio",
        "febbraio",
        "marzo",
        "aprile",
        "maggio",
        "giugno",
        "luglio",
        "agosto",
        "settembre",
        "ottobre",
        "novembre",
        "dicembre",
    ],
    weekdays: ["L", "M", "M", "G", "V", "S", "D"],
    weekdays_long: ["lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato", "domenica"],
};

pub static EN: Strings = Strings {
    file: "File",
    open_diary: "Open diary folder…",
    use_suggested: "Use this folder",
    choose_other: "Choose another folder…",
    open_recent: "Recent diaries",
    close_diary: "Close diary",
    quit: "Quit",
    language: "Language",
    theme: "Theme",
    theme_system: "Same as the system",
    theme_light: "Light",
    theme_dark: "Dark",
    week_start: "First day of the week",
    week_start_hint: "For this diary, on every computer that opens it",
    monday: "Monday",
    sunday: "Sunday",
    today: "Today",
    subjects: "Subjects",
    no_subjects: "No subjects yet: type a name below.",
    new_subject_hint: "New subject",
    add: "Add",
    new_note_hint: "New note",
    pp_name: "Purpose and principles",
    back_to_days: "Back to the days",
    note_conflict_body: "The note changed on disk while you were writing it, from another computer or program: it was left as it was and your text is in the copy",
    pp_purpose: "Purpose",
    pp_principles: "Principles",
    pp_includes: "Includes",
    pp_excludes: "Leaves out",
    subject_exists: "A subject with this name was already there: it is open now",
    notes: "Notes",
    thoughts: "Thoughts of the day",
    sort_open: "Sort…",
    sort_tip: "Moves the thought into a note of a subject. Its line stays in the day, with a link to the note; the day is saved.",
    sort_title: "Sort the thought",
    sort: "Sort",
    subject: "Subject",
    note: "Note",
    sort_note_hint: "Made if it is not there",
    sort_no_subjects: "The diary has no subjects yet: make one in the list on the left.",
    thought_word: "Thought",
    sorted_into: "sorted into",
    sort_locked: "Settle the day's conflict first, then sort.",
    sort_note_unsaved: "The note has unsaved changes: save it before sorting a thought into it.",
    sort_changed: "The thought changed while the form was open: it was not sorted. Open Sort… again to see it as it is now.",
    search_hint: "Search the diary",
    capture_hint: "Quick thought",
    capture_tip: "Enter adds it to today's speed list. \"hint: text\" gives the hint (one to three words), a final @word the subject.",
    captured: "Added to today's speed list, number",
    capture_locked: "Settle today's conflict first: the thought is still in the field",
    global_shortcut: "Shortcut from any program",
    global_shortcut_hint: "While DiaryCraft is open, the shortcut brings its window to the front with the cursor in Quick thought; after Enter the window goes back. On this computer only.",
    shortcut_refused: "The shortcut from any program is not available on this system, or another program already uses it",
    change_shortcut: "Change shortcut…",
    change_shortcut_title: "Shortcut from any program",
    change_shortcut_body: "Press the new combination: a letter, a digit, a function key or Space, with Ctrl, Alt or ⌘ (Shift too if you like). Esc cancels.",
    use_shortcut: "Use this one",
    default_shortcut: "Default",
    no_results: "No entry contains these words.",
    recent_entries: "Latest entries",
    results: "Results",
    empty_title: "No diary open",
    empty_body: "A diary is a folder: each day is a Markdown text file under year/month. DiaryCraft suggests the folder below; you can choose another one, empty to start or the folder of a diary you already have. It can be in a synced folder (OneDrive, Google Drive, Dropbox, Syncthing) to use it from several computers.",
    saved: "Saved",
    pending: "Changes not saved yet",
    pending_manual: "Changes not saved: press Save",
    autosave: "Autosave",
    autosave_hint: "On: the entry is saved one second after you stop typing. Off: it is saved only with Save (Ctrl+S, ⌘S on a Mac); changes stay in memory when you move to another day, and DiaryCraft asks before closing without saving.",
    save: "Save",
    discard: "Don't save",
    cancel: "Cancel",
    unsaved_title: "Unsaved changes",
    unsaved_body: "These entries have unsaved changes:",
    words: "words",
    attach: "Attach file…",
    attachments: "Attachments",
    open_folder: "Open the folder",
    conflict_title: "This entry was changed elsewhere",
    conflict_body: "While you were writing, the file was changed by another computer or program. DiaryCraft did not overwrite it: your text is saved in",
    use_disk: "Use the version on disk",
    keep_mine: "Keep mine",
    compare: "Compare",
    disk_version: "On disk",
    my_version: "Mine",
    close: "Close",
    conflict_copies: "conflict copies in the diary",
    reloaded: "Entry reloaded: it was changed elsewhere",
    legacy_encoding: "File in Windows-1252 encoding: it will be saved in UTF-8 at the next change.",
    write: "Write",
    preview: "Preview",
    short_date: "%Y-%m-%d",
    months: [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ],
    weekdays: ["M", "T", "W", "T", "F", "S", "S"],
    weekdays_long: ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"],
};

impl Strings {
    pub fn month(&self, m: u32) -> &'static str {
        self.months.get(m.saturating_sub(1) as usize).copied().unwrap_or("")
    }

    /// "martedì 24 novembre 2026" / "Tuesday 24 November 2026".
    pub fn long_date(&self, date: chrono::NaiveDate) -> String {
        use chrono::Datelike;
        let wd = self.weekdays_long.get(date.weekday().num_days_from_monday() as usize).copied().unwrap_or("");
        format!("{wd} {} {} {}", date.day(), self.month(date.month()), date.year())
    }
}
