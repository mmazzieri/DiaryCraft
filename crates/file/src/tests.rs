use super::{Diary, Encoding, Error, META_DIR, Saved};
use chrono::NaiveDate;
use std::fs;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

#[test]
fn opening_an_empty_folder_creates_the_settings() {
    let dir = tempfile::tempdir().unwrap();
    let diary = Diary::open(dir.path()).unwrap();
    assert!(dir.path().join(META_DIR).join("config.json").is_file());
    assert_eq!(diary.dates().count(), 0);
}

#[test]
fn a_new_entry_is_written_under_year_and_month() {
    let dir = tempfile::tempdir().unwrap();
    let mut diary = Diary::open(dir.path()).unwrap();
    let date = d(2026, 11, 24);
    let loaded = diary.read(date).unwrap();
    assert_eq!(loaded.base, None);
    let saved = diary.save(&loaded, "Primo giorno.\n", "PC", "1").unwrap();
    assert!(matches!(saved, Saved::Written { .. }));
    let path = dir.path().join("2026").join("11").join("2026-11-24.md");
    assert_eq!(fs::read_to_string(&path).unwrap(), "Primo giorno.\n");
    assert!(diary.has_entry(date));
    assert_eq!(diary.read(date).unwrap().text, "Primo giorno.\n");
}

#[test]
fn a_blank_new_entry_creates_no_file() {
    let dir = tempfile::tempdir().unwrap();
    let mut diary = Diary::open(dir.path()).unwrap();
    let loaded = diary.read(d(2026, 11, 24)).unwrap();
    assert_eq!(diary.save(&loaded, "  \n", "PC", "1").unwrap(), Saved::Skipped);
    assert!(!dir.path().join("2026").exists());
}

#[test]
fn successive_saves_do_not_conflict_with_themselves() {
    let dir = tempfile::tempdir().unwrap();
    let mut diary = Diary::open(dir.path()).unwrap();
    let mut loaded = diary.read(d(2026, 11, 24)).unwrap();
    for text in ["a", "ab", "abc"] {
        match diary.save(&loaded, text, "PC", "1").unwrap() {
            Saved::Written { base, path } => loaded.written(base, path),
            other => panic!("unexpected {other:?}"),
        }
    }
    assert_eq!(diary.read(d(2026, 11, 24)).unwrap().text, "abc");
    assert!(diary.conflict_copies().is_empty());
}

#[test]
fn a_file_changed_elsewhere_is_never_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let mut diary = Diary::open(dir.path()).unwrap();
    let date = d(2026, 11, 24);
    let loaded = diary.read(date).unwrap();
    let Saved::Written { base, .. } = diary.save(&loaded, "mine", "PC", "1").unwrap() else { panic!() };
    let loaded = super::Loaded { base: Some(base), ..diary.read(date).unwrap() };
    // Another computer writes through the sync client.
    fs::write(&loaded.path, "theirs").unwrap();
    let saved = diary.save(&loaded, "mine, edited", "P18B0", "20261124-1530").unwrap();
    let Saved::Conflict { copy, disk } = saved else { panic!("expected a conflict") };
    assert_eq!(fs::read_to_string(&loaded.path).unwrap(), "theirs");
    assert_eq!(fs::read_to_string(&copy).unwrap(), "mine, edited");
    assert_eq!(disk.text, "theirs");
    assert!(copy.file_name().unwrap().to_string_lossy().contains("conflict P18B0"));
    assert_eq!(diary.conflict_copies().len(), 1);
    // A second conflict in the same minute gets its own copy.
    let again = diary.save(&loaded, "mine, again", "P18B0", "20261124-1530").unwrap();
    let Saved::Conflict { copy: second, .. } = again else { panic!() };
    assert_ne!(copy, second);
    assert_eq!(fs::read_to_string(&copy).unwrap(), "mine, edited");
}

#[test]
fn a_file_created_elsewhere_for_a_new_day_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let mut diary = Diary::open(dir.path()).unwrap();
    let date = d(2026, 11, 24);
    let loaded = diary.read(date).unwrap();
    fs::create_dir_all(dir.path().join("2026/11")).unwrap();
    fs::write(&loaded.path, "theirs").unwrap();
    let saved = diary.save(&loaded, "mine", "PC", "1").unwrap();
    assert!(matches!(saved, Saved::Conflict { .. }));
    assert_eq!(fs::read_to_string(&loaded.path).unwrap(), "theirs");
}

