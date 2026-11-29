use crate::folders::{parse_reg_query, parse_user_dirs};
use std::path::{Path, PathBuf};

#[test]
fn documents_from_the_windows_registry() {
    let out = "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Shell Folders\r\n    Personal    REG_SZ    C:\\Users\\mauro\\OneDrive\\Documenti\r\n\r\n";
    assert_eq!(parse_reg_query(out), Some(PathBuf::from("C:\\Users\\mauro\\OneDrive\\Documenti")));
    assert_eq!(parse_reg_query("ERROR: not found"), None);
}

#[test]
fn documents_from_xdg_user_dirs() {
    let home = Path::new("/home/mauro");
    let text = "# comment\nXDG_DESKTOP_DIR=\"$HOME/Scrivania\"\nXDG_DOCUMENTS_DIR=\"$HOME/Documenti\"\n";
    assert_eq!(parse_user_dirs(text, home), Some(PathBuf::from("/home/mauro/Documenti")));
    assert_eq!(parse_user_dirs("XDG_DOCUMENTS_DIR=\"/data/docs\"", home), Some(PathBuf::from("/data/docs")));
    assert_eq!(parse_user_dirs("XDG_DOCUMENTS_DIR=\"$HOME/\"", home), None);
    assert_eq!(parse_user_dirs("XDG_DOCUMENTS_DIR=\"relative\"", home), None);
}

#[test]
fn language_from_system_tags() {
    use crate::i18n::Lang;
    for tag in ["it", "it-IT", "it_IT.UTF-8", "it_CH@euro", "IT-it"] {
        assert_eq!(Lang::from_tag(tag), Lang::It, "{tag}");
    }
    for tag in ["en-US", "C", "", "de_DE.UTF-8", "ita"] {
        assert_eq!(Lang::from_tag(tag), Lang::En, "{tag}");
    }
}

#[test]
fn errors_are_described_in_italian() {
    use crate::i18n::Lang;
    let e = diarycraft_file::Error::TooNew { found: 9 };
    assert!(Lang::It.describe(&e).contains("versione più recente"));
    assert!(Lang::En.describe(&e).contains("newer"));
}

#[test]
fn links_of_the_formatted_view_stay_in_the_diary() {
    use crate::markdown::resolve_link;
    let root = Path::new("/diario");
    let dir = Path::new("/diario/2026/11");
    assert_eq!(
        resolve_link("2026-11-24/foto.jpg", dir, root),
        Some(PathBuf::from("/diario/2026/11/2026-11-24/foto.jpg"))
    );
    assert_eq!(resolve_link("https://example.org", dir, root), Some(PathBuf::from("https://example.org")));
    assert_eq!(resolve_link("../../../etc/passwd", dir, root), None);
    // A day links its notes, and a note its days.
    assert_eq!(
        resolve_link("../../subjects/Garden/Roses.md", dir, root),
        Some(PathBuf::from("/diario/subjects/Garden/Roses.md"))
    );
    let note_dir = Path::new("/diario/subjects/Garden");
    assert_eq!(
        resolve_link("../../2026/11/2026-11-29.md", note_dir, root),
        Some(PathBuf::from("/diario/2026/11/2026-11-29.md"))
    );
    assert_eq!(resolve_link("file:///etc/passwd", dir, root), None);
}

