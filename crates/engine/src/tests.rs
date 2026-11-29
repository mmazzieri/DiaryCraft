use crate::calendar::{add_months, month_grid, week_days};
use crate::layout::{conflict_copy, conflict_name, parse, parts, year_month};
use crate::search::search;
use crate::text::{split_front_matter, title, word_count};
use chrono::{Datelike, NaiveDate, Weekday};
use diarycraft_model::Layout;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

#[test]
fn standard_names_round_trip() {
    let date = d(2026, 11, 24);
    assert_eq!(parts(date, Layout::Standard), ["2026".to_owned(), "11".to_owned(), "2026-11-24.md".to_owned()]);
    let r = parse(2026, 11, "2026-11-24.md").unwrap();
    assert_eq!((r.date, r.layout), (date, Layout::Standard));
    assert_eq!(parse(2026, 11, "2026-11-24.MD").unwrap().layout, Layout::Standard);
}

#[test]
fn legacy_names_are_read() {
    assert_eq!(parse(2014, 12, "16.txt").unwrap().date, d(2014, 12, 16));
    assert_eq!(parse(2014, 12, "16.txt").unwrap().layout, Layout::LegacyDay);
    assert_eq!(parse(2014, 12, "20141216.txt").unwrap().layout, Layout::LegacyCompact);
    assert_eq!(parts(d(2014, 12, 6), Layout::LegacyDay)[2], "06.txt");
    assert_eq!(parts(d(2014, 12, 6), Layout::LegacyCompact)[2], "20141206.txt");
}

#[test]
fn names_that_are_not_entries() {
    assert!(parse(2026, 11, "2026-12-01.md").is_none(), "wrong month folder");
    assert!(parse(2026, 2, "30.txt").is_none(), "no such day");
    assert!(parse(2026, 11, "notes.md").is_none());
    assert!(parse(2026, 11, "2026-11-24 (1).md").is_none());
    assert!(parse(2026, 11, "+0026-11-24.md").is_none());
    assert!(parse(2026, 11, "2026-11-24").is_none());
    assert!(parse(2026, 11, "é.txt").is_none());
    assert!(year_month("2026", "13").is_none());
    assert!(year_month("26", "11").is_none());
    assert_eq!(year_month("2026", "02"), Some((2026, 2)));
}

#[test]
fn conflict_copies_are_recognised() {
    assert_eq!(conflict_copy(2026, 11, "2026-11-24 (1).md"), Some(d(2026, 11, 24)));
    assert_eq!(conflict_copy(2026, 11, "2026-11-24-PC.md"), Some(d(2026, 11, 24)));
    let ours = conflict_name(d(2026, 11, 24), "P18B0", "20261124-1530");
    assert_eq!(ours, "2026-11-24 (conflict P18B0 20261124-1530).md");
    assert_eq!(conflict_copy(2026, 11, &ours), Some(d(2026, 11, 24)));
    assert!(conflict_copy(2026, 11, "2026-11-24.md").is_none());
    assert!(conflict_copy(2026, 11, "2026-11-245.md").is_none());
    assert_eq!(conflict_name(d(2026, 1, 2), "../\\::", "x"), "2026-01-02 (conflict DiaryCraft x).md");
}

#[test]
fn front_matter_is_split() {
    let (front, body) = split_front_matter("---\nmood: good\n---\nHello\n");
    assert_eq!(front, Some("mood: good\n"));
    assert_eq!(body, "Hello\n");
    assert_eq!(split_front_matter("--- not front\ntext").0, None);
    assert_eq!(split_front_matter("---\nunclosed").0, None);
    assert_eq!(word_count("---\nmood: good\n---\nOggi ho scritto, finalmente - tre parole"), 6);
    assert_eq!(title("\n\n# Titolo del giorno\nresto", 40), "Titolo del giorno");
    assert_eq!(title("una riga molto lunga davvero", 10), "una riga …");
}