#[test]
fn legacy_entries_are_read_and_become_markdown_at_their_first_save() {
    let dir = tempfile::tempdir().unwrap();
    let month = dir.path().join("2014").join("12");
    fs::create_dir_all(&month).unwrap();
    // Windows-1252: "perché" with é = 0xE9, and a euro sign 0x80.
    fs::write(month.join("16.txt"), b"perch\xE9 \x80").unwrap();
    fs::write(month.join("20141217.txt"), "compact").unwrap();
    fs::write(month.join("note.txt"), "not an entry").unwrap();
    let mut diary = Diary::open(dir.path()).unwrap();
    assert_eq!(diary.dates().collect::<Vec<_>>(), vec![d(2014, 12, 16), d(2014, 12, 17)]);
    let mut loaded = diary.read(d(2014, 12, 16)).unwrap();
    assert_eq!(loaded.text, "perché €");
    assert_eq!(loaded.encoding, Encoding::Windows1252);
    let Saved::Written { base, path } = diary.save(&loaded, "perché € ok", "PC", "1").unwrap() else { panic!() };
    let md = month.join("2014-12-16.md");
    assert_eq!(path, md);
    assert_eq!(fs::read_to_string(&md).unwrap(), "perché € ok");
    assert!(!month.join("16.txt").exists());
    assert!(diary.conflict_copies().is_empty());
    loaded.written(base, path);
    assert_eq!(loaded.encoding, Encoding::Utf8);
    // The next save goes to the Markdown file without seeing a conflict.
    let Saved::Written { path, .. } = diary.save(&loaded, "again", "PC", "2").unwrap() else { panic!() };
    assert_eq!(path, md);
    assert_eq!(fs::read_to_string(&md).unwrap(), "again");
    // An entry nobody edits stays as it is.
    assert_eq!(fs::read_to_string(month.join("20141217.txt")).unwrap(), "compact");
    assert_eq!(fs::read_to_string(month.join("note.txt")).unwrap(), "not an entry");
}

#[test]
fn a_legacy_entry_changed_elsewhere_is_not_moved() {
    let dir = tempfile::tempdir().unwrap();
    let month = dir.path().join("2014").join("12");
    fs::create_dir_all(&month).unwrap();
    fs::write(month.join("20141216.txt"), "first").unwrap();
    let mut diary = Diary::open(dir.path()).unwrap();
    let loaded = diary.read(d(2014, 12, 16)).unwrap();
    fs::write(month.join("20141216.txt"), "theirs").unwrap();
    let Saved::Conflict { copy, disk } = diary.save(&loaded, "mine", "PC", "1").unwrap() else { panic!() };
    assert_eq!(fs::read_to_string(month.join("20141216.txt")).unwrap(), "theirs");
    assert_eq!(fs::read_to_string(copy).unwrap(), "mine");
    assert_eq!(disk.text, "theirs");
    assert!(!month.join("2014-12-16.md").exists());
}

#[test]
fn a_markdown_entry_that_appeared_meanwhile_is_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let month = dir.path().join("2014").join("12");
    fs::create_dir_all(&month).unwrap();
    fs::write(month.join("16.txt"), "old").unwrap();
    let mut diary = Diary::open(dir.path()).unwrap();
    let loaded = diary.read(d(2014, 12, 16)).unwrap();
    fs::write(month.join("2014-12-16.md"), "from the other computer").unwrap();
    let Saved::Written { path, .. } = diary.save(&loaded, "mine", "PC", "1").unwrap() else { panic!() };
    assert_eq!(path, month.join("16.txt"));
    assert_eq!(fs::read_to_string(month.join("16.txt")).unwrap(), "mine");
    assert_eq!(fs::read_to_string(month.join("2014-12-16.md")).unwrap(), "from the other computer");
}

#[test]
fn a_byte_order_mark_survives_the_move_to_markdown() {
    let dir = tempfile::tempdir().unwrap();
    let month = dir.path().join("2014").join("12");
    fs::create_dir_all(&month).unwrap();
    fs::write(month.join("16.txt"), b"\xEF\xBB\xBFciao").unwrap();
    let mut diary = Diary::open(dir.path()).unwrap();
    let loaded = diary.read(d(2014, 12, 16)).unwrap();
    diary.save(&loaded, "ciao!", "PC", "1").unwrap();
    assert_eq!(fs::read(month.join("2014-12-16.md")).unwrap(), b"\xEF\xBB\xBFciao!");
    assert!(!month.join("16.txt").exists());
}