#[test]
fn theme_follows_the_system_until_chosen() {
    use crate::app::{Prefs, Theme};
    // Preferences saved before the theme existed open with the system's colours.
    let old: Prefs = serde_json::from_str(r#"{"preview":true}"#).unwrap();
    assert_eq!(old.theme, Theme::System);
    let mut prefs = Prefs { theme: Theme::Dark, ..Prefs::default() };
    prefs = serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();
    assert_eq!(prefs.theme, Theme::Dark);
}

#[test]
fn shortcut_from_any_program_is_on_until_turned_off() {
    use crate::app::Prefs;
    // Preferences saved before the shortcut existed have it on.
    let old: Prefs = serde_json::from_str(r#"{"preview":true}"#).unwrap();
    assert!(!old.no_global_shortcut);
    let off = Prefs { no_global_shortcut: true, ..Prefs::default() };
    let back: Prefs = serde_json::from_str(&serde_json::to_string(&off).unwrap()).unwrap();
    assert!(back.no_global_shortcut);
}

#[test]
fn a_new_shortcut_needs_a_modifier_and_a_key_the_system_knows() {
    use crate::app::Prefs;
    use crate::hotkey::Combo;
    use egui::{Key, Modifiers};
    let ctrl_alt = Modifiers { ctrl: true, alt: true, ..Modifiers::NONE };
    assert_eq!(Combo::pressed(ctrl_alt, Key::D), Some(Combo::default()));
    let f5 = Combo::pressed(Modifiers { alt: true, shift: true, ..Modifiers::NONE }, Key::F5).unwrap();
    assert!(f5.label().contains("F5") && f5.label() != Combo::default().label());
    // Shift alone, no modifier, or a key without a global code: not a shortcut from any program.
    assert_eq!(Combo::pressed(Modifiers::SHIFT, Key::D), None);
    assert_eq!(Combo::pressed(Modifiers::NONE, Key::D), None);
    assert_eq!(Combo::pressed(ctrl_alt, Key::ArrowUp), None);
    // Preferences saved before the combination could change use the default one; a chosen one
    // survives a save.
    let old: Prefs = serde_json::from_str(r#"{"preview":true}"#).unwrap();
    assert_eq!(old.shortcut, Combo::default());
    let chosen = Prefs { shortcut: f5.clone(), ..Prefs::default() };
    let back: Prefs = serde_json::from_str(&serde_json::to_string(&chosen).unwrap()).unwrap();
    assert_eq!(back.shortcut, f5);
}

#[test]
fn software_drawing_waits_longer_before_the_next_timed_repaint_and_has_no_animation_time() {
    use crate::software::{SOFTWARE_MIN_WAIT, animation_time, capped};
    use std::time::Duration;
    let ms = Duration::from_millis;
    for wanted in [ms(0), ms(50), ms(100), ms(249)] {
        assert_eq!(capped(wanted, false), wanted);
        assert_eq!(capped(wanted, true), SOFTWARE_MIN_WAIT);
    }
    for wanted in [ms(250), ms(1000)] {
        assert_eq!((capped(wanted, false), capped(wanted, true)), (wanted, wanted));
    }
    assert_eq!((animation_time(false, 0.2), animation_time(true, 0.2)), (0.2, 0.0));
}

#[test]
fn drawn_by_the_processor_the_page_is_looked_at_less_often_but_saved_on_time() {
    use crate::software::{SOFTWARE_MIN_WAIT, idle_wait};
    use std::time::Duration;
    let ms = Duration::from_millis;
    // With a graphics card, every half second as before, whatever is pending.
    for save_in in [None, Some(ms(0)), Some(ms(300)), Some(ms(2000))] {
        assert_eq!(idle_wait(false, save_in), ms(500));
    }
    // Without one, once a second when nothing is pending.
    assert_eq!(idle_wait(true, None), ms(1000));
    assert_eq!(idle_wait(true, Some(ms(2000))), ms(1000));
    // A pending autosave is written when due, but never sooner than the shortest wait.
    assert_eq!(idle_wait(true, Some(ms(700))), ms(700));
    assert_eq!(idle_wait(true, Some(ms(0))), SOFTWARE_MIN_WAIT);
}

mod subjects {
    use crate::app::{Action, DiaryCraftApp, today};
    use std::fs;

    fn made(dir: &std::path::Path, manual_save: bool) -> DiaryCraftApp {
        let mut app = DiaryCraftApp::for_tests(dir, manual_save);
        app.new_subject = " Garden ".into();
        app.act([Action::MakeSubject]);
        app
    }

    fn pp(dir: &std::path::Path) -> std::path::PathBuf {
        dir.join("subjects").join("Garden").join("P&P.md")
    }

    #[test]
    fn a_new_subject_opens_its_purpose_page_and_autosave_writes_it() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = made(dir.path(), false);
        assert_eq!(app.subjects, ["Garden"]);
        let open = app.note.as_mut().unwrap();
        assert!(open.text.contains("## Purpose"));
        open.text.push_str("\nVegetables only.\n");
        open.dirty_since = Some(0.0);
        app.advance(5.0);
        assert!(fs::read_to_string(pp(dir.path())).unwrap().ends_with("Vegetables only.\n"));
        assert!(!app.has_unsaved());
        // Going back to the days closes the note; the day is on screen again.
        app.act([Action::BackToDays]);
        assert!(app.note.is_none());
        assert_eq!(app.page.as_ref().map(|p| p.loaded.date), Some(today()));
    }

    #[test]
    fn with_autosave_off_a_note_left_unsaved_is_kept_until_save() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = made(dir.path(), true);
        let before = fs::read_to_string(pp(dir.path())).unwrap();
        let open = app.note.as_mut().unwrap();
        open.text = "Mine.\n".into();
        open.dirty_since = Some(0.0);
        app.new_note = "Roses".into();
        app.act([Action::MakeNote]);
        assert_eq!(app.note.as_ref().map(|n| n.note.name.as_str()), Some("Roses"));
        app.advance(5.0);
        assert_eq!(fs::read_to_string(pp(dir.path())).unwrap(), before);
        assert!(app.has_unsaved());
        assert_eq!(app.unsaved_notes(), ["Garden › Purpose and principles"]);
        // Back on the page, the kept text is there as it was left.
        app.act([Action::OpenNote(diarycraft_engine::subject::PP.into())]);
        assert_eq!(app.note.as_ref().map(|n| n.text.as_str()), Some("Mine.\n"));
        app.act([Action::Select(today()), Action::Save]);
        assert_eq!(fs::read_to_string(pp(dir.path())).unwrap(), "Mine.\n");
        assert!(!app.has_unsaved());
    }

    #[test]
    fn a_note_changed_on_disk_stays_open_until_the_conflict_is_settled() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = made(dir.path(), false);
        fs::write(pp(dir.path()), "From the other computer.\n").unwrap();
        let open = app.note.as_mut().unwrap();
        open.text = "Mine.\n".into();
        open.dirty_since = Some(0.0);
        app.advance(5.0);
        assert!(app.note.as_ref().unwrap().conflict.is_some());
        assert_eq!(fs::read_to_string(pp(dir.path())).unwrap(), "From the other computer.\n");
        app.act([Action::Select(today())]);
        assert!(app.note.is_some(), "the conflict would be hidden");
        app.act([Action::NoteUseDisk]);
        assert_eq!(app.note.as_ref().map(|n| n.text.as_str()), Some("From the other computer.\n"));
        app.act([Action::BackToDays]);
        assert!(app.note.is_none());
        // Mine is in the conflict copy, listed with the notes.
        let notes = fs::read_dir(dir.path().join("subjects/Garden")).unwrap().count();
        assert_eq!(notes, 2);
    }

    #[test]
    fn a_name_that_cannot_be_a_folder_is_refused_and_kept_in_the_field() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = DiaryCraftApp::for_tests(dir.path(), false);
        app.new_subject = "a/b".into();
        app.act([Action::MakeSubject]);
        assert!(app.error.is_some());
        assert_eq!(app.new_subject, "a/b");
        assert!(app.note.is_none());
        assert!(!dir.path().join("subjects").exists());
    }

    #[test]
    fn with_autosave_off_a_new_note_not_yet_saved_stays_in_the_list() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = made(dir.path(), true);
        app.new_note = "Roses".into();
        app.act([Action::MakeNote]);
        let open = app.note.as_mut().unwrap();
        open.text = "Prune.\n".into();
        open.dirty_since = Some(0.0);
        app.act([Action::OpenNote(diarycraft_engine::subject::PP.into())]);
        let notes = &app.note.as_ref().unwrap().notes;
        assert!(notes.iter().any(|n| n == "Roses"), "{notes:?}");
    }

    #[test]
    fn a_kept_note_changed_on_disk_keeps_its_conflict_to_settle() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = made(dir.path(), true);
        let open = app.note.as_mut().unwrap();
        open.text = "Mine.\n".into();
        open.dirty_since = Some(0.0);
        app.act([Action::BackToDays]);
        fs::write(pp(dir.path()), "From the other computer.\n").unwrap();
        app.act([Action::Save]);
        assert_eq!(fs::read_to_string(pp(dir.path())).unwrap(), "From the other computer.\n");
        // The screen was free: the note is back with its conflict, and saving again does not
        // make another copy.
        assert!(app.note.as_ref().is_some_and(|n| n.conflict.is_some()));
        app.act([Action::Save]);
        assert_eq!(fs::read_dir(dir.path().join("subjects/Garden")).unwrap().count(), 2);
        assert!(!app.has_unsaved());
        // Keeping mine writes it over the version now on disk, as for a day.
        app.act([Action::NoteKeepMine]);
        assert_eq!(fs::read_to_string(pp(dir.path())).unwrap(), "Mine.\n");
    }
}