#[test]
fn search_finds_every_word_ignoring_case() {
    let entries = [(d(2026, 11, 23), "Pranzo con Lucia.\nPoi lavoro."), (d(2026, 11, 24), "LUCIA ha chiamato")];
    let hits = search(entries.iter().map(|(d, t)| (*d, *t)), "lucia");
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].date, d(2026, 11, 24), "newest first");
    let hits = search(entries.iter().map(|(d, t)| (*d, *t)), "lucia lavoro");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].snippet, "Pranzo con Lucia.");
    assert!(search(entries.iter().map(|(d, t)| (*d, *t)), "   ").is_empty());
}

#[test]
fn search_is_safe_with_multibyte_text() {
    let entries = [(d(2026, 1, 1), "İstanbul ß straße ẞ")];
    let hits = search(entries.iter().map(|(d, t)| (*d, *t)), "STRASSE");
    assert!(hits.is_empty());
    let hits = search(entries.iter().map(|(d, t)| (*d, *t)), "straße");
    assert_eq!(hits.len(), 1);
}

#[test]
fn month_grid_starts_on_monday() {
    let grid = month_grid(d(2026, 11, 24), Weekday::Mon);
    // 1 November 2026 is a Sunday.
    assert_eq!(grid[0][6], Some(d(2026, 11, 1)));
    assert_eq!(grid[0][0], None);
    assert_eq!(grid[5][0], Some(d(2026, 11, 30)));
    let days = grid.iter().flatten().flatten().count();
    assert_eq!(days, 30);
    assert_eq!(add_months(d(2026, 1, 31), 1), d(2026, 2, 28));
    assert_eq!(add_months(d(2026, 1, 31), -1), d(2025, 12, 31));
}

#[test]
fn month_grid_follows_the_first_day_of_the_week() {
    // November 2026 begins on a Sunday: the first cell with weeks from Sunday.
    let grid = month_grid(d(2026, 11, 24), Weekday::Sun);
    assert_eq!(grid[0][0], Some(d(2026, 11, 1)));
    assert_eq!(week_days(Weekday::Sun)[0], Weekday::Sun);
    // Each column holds one weekday, the header's, in every month of a year.
    for start in [Weekday::Mon, Weekday::Sun] {
        let header = week_days(start);
        for month in 1..=12 {
            let grid = month_grid(d(2027, month, 1), start);
            let length = (add_months(d(2027, month, 1), 1) - d(2027, month, 1)).num_days();
            assert_eq!(grid.iter().flatten().flatten().count() as i64, length);
            for week in grid {
                for (cell, wd) in week.iter().zip(header) {
                    assert!(cell.is_none_or(|day| day.weekday() == wd));
                }
            }
        }
    }
}

mod markdown {
    use crate::markdown::{Mark, highlight};

    /// The marked pieces of a text, without the plain ones.
    fn marked(text: &str) -> Vec<(&str, Mark)> {
        highlight(text).into_iter().filter(|s| s.mark != Mark::Plain).map(|s| (&text[s.range], s.mark)).collect()
    }

    fn assert_covers(text: &str) {
        let spans = highlight(text);
        let mut end = 0;
        for s in &spans {
            assert_eq!(s.range.start, end, "gap or overlap in {text:?}: {spans:?}");
            assert!(s.range.start < s.range.end, "empty span in {text:?}");
            assert!(text.is_char_boundary(s.range.start) && text.is_char_boundary(s.range.end));
            end = s.range.end;
        }
        assert_eq!(end, text.len(), "{text:?} not covered: {spans:?}");
    }