#[test]
fn the_standard_name_wins_over_a_legacy_one() {
    let dir = tempfile::tempdir().unwrap();
    let month = dir.path().join("2014").join("12");
    fs::create_dir_all(&month).unwrap();
    fs::write(month.join("16.txt"), "old").unwrap();
    fs::write(month.join("2014-12-16.md"), "new").unwrap();
    let diary = Diary::open(dir.path()).unwrap();
    assert_eq!(diary.read(d(2014, 12, 16)).unwrap().text, "new");
    // The hidden plain-text file is listed with the conflict copies, so its text stays in sight.
    assert_eq!(diary.conflict_copies(), &[(d(2014, 12, 16), month.join("16.txt"))]);
}

#[test]
fn a_byte_order_mark_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let month = dir.path().join("2026").join("01");
    fs::create_dir_all(&month).unwrap();
    fs::write(month.join("2026-01-02.md"), b"\xEF\xBB\xBFciao").unwrap();
    let mut diary = Diary::open(dir.path()).unwrap();
    let loaded = diary.read(d(2026, 1, 2)).unwrap();
    assert_eq!(loaded.text, "ciao");
    diary.save(&loaded, "ciao!", "PC", "1").unwrap();
    assert_eq!(fs::read(month.join("2026-01-02.md")).unwrap(), b"\xEF\xBB\xBFciao!");
}

#[test]
fn a_newer_format_is_refused_and_unknown_keys_survive() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join(META_DIR)).unwrap();
    let config = dir.path().join(META_DIR).join("config.json");
    fs::write(&config, r#"{"format":"diarycraft","formatVersion":9}"#).unwrap();
    assert!(matches!(Diary::open(dir.path()), Err(Error::TooNew { found: 9 })));
    fs::write(&config, r#"{"format":"diarycraft","formatVersion":1,"future":true}"#).unwrap();
    let diary = Diary::open(dir.path()).unwrap();
    assert!(diary.config().extra.contains_key("future"));
    fs::write(&config, "not json").unwrap();
    assert!(matches!(Diary::open(dir.path()), Err(Error::Config { .. })));
}

#[test]
fn search_reads_every_entry_and_attachments_are_numbered() {
    let dir = tempfile::tempdir().unwrap();
    let mut diary = Diary::open(dir.path()).unwrap();
    for (day, text) in [(1, "uno"), (2, "due")] {
        let loaded = diary.read(d(2026, 3, day)).unwrap();
        diary.save(&loaded, text, "PC", "1").unwrap();
    }
    let all = diary.load_all();
    assert_eq!(all.len(), 2);
    let source = dir.path().join("foto.jpg");
    fs::write(&source, "img").unwrap();
    let first = diary.attach(d(2026, 3, 1), &source).unwrap();
    let second = diary.attach(d(2026, 3, 1), &source).unwrap();
    assert_ne!(first, second);
    assert!(second.ends_with("2026/03/2026-03-01/foto (2).jpg"));
    assert_eq!(diary.attachments(d(2026, 3, 1)).len(), 2);
    // The attachments folder is not mistaken for an entry.
    diary.scan().unwrap();
    assert_eq!(diary.dates().count(), 2);
}

#[test]
fn opening_a_file_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("x.md");
    fs::write(&file, "x").unwrap();
    assert!(matches!(Diary::open(&file), Err(Error::NotAFolder(_))));
}