mod sorting {
    use crate::app::{Action, DiaryCraftApp, today};
    use diarycraft_engine::speed_list;
    use std::fs;

    /// A diary with the subject Garden, today on screen with two thoughts typed in the quick field.
    fn day_with_thoughts(dir: &std::path::Path, manual_save: bool) -> DiaryCraftApp {
        let mut app = DiaryCraftApp::for_tests(dir, manual_save);
        app.new_subject = "Garden".into();
        app.act([Action::MakeSubject, Action::BackToDays]);
        for typed in ["roses: prune in March @garden", "call the agency"] {
            app.thought = typed.into();
            app.act([Action::Capture]);
        }
        app
    }

    fn day_path(dir: &std::path::Path) -> std::path::PathBuf {
        let date = today();
        dir.join(date.format("%Y").to_string()).join(date.format("%m").to_string()).join(format!("{date}.md"))
    }

    #[test]
    fn the_form_starts_from_the_thoughts_subject_and_hint() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = day_with_thoughts(dir.path(), false);
        app.act([Action::StartSort(1)]);
        let form = app.sorting.as_ref().unwrap();
        assert_eq!((form.subject.as_str(), form.note.as_str()), ("Garden", "roses"));
        app.act([Action::CancelSort, Action::StartSort(2)]);
        let form = app.sorting.as_ref().unwrap();
        assert_eq!((form.subject.as_str(), form.note.as_str()), ("", "call the agency"));
    }

    #[test]
    fn sorting_writes_the_note_and_the_day_even_with_autosave_off() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = day_with_thoughts(dir.path(), true);
        // With autosave off the thoughts are only in the editor: sorting writes the day with them.
        assert!(app.has_unsaved());
        app.act([Action::StartSort(1), Action::DoSort]);
        assert!(app.sorting.is_none(), "{:?}", app.error);
        assert!(app.error.is_none());
        let note = fs::read_to_string(dir.path().join("subjects/Garden/roses.md")).unwrap();
        assert!(note.contains("prune in March"));
        let day = fs::read_to_string(day_path(dir.path())).unwrap();
        assert_eq!(app.page.as_ref().map(|p| p.text.as_str()), Some(day.as_str()));
        let items = speed_list::items(&day);
        assert_eq!(items.len(), 2);
        assert!(items.first().is_some_and(|i| i.sorted.is_some()));
        assert!(!app.has_unsaved());
        // The link of the sorted thought opens its note, and the note's link opens the day again.
        let note_file = dir.path().join("subjects/Garden/roses.md");
        app.act([Action::OpenPath(note_file)]);
        assert_eq!(app.note.as_ref().map(|n| n.note.name.as_str()), Some("roses"));
        app.act([Action::OpenPath(day_path(dir.path()))]);
        assert!(app.note.is_none());
        assert_eq!(app.page.as_ref().map(|p| p.loaded.date), Some(today()));
    }

    #[test]
    fn a_wrong_note_name_keeps_the_form_open_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = day_with_thoughts(dir.path(), false);
        app.advance(5.0);
        let before = fs::read_to_string(day_path(dir.path())).unwrap();
        app.act([Action::StartSort(2)]);
        if let Some(form) = &mut app.sorting {
            form.subject = "Garden".into();
            form.note = "a/b".into();
        }
        app.act([Action::DoSort]);
        assert!(app.sorting.is_some());
        assert!(app.error.is_some());
        assert_eq!(fs::read_to_string(day_path(dir.path())).unwrap(), before);
        assert_eq!(fs::read_dir(dir.path().join("subjects/Garden")).unwrap().count(), 1);
    }

    #[test]
    fn a_thought_changed_on_disk_while_the_form_is_open_is_not_sorted() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = day_with_thoughts(dir.path(), false);
        app.advance(5.0);
        app.act([Action::StartSort(1)]);
        // Another computer rewrote the day: thought 1 is another thought now.
        fs::write(day_path(dir.path()), "## Speed list\n\n1. something else\n").unwrap();
        app.advance(10.0);
        app.act([Action::DoSort]);
        assert!(app.sorting.is_none());
        assert!(app.error.is_some());
        assert_eq!(fs::read_dir(dir.path().join("subjects/Garden")).unwrap().count(), 1);
        assert_eq!(fs::read_to_string(day_path(dir.path())).unwrap(), "## Speed list\n\n1. something else\n");
    }

    #[test]
    fn leaving_the_diary_closes_the_form() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = day_with_thoughts(dir.path(), false);
        app.act([Action::StartSort(1)]);
        let other = tempfile::tempdir().unwrap();
        app.act([Action::Open(other.path().to_owned())]);
        assert!(app.sorting.is_none());
    }
}