    #[test]
    fn headings_emphasis_and_code() {
        assert_eq!(marked("# Oggi\n"), vec![("#", Mark::Syntax), (" Oggi\n", Mark::Heading(1))]);
        assert_eq!(marked("### Tre"), vec![("###", Mark::Syntax), (" Tre", Mark::Heading(3))]);
        assert_eq!(marked("#hashtag"), vec![]);
        assert_eq!(
            marked("un **grande** giorno"),
            vec![("**", Mark::Syntax), ("grande", Mark::Strong), ("**", Mark::Syntax)]
        );
        assert_eq!(marked("_piano_"), vec![("_", Mark::Syntax), ("piano", Mark::Emphasis), ("_", Mark::Syntax)]);
        assert_eq!(marked("snake_case_name"), vec![]);
        assert_eq!(marked("2 * 3 * 4"), vec![]);
        assert_eq!(marked("usa `cargo test` ora"), vec![("`cargo test`", Mark::Code)]);
        assert_eq!(marked("``a ` b``"), vec![("``a ` b``", Mark::Code)]);
    }

    #[test]
    fn links_and_addresses() {
        assert_eq!(
            marked("vedi [foto](2026-11-24/a.jpg)."),
            vec![
                ("[", Mark::Syntax),
                ("foto", Mark::Link),
                ("](", Mark::Syntax),
                ("2026-11-24/a.jpg", Mark::Url),
                (")", Mark::Syntax)
            ]
        );
        assert_eq!(marked("![x](y)")[0], ("![", Mark::Syntax));
        assert_eq!(marked("sito https://example.org/a."), vec![("https://example.org/a", Mark::Url)]);
        assert_eq!(
            marked("<https://example.org>"),
            vec![("<", Mark::Syntax), ("https://example.org", Mark::Url), (">", Mark::Syntax)]
        );
        assert_eq!(marked("[non chiuso"), vec![]);
    }

    #[test]
    fn blocks() {
        assert_eq!(marked("- uno\n"), vec![("- ", Mark::ListMarker)]);
        assert_eq!(marked("12. dodici"), vec![("12. ", Mark::ListMarker)]);
        assert_eq!(marked("- [x] fatto"), vec![("- [x] ", Mark::ListMarker)]);
        assert_eq!(marked("> detto\n"), vec![("> ", Mark::Syntax), ("detto\n", Mark::Quote)]);
        assert_eq!(marked("***\n"), vec![("***\n", Mark::Rule)]);
        assert_eq!(marked("- - -"), vec![("- - -", Mark::Rule)]);
        let fenced = "prima\n```rust\nlet a = *b*;\n```\ndopo *x*";
        assert_eq!(
            marked(fenced),
            vec![
                ("```rust\nlet a = *b*;\n```\n", Mark::CodeBlock),
                ("*", Mark::Syntax),
                ("x", Mark::Emphasis),
                ("*", Mark::Syntax)
            ]
        );
        // An unclosed fence runs to the end, as in CommonMark.
        assert_eq!(marked("~~~\n# no"), vec![("~~~\n# no", Mark::CodeBlock)]);
    }

    #[test]
    fn front_matter_is_one_span_and_rules_after_it_are_rules() {
        let text = "---\nluogo: Macerata\n---\n# Titolo\n---\n";
        assert_eq!(
            marked(text),
            vec![
                ("---\nluogo: Macerata\n---\n", Mark::FrontMatter),
                ("#", Mark::Syntax),
                (" Titolo\n", Mark::Heading(1)),
                ("---\n", Mark::Rule)
            ]
        );
    }

    #[test]
    fn any_text_is_covered_on_character_boundaries() {
        for text in [
            "",
            "\n",
            "è",
            "**",
            "*è*",
            "_é_x",
            "[",
            "[]()",
            "![",
            "`",
            "<",
            "<a:>",
            "#",
            "> ",
            "-",
            "1.",
            "- [",
            "http://",
            "€**€**€",
            "a\r\nb\r\n",
        ] {
            assert_covers(text);
        }
        // Pseudo-random texts from pieces that start marks, with multi-byte letters among them.
        let pieces = [
            "*", "**", "_", "`", "``", "[", "]", "(", ")", "!", "<", ">", "#", "-", " ", "\n", "è", "€", "a", "1.",
            "http://x", "~~~", "```", "---\n",
        ];
        let mut seed: u64 = 0x2026_1124;
        for _ in 0..3000 {
            let mut text = String::new();
            for _ in 0..(seed % 40) {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                text.push_str(pieces[(seed >> 33) as usize % pieces.len()]);
            }
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            assert_covers(&text);
        }
    }
}