#[test]
fn the_first_day_of_the_week_keeps_what_another_computer_wrote() {
    use diarycraft_model::WeekStart;
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join(META_DIR).join("config.json");
    let mut mine = Diary::open(dir.path()).unwrap();
    // Another computer adds a setting after this one opened the diary.
    fs::write(&config, r#"{"format":"diarycraft","formatVersion":1,"future":true}"#).unwrap();
    mine.set_week_start(WeekStart::Sunday).unwrap();
    let other = Diary::open(dir.path()).unwrap();
    assert_eq!(other.config().week_start(), WeekStart::Sunday);
    assert!(other.config().extra.contains_key("future"));
    // A settings file that cannot be read is never written over.
    fs::write(&config, "not json").unwrap();
    assert!(matches!(mine.set_week_start(WeekStart::Monday), Err(Error::Config { .. })));
    assert_eq!(fs::read_to_string(&config).unwrap(), "not json");
    assert!(matches!(mine.reload_config(), Err(Error::Config { .. })));
    assert_eq!(mine.config().week_start(), WeekStart::Sunday);
}

mod subjects {
    use super::super::{Diary, Error, Note, NoteSaved};
    use diarycraft_engine::subject::{ENGLISH, PP};
    use std::fs;

    fn page(name: &str) -> String {
        ENGLISH.page(name)
    }

    #[test]
    fn a_subject_is_a_folder_with_its_purpose_page_and_is_not_an_entry() {
        let dir = tempfile::tempdir().unwrap();
        let mut diary = Diary::open(dir.path()).unwrap();
        let made = diary.create_subject("  Writing   maps ", page).unwrap();
        assert!(made.created);
        assert_eq!(made.name, "Writing maps");
        let pp = dir.path().join("subjects").join("Writing maps").join("P&P.md");
        assert!(fs::read_to_string(&pp).unwrap().starts_with("# Writing maps\n"));
        diary.scan().unwrap();
        assert_eq!(diary.dates().count(), 0);
        assert!(diary.conflict_copies().is_empty());
        assert_eq!(diary.subjects().unwrap(), ["Writing maps"]);
        assert_eq!(diary.notes("writing MAPS").unwrap(), [PP]);
    }

    #[test]
    fn making_a_subject_again_in_another_case_leaves_it_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let diary = Diary::open(dir.path()).unwrap();
        diary.create_subject("Books", page).unwrap();
        let pp = dir.path().join("subjects").join("Books").join("P&P.md");
        fs::write(&pp, "mine").unwrap();
        let again = diary.create_subject("books", page).unwrap();
        assert!(!again.created);
        assert_eq!(again.name, "Books");
        assert_eq!(fs::read_to_string(&pp).unwrap(), "mine");
        assert_eq!(diary.subjects().unwrap().len(), 1);
        // A subject left without its page gets it when it is made again.
        fs::create_dir_all(dir.path().join("subjects/Empty")).unwrap();
        assert!(!diary.create_subject("empty", page).unwrap().created);
        assert!(dir.path().join("subjects/Empty/P&P.md").is_file());
        // A page named in another case is the page, and is left alone.
        fs::create_dir_all(dir.path().join("subjects/Lower")).unwrap();
        fs::write(dir.path().join("subjects/Lower/p&p.md"), "mine").unwrap();
        diary.create_subject("Lower", page).unwrap();
        assert_eq!(diary.notes("Lower").unwrap().len(), 1);
        assert_eq!(diary.read_note("Lower", PP).unwrap().text, "mine");
    }

    #[test]
    fn names_that_are_not_safe_file_names_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let diary = Diary::open(dir.path()).unwrap();
        for bad in ["", "  ", "a/b", "..", "x.", "CON", "nul.txt", "a:b", "bell\u{7}", &"x".repeat(65)] {
            assert!(matches!(diary.create_subject(bad, page), Err(Error::BadName { .. })), "{bad:?}");
        }
        assert!(matches!(diary.read_note("../..", PP), Err(Error::BadName { .. })));
        diary.create_subject("Ok", page).unwrap();
        assert!(matches!(diary.read_note("Ok", "../../2026/11/2026-11-24"), Err(Error::BadName { .. })));
        assert!(matches!(diary.read_note("Missing", PP), Err(Error::NoSubject(_))));
        assert!(!dir.path().join("2026").exists());
    }

    #[test]
    fn notes_are_written_read_and_listed_after_the_purpose_page() {
        let dir = tempfile::tempdir().unwrap();
        let diary = Diary::open(dir.path()).unwrap();
        diary.create_subject("Garden", page).unwrap();
        let note = diary.read_note("Garden", "Roses").unwrap();
        assert_eq!(note.base, None);
        assert_eq!(diary.save_note(&note, " \n", "PC", "1").unwrap(), NoteSaved::Skipped);
        assert!(matches!(diary.save_note(&note, "Prune in March.\n", "PC", "1").unwrap(), NoteSaved::Written { .. }));
        diary.create_subject("Garden", page).unwrap();
        fs::write(dir.path().join("subjects/Garden/.hidden.md"), "x").unwrap();
        fs::write(dir.path().join("subjects/Garden/image.png"), "x").unwrap();
        fs::write(dir.path().join("subjects/Garden/apple.md"), "x").unwrap();
        assert_eq!(diary.notes("Garden").unwrap(), [PP, "apple", "Roses"]);
        assert_eq!(diary.read_note("Garden", "roses").unwrap().text, "Prune in March.\n");
    }

    #[test]
    fn a_note_changed_on_disk_is_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let diary = Diary::open(dir.path()).unwrap();
        diary.create_subject("Garden", page).unwrap();
        let note = diary.read_note("Garden", PP).unwrap();
        fs::write(&note.path, "from the other computer").unwrap();
        let NoteSaved::Conflict { copy, disk } = diary.save_note(&note, "mine", "PC", "1").unwrap() else {
            panic!("expected a conflict");
        };
        assert_eq!(fs::read_to_string(&note.path).unwrap(), "from the other computer");
        assert_eq!(fs::read_to_string(&copy).unwrap(), "mine");
        assert_eq!(disk.text, "from the other computer");
        // The copy is listed with the notes, and a second conflict gets a name of its own.
        assert!(diary.notes("Garden").unwrap().iter().any(|n| diarycraft_engine::subject::is_conflict_copy(n)));
        let NoteSaved::Conflict { copy: second, .. } = diary.save_note(&note, "again", "PC", "1").unwrap() else {
            panic!("expected a conflict");
        };
        assert_ne!(copy, second);
        assert_eq!(fs::read_to_string(&copy).unwrap(), "mine");
    }

    #[test]
    fn a_note_keeps_its_file_as_named_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let diary = Diary::open(dir.path()).unwrap();
        diary.create_subject("Garden", page).unwrap();
        let upper = dir.path().join("subjects/Garden/Roses.MD");
        fs::write(&upper, "From another program.\n").unwrap();
        let note = diary.read_note("Garden", "roses").unwrap();
        assert_eq!(note.text, "From another program.\n");
        assert!(matches!(diary.save_note(&note, "Mine.\n", "PC", "1").unwrap(), NoteSaved::Written { .. }));
        assert_eq!(fs::read_to_string(&upper).unwrap(), "Mine.\n");
        assert_eq!(diary.notes("Garden").unwrap(), [PP, "Roses"]);
    }

    #[test]
    fn hidden_names_are_refused_and_long_notes_keep_their_conflict_copy_listed() {
        let dir = tempfile::tempdir().unwrap();
        let diary = Diary::open(dir.path()).unwrap();
        diary.create_subject("Garden", page).unwrap();
        assert!(matches!(diary.read_note("Garden", ".draft"), Err(Error::BadName { .. })));
        assert!(matches!(diary.create_subject(".hidden", page), Err(Error::BadName { .. })));
        let long = "n".repeat(64);
        let note = diary.read_note("Garden", &long).unwrap();
        diary.save_note(&note, "first", "PC", "1").unwrap();
        let note = Note { base: None, ..diary.read_note("Garden", &long).unwrap() };
        let NoteSaved::Conflict { copy, .. } =
            diary.save_note(&note, "second", "A very long computer name indeed", "20261128-235959-12").unwrap()
        else {
            panic!("expected a conflict");
        };
        let listed = diary.notes("Garden").unwrap();
        let name = copy.file_stem().unwrap().to_str().unwrap();
        assert!(listed.iter().any(|n| n == name), "{name} not in {listed:?}");
        assert_eq!(diary.read_note("Garden", name).unwrap().text, "second");
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_the_subjects_folder_is_never_followed_to_make_a_subject() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let diary = Diary::open(dir.path()).unwrap();
        fs::create_dir_all(dir.path().join("subjects")).unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join("subjects/Link")).unwrap();
        assert!(diary.create_subject("Link", page).is_err());
        assert!(!outside.path().join("P&P.md").exists());
    }
}