#[test]
fn links_of_the_formatted_view() {
    use crate::markdown::{LinkTarget, link_target};
    let day: Vec<String> = ["2026", "11"].map(str::to_owned).to_vec();
    let link = |d: &str| link_target(d, &day);
    let rel = |p: &[&str]| Some(LinkTarget::Relative(p.iter().map(|s| (*s).to_owned()).collect()));
    assert_eq!(link("2026-11-24/foto mare.jpg"), rel(&["2026", "11", "2026-11-24", "foto mare.jpg"]));
    assert_eq!(link("2026-11-24/foto%20mare.jpg"), rel(&["2026", "11", "2026-11-24", "foto mare.jpg"]));
    assert_eq!(link("./a.pdf#page=2"), rel(&["2026", "11", "a.pdf"]));
    // A day links its notes, and a note its days, through the diary's folder.
    assert_eq!(
        link("<../../subjects/Garden/P%26P.md>".trim_matches(['<', '>'])),
        rel(&["subjects", "Garden", "P&P.md"])
    );
    assert_eq!(link("a/../../b"), rel(&["2026", "b"]));
    assert_eq!(link("https://example.org/x"), Some(LinkTarget::Web("https://example.org/x".into())));
    assert_eq!(link("mailto:a@example.org"), Some(LinkTarget::Web("mailto:a@example.org".into())));
    for nowhere in [
        "../../../segreto.txt",
        "a/../../../../b",
        "../..",
        "/etc/passwd",
        "\\\\server\\x",
        "file:///etc/passwd",
        "javascript:alert(1)",
        "C:\\x",
        "",
        "%ff",
        "%00",
    ] {
        assert_eq!(link(nowhere), None, "{nowhere}");
    }
}

mod speed_list {
    use crate::speed_list::{NotSorted, Place, Thought, add, items, link_to_note, mark_sorted, note_line, note_name};

    fn thought(hint: Option<&str>, text: &str, subject: Option<&str>) -> Thought {
        Thought { hint: hint.map(str::to_owned), text: text.to_owned(), subject: subject.map(str::to_owned) }
    }

    #[test]
    fn typed_hint_and_subject() {
        assert_eq!(
            Thought::parse("new house: call the agency @home"),
            Some(thought(Some("new house"), "call the agency", Some("home")))
        );
        assert_eq!(Thought::parse("  just   a thought "), Some(thought(None, "just a thought", None)));
        // Four words before a colon, a web address and a time are text, not hints.
        assert_eq!(Thought::parse("one two three four: x").map(|t| t.hint), Some(None));
        assert_eq!(Thought::parse("see https://example.org").map(|t| t.hint), Some(None));
        assert_eq!(Thought::parse("call at 10:30").map(|t| t.hint), Some(None));
        // An address ending the line is not a subject.
        assert_eq!(Thought::parse("write to a@example.org").map(|t| t.subject), Some(None));
        assert_eq!(Thought::parse("   "), None);
    }

    #[test]
    fn first_thought_adds_the_section_and_keeps_the_rest() {
        let (text, n) =
            add("---\nmood: good\n---\nA quiet day.\n", &thought(Some("book"), "reread maps", Some("writing")))
                .unwrap();
        assert_eq!(n, 1);
        assert!(text.starts_with("---\nmood: good\n---\nA quiet day.\n"));
        assert!(text.ends_with("## Speed list\n\n1. **book** reread maps @writing\n"));
        let (empty, _) = add("", &thought(None, "x", None)).unwrap();
        assert_eq!(empty, "## Speed list\n\n1. x\n");
    }