mod sorting {
    use super::super::{Diary, Error, Saved, Sort, Sorting};
    use super::d;
    use diarycraft_engine::speed_list::{self, NotSorted};
    use diarycraft_engine::subject::ENGLISH;
    use std::fs;

    const DAY: &str = "Morning.\n\n## Speed list\n\n1. **roses** prune in March @garden\n2. call the agency\n";

    fn diary_with_a_day() -> (tempfile::TempDir, Diary) {
        let dir = tempfile::tempdir().unwrap();
        let mut diary = Diary::open(dir.path()).unwrap();
        let loaded = diary.read(d(2026, 11, 29)).unwrap();
        diary.save(&loaded, DAY, "PC", "1").unwrap();
        diary.create_subject("Garden", |n| ENGLISH.page(n)).unwrap();
        (dir, diary)
    }

    fn sort<'a>(number: u64, subject: &'a str, note: Option<&'a str>) -> Sort<'a> {
        Sort { number, subject, note }
    }

    #[test]
    fn a_thought_goes_to_its_note_and_its_line_stays_marked() {
        let (dir, mut diary) = diary_with_a_day();
        let loaded = diary.read(d(2026, 11, 29)).unwrap();
        let Sorting::Done(done) =
            diary.sort_thought(&loaded, &loaded.text, sort(1, "garden", None), "PC", "2").unwrap()
        else {
            panic!("not sorted")
        };
        assert!(done.created);
        assert!(matches!(done.day, Saved::Written { .. }));
        // The note is named after the hint, in the subject's folder as it is on disk.
        let note = fs::read_to_string(dir.path().join("subjects/Garden/roses.md")).unwrap();
        assert_eq!(note, "# roses\n\n- **roses** prune in March ([2026-11-29](<../../2026/11/2026-11-29.md>))\n");
        assert_eq!(done.note.text, note);
        let day = diary.read(d(2026, 11, 29)).unwrap();
        let items = speed_list::items(&day.text);
        assert_eq!(items.len(), 2);
        let place = items.first().and_then(|i| i.sorted.clone()).unwrap();
        assert_eq!((place.subject.as_str(), place.note.as_str()), ("Garden", "roses"));
        assert!(day.text.starts_with("Morning.\n\n## Speed list\n\n1. **roses** prune in March @garden \u{2192} "));
        // A second thought joins the same note's list.
        diary.sort_thought(&day, &day.text, sort(2, "Garden", Some(" roses ")), "PC", "3").unwrap();
        let note = fs::read_to_string(dir.path().join("subjects/Garden/roses.md")).unwrap();
        assert!(note.ends_with(")\n- call the agency ([2026-11-29](<../../2026/11/2026-11-29.md>))\n"), "{note}");
    }