    #[test]
    fn next_thought_follows_the_last_and_takes_the_next_number() {
        let entry = "Morning.\n\n## Speed list\n\n1. a\n7. b\n\n## Evening\n\nTired.\n";
        let (text, n) = add(entry, &thought(None, "c", None)).unwrap();
        assert_eq!(n, 8);
        assert_eq!(text, "Morning.\n\n## Speed list\n\n1. a\n7. b\n8. c\n\n## Evening\n\nTired.\n");
        // A deeper heading belongs to the section; the thought goes after it, at the section's end.
        let nested = "# speed LIST\n1. a\n## note\nmore\n# Next\n";
        let (text, n) = add(nested, &thought(None, "b", None)).unwrap();
        assert_eq!(n, 2);
        assert_eq!(text, "# speed LIST\n1. a\n## note\nmore\n2. b\n# Next\n");
    }

    #[test]
    fn a_heading_alone_and_windows_line_ends() {
        let (text, _) = add("## Speed list\n## Then\n", &thought(None, "a", None)).unwrap();
        assert_eq!(text, "## Speed list\n\n1. a\n\n## Then\n");
        let (text, _) = add("## Speed list", &thought(None, "a", None)).unwrap();
        assert_eq!(text, "## Speed list\n\n1. a\n");
        let (text, _) = add("Day.\r\n", &thought(None, "a", None)).unwrap();
        assert_eq!(text, "Day.\r\n\r\n## Speed list\r\n\r\n1. a\r\n");
    }

    #[test]
    fn a_heading_inside_code_is_not_the_section() {
        let entry = "```\n## Speed list\n```\n";
        let (text, _) = add(entry, &thought(None, "a", None)).unwrap();
        assert!(text.starts_with(entry));
        assert_eq!(items(&text).len(), 1);
    }

    #[test]
    fn code_blocks_follow_commonmark_fences() {
        // A shorter fence does not close a longer one: the heading inside is code.
        let entry = "~~~~\n~~~\n## Speed list\nexample\n## Next\n~~~~\n";
        let (text, _) = add(entry, &thought(None, "a", None)).unwrap();
        assert!(text.starts_with(entry));
        // A numbered line inside code is neither a thought nor counted.
        let entry = "## Speed list\n1. real\n\n~~~\n99. example\n~~~\n";
        assert_eq!(items(entry).len(), 1);
        assert_eq!(add(entry, &thought(None, "b", None)).unwrap().1, 2);
    }

    #[test]
    fn existing_blanks_are_kept() {
        let (text, _) = add("Day.  \n\n\n", &thought(None, "a", None)).unwrap();
        assert_eq!(text, "Day.  \n\n\n## Speed list\n\n1. a\n");
        let (text, _) = add("## Speed list\n\n1. a  \n\n## Then\n", &thought(None, "b", None)).unwrap();
        assert_eq!(text, "## Speed list\n\n1. a  \n2. b\n\n## Then\n");
        let (text, _) = add("## Speed list\n\n\n## Then\n", &thought(None, "a", None)).unwrap();
        assert_eq!(text, "## Speed list\n\n1. a\n\n\n## Then\n");
    }

    #[test]
    fn thoughts_read_back_as_written() {
        let mut text = String::from("Day.\n");
        let written = [
            thought(Some("one two"), "first", Some("s")),
            thought(None, "second *bold*", None),
            // Text that looks like a hint or a subject stays text.
            thought(None, "**bold** start", None),
            thought(None, "ping @bob", None),
        ];
        for t in &written {
            text = add(&text, t).unwrap().0;
        }
        let read: Vec<Thought> = items(&text).into_iter().map(|i| i.thought).collect();
        assert_eq!(read, written);
        assert!(items("1. not in a section\n").is_empty());
    }