    #[test]
    fn nothing_is_written_when_the_thought_cannot_be_sorted() {
        let (dir, mut diary) = diary_with_a_day();
        let loaded = diary.read(d(2026, 11, 29)).unwrap();
        let err = |r| match r {
            Err(e) => e,
            Ok(_) => panic!("sorted"),
        };
        assert!(matches!(
            err(diary.sort_thought(&loaded, &loaded.text, sort(7, "Garden", None), "PC", "2")),
            Error::NotSorted { number: 7, reason: NotSorted::NoThought }
        ));
        assert!(matches!(
            err(diary.sort_thought(&loaded, &loaded.text, sort(1, "Kitchen", None), "PC", "2")),
            Error::NoSubject(_)
        ));
        assert!(matches!(
            err(diary.sort_thought(&loaded, &loaded.text, sort(1, "Garden", Some("a/b")), "PC", "2")),
            Error::BadName { .. }
        ));
        // The day changed on disk since it was read: the caller still has its text.
        fs::write(&loaded.path, "Changed elsewhere.\n").unwrap();
        assert!(matches!(
            err(diary.sort_thought(&loaded, &loaded.text, sort(1, "Garden", None), "PC", "2")),
            Error::DayChanged(_)
        ));
        assert_eq!(diary.notes("Garden").unwrap(), ["P&P"]);
        assert_eq!(fs::read_to_string(&loaded.path).unwrap(), "Changed elsewhere.\n");
        let _ = dir;
    }

    #[test]
    fn a_sorted_thought_is_not_sorted_again() {
        let (_dir, mut diary) = diary_with_a_day();
        let loaded = diary.read(d(2026, 11, 29)).unwrap();
        diary.sort_thought(&loaded, &loaded.text, sort(1, "Garden", None), "PC", "2").unwrap();
        let day = diary.read(d(2026, 11, 29)).unwrap();
        let again = diary.sort_thought(&day, &day.text, sort(1, "Garden", Some("Other")), "PC", "3");
        assert!(matches!(again, Err(Error::NotSorted { reason: NotSorted::AlreadySorted, .. })));
        assert_eq!(diary.notes("Garden").unwrap(), ["P&P", "roses"]);
    }

    #[test]
    fn the_unsaved_text_of_the_editor_is_what_is_marked_and_written() {
        let (_dir, mut diary) = diary_with_a_day();
        let loaded = diary.read(d(2026, 11, 29)).unwrap();
        let edited = format!("{DAY}3. a thought typed in the editor\n");
        diary.sort_thought(&loaded, &edited, sort(3, "Garden", Some("Typed")), "PC", "2").unwrap();
        let day = diary.read(d(2026, 11, 29)).unwrap();
        assert!(day.text.contains("3. a thought typed in the editor \u{2192} [Garden \u{203a} Typed]"));
    }

    #[test]
    fn a_thought_already_in_its_note_from_an_earlier_try_is_not_added_again() {
        let (dir, mut diary) = diary_with_a_day();
        // An earlier try wrote the note and then could not write the day.
        let line = "- **roses** prune in March ([2026-11-29](<../../2026/11/2026-11-29.md>))";
        let note_file = dir.path().join("subjects/Garden/roses.md");
        fs::write(&note_file, format!("# roses\n\n{line}\n")).unwrap();
        let loaded = diary.read(d(2026, 11, 29)).unwrap();
        diary.sort_thought(&loaded, &loaded.text, sort(1, "Garden", None), "PC", "2").unwrap();
        let note = fs::read_to_string(&note_file).unwrap();
        assert_eq!(note.matches("prune in March").count(), 1, "{note}");
        let day = diary.read(d(2026, 11, 29)).unwrap();
        assert!(speed_list::items(&day.text).first().is_some_and(|i| i.sorted.is_some()));
    }

    #[test]
    fn the_link_names_the_note_file_as_it_is_on_disk() {
        let (dir, mut diary) = diary_with_a_day();
        fs::write(dir.path().join("subjects/Garden/Roses.MD"), "# Roses\n").unwrap();
        let loaded = diary.read(d(2026, 11, 29)).unwrap();
        diary.sort_thought(&loaded, &loaded.text, sort(1, "Garden", Some("roses")), "PC", "2").unwrap();
        let day = diary.read(d(2026, 11, 29)).unwrap();
        assert!(day.text.contains("(<../../subjects/Garden/Roses.MD>)"), "{}", day.text);
    }

    #[test]
    fn the_same_words_thought_twice_are_two_lines_of_the_note() {
        let dir = tempfile::tempdir().unwrap();
        let mut diary = Diary::open(dir.path()).unwrap();
        let loaded = diary.read(d(2026, 11, 29)).unwrap();
        diary.save(&loaded, "## Speed list\n\n1. water the roses\n2. water the roses\n", "PC", "1").unwrap();
        diary.create_subject("Garden", |n| ENGLISH.page(n)).unwrap();
        for number in [1, 2] {
            let day = diary.read(d(2026, 11, 29)).unwrap();
            diary.sort_thought(&day, &day.text, sort(number, "Garden", Some("Roses")), "PC", "2").unwrap();
        }
        let note = fs::read_to_string(dir.path().join("subjects/Garden/Roses.md")).unwrap();
        assert_eq!(note.matches("water the roses").count(), 2, "{note}");
    }

    #[test]
    fn the_same_words_with_and_without_a_subject_are_two_lines_of_the_note() {
        let dir = tempfile::tempdir().unwrap();
        let mut diary = Diary::open(dir.path()).unwrap();
        let loaded = diary.read(d(2026, 11, 29)).unwrap();
        diary.save(&loaded, "## Speed list\n\n1. water the roses @garden\n2. water the roses\n", "PC", "1").unwrap();
        diary.create_subject("Garden", |n| ENGLISH.page(n)).unwrap();
        for number in [1, 2] {
            let day = diary.read(d(2026, 11, 29)).unwrap();
            diary.sort_thought(&day, &day.text, sort(number, "Garden", Some("Roses")), "PC", "2").unwrap();
        }
        let note = fs::read_to_string(dir.path().join("subjects/Garden/Roses.md")).unwrap();
        assert_eq!(note.matches("water the roses").count(), 2, "{note}");
    }
}