    #[test]
    fn hostile_text_never_panics() {
        let mut seed: u64 = 7;
        let pieces = ["#", " ", "\n", "\r\n", "Speed list", "1.", "9999999999.", "**", "@", "```", "---\n", "è", "\t"];
        for _ in 0..3000 {
            let mut text = String::new();
            for _ in 0..(seed % 24) {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                text.push_str(pieces[(seed >> 33) as usize % pieces.len()]);
            }
            let _ = Thought::parse(&text);
            // Whatever the entry, a thought adds exactly one item and keeps what was before it.
            let (out, _) = add(&text, &thought(Some(&text), &format!("x{text}"), Some(&text))).unwrap();
            assert_eq!(items(&out).len(), items(&text).len() + 1, "{text:?}");
            // Marking any number sorts at most that one thought and keeps the list as long.
            let place = Place { subject: "S".into(), note: "N".into() };
            if let Ok(marked) = mark_sorted(&out, seed % 4, &place, None) {
                assert_eq!(items(&marked).len(), items(&out).len(), "{out:?}");
                assert_eq!(sorted(&marked), sorted(&out) + 1, "{out:?}");
            }
        }
    }

    fn sorted(text: &str) -> usize {
        items(text).iter().filter(|i| i.sorted.is_some()).count()
    }

    #[test]
    fn a_sorted_thought_keeps_its_line_and_links_its_note() {
        let entry = "Morning.\n\n## Speed list\n\n1. **roses** prune in March @garden  \n2. b\n\n## Evening\n";
        let place = Place { subject: "Garden & Co".into(), note: "100% [Roses]".into() };
        let marked = mark_sorted(entry, 1, &place, None).unwrap();
        // Only the line of the thought changed, and only after its text.
        assert!(marked.starts_with("Morning.\n\n## Speed list\n\n1. **roses** prune in March @garden \u{2192} ["));
        assert!(marked.ends_with("  \n2. b\n\n## Evening\n"));
        let read = items(&marked);
        assert_eq!(
            read.first().map(|i| i.thought.clone()),
            Some(thought(Some("roses"), "prune in March", Some("garden")))
        );
        assert_eq!(read.first().and_then(|i| i.sorted.clone()), Some(place.clone()));
        assert_eq!(read.get(1).and_then(|i| i.sorted.clone()), None);
        assert_eq!(mark_sorted(&marked, 1, &place, None), Err(NotSorted::AlreadySorted));
        assert_eq!(mark_sorted(&marked, 9, &place, None), Err(NotSorted::NoThought));
        assert_eq!(mark_sorted("1. a\n", 1, &place, None), Err(NotSorted::NoThought));
        // A numbered line in code is not the thought.
        let code = "## Speed list\n~~~\n1. code\n~~~\n1. real\n";
        let marked = mark_sorted(code, 1, &place, None).unwrap();
        assert!(marked.starts_with("## Speed list\n~~~\n1. code\n~~~\n1. real \u{2192}"));
        // Windows line ends stay.
        let marked = mark_sorted("## Speed list\r\n1. a\r\n", 1, &place, None).unwrap();
        assert!(marked.ends_with(">)\r\n"));
    }

    #[test]
    fn the_note_line_links_back_to_the_day() {
        let date = chrono::NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        assert_eq!(
            note_line(&thought(Some("roses"), "prune in March", Some("garden")), date),
            "- **roses** prune in March ([2026-11-29](<../../2026/11/2026-11-29.md>))"
        );
        assert_eq!(
            link_to_note(&Place { subject: "Garden".into(), note: "P&P".into() }, None),
            "../../subjects/Garden/P%26P.md"
        );
        // A note's file keeps its name as it is on disk, and a `#` is not read as a fragment.
        let odd = Place { subject: "Garden".into(), note: "Roses#care".into() };
        assert_eq!(link_to_note(&odd, Some("Roses#care.MD")), "../../subjects/Garden/Roses%23care.MD");
        let marked = mark_sorted("## Speed list\n1. a\n", 1, &odd, Some("Roses#care.MD")).unwrap();
        assert_eq!(items(&marked).first().and_then(|i| i.sorted.clone()), Some(odd));
    }

    #[test]
    fn a_note_is_named_after_the_hint_or_the_first_words() {
        assert_eq!(note_name(&thought(Some("new house"), "call the agency", None)), "new house");
        assert_eq!(
            note_name(&thought(None, "call: the agency about the visit tomorrow morning", None)),
            "call the agency about the visit"
        );
        // Nothing left that a file name takes: the speed list's own name.
        assert_eq!(note_name(&thought(None, "???", None)), "Speed list");
        assert_eq!(note_name(&thought(None, "con", None)), "Speed list");
    }
}

mod subject {
    use crate::subject::{BadName, ENGLISH, PP, append, check, conflict_name, is_conflict_copy, name, note_of, same};

    #[test]
    fn names_are_tidied_and_unsafe_ones_refused() {
        assert_eq!(name("  Kitchen   garden ").unwrap(), "Kitchen garden");
        assert_eq!(name("Libri: da leggere"), Err(BadName::Character(':')));
        assert_eq!(name("Com1.notes"), Err(BadName::Reserved));
        assert_eq!(name("Comics").unwrap(), "Comics");
        assert_eq!(name("etc."), Err(BadName::Dots));
        assert_eq!(name(".."), Err(BadName::Dots));
        assert_eq!(name(&"é".repeat(65)), Err(BadName::TooLong));
        assert!(name(&"é".repeat(64)).is_ok());
        assert_eq!(check(" padded"), Err(BadName::Blanks));
        assert!(same("Écriture", "écriture"));
    }

    #[test]
    fn notes_are_the_markdown_files_with_safe_names() {
        assert_eq!(note_of("Roses.md"), Some("Roses"));
        assert_eq!(note_of("P&P.MD"), Some(PP));
        assert_eq!(note_of(".Roses.md.tmp-12"), None);
        assert_eq!(note_of(".hidden.md"), None);
        assert_eq!(note_of("photo.jpg"), None);
        let copy = conflict_name("Roses", "PC/../x", "2026 11:24");
        assert_eq!(note_of(&copy).map(is_conflict_copy), Some(true));
        assert!(!is_conflict_copy("Roses"));
        // However long the note and the computer's name, the copy's name is a note's name.
        let long = conflict_name(&"n".repeat(64), &"PC".repeat(40), "20261128-235959-999");
        assert!(note_of(&long).is_some_and(is_conflict_copy), "{long}");
        assert_eq!(check(".draft"), Err(BadName::Dots));
    }

    #[test]
    fn the_purpose_page_has_the_four_headings_under_the_name() {
        let page = ENGLISH.page("Garden");
        let headings: Vec<&str> = page.lines().filter(|l| l.starts_with('#')).collect();
        assert_eq!(headings, ["# Garden", "## Purpose", "## Principles", "## Includes", "## Leaves out"]);
    }

    #[test]
    fn a_line_is_added_at_the_end_of_a_note() {
        assert_eq!(append("", "Roses", "- a"), "# Roses\n\n- a\n");
        // After a list item it joins the list; after other text, a blank line comes first.
        assert_eq!(append("# Roses\n\n- a\n", "Roses", "- b"), "# Roses\n\n- a\n- b\n");
        assert_eq!(append("# Roses\n\nSome text", "Roses", "- b"), "# Roses\n\nSome text\n\n- b\n");
        assert_eq!(append("Text\n\n\n", "Roses", "- b"), "Text\n\n\n- b\n");
        assert_eq!(append("Text\r\n", "Roses", "- b"), "Text\r\n\r\n- b\r\n");
    }
}
