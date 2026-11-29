//! Subjects: the folders that thoughts are sorted into, each with its purpose and principles page
//! and its notes.
//!
//! ```text
//! subjects/
//!   Writing/
//!     P&P.md          purpose and principles, what the subject includes and leaves out
//!     Maps.md         a note
//! ```

/// Folder of the subjects inside the diary, next to the year folders.
pub const DIR: &str = "subjects";

/// Name of the purpose and principles page of a subject, without its extension.
pub const PP: &str = "P&P";

/// Longest name of a subject or a note, in characters.
pub const MAX_NAME: usize = 64;

/// Names Windows keeps for devices, whatever the extension after them.
const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2",
    "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Why a name cannot be a subject's or a note's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadName {
    Empty,
    TooLong,
    /// A character that a file system or a sync client does not take.
    Character(char),
    /// A name starting with a dot, hidden on most systems, or ending with one, which Windows drops.
    Dots,
    /// Blanks at the start or the end, which some systems drop.
    Blanks,
    /// A device name on Windows.
    Reserved,
}

impl std::fmt::Display for BadName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BadName::Empty => write!(f, "the name is blank"),
            BadName::TooLong => write!(f, "the name is longer than {MAX_NAME} characters"),
            BadName::Character(c) if c.is_control() => write!(f, "the name holds a control character"),
            BadName::Character(c) => write!(f, "the name holds {c:?}, which file names cannot hold"),
            BadName::Dots => write!(f, "the name cannot start or end with a dot"),
            BadName::Blanks => write!(f, "the name cannot start or end with a blank"),
            BadName::Reserved => write!(f, "the name is kept by Windows for a device"),
        }
    }
}

/// The name as it is written on disk for a new subject or note: blanks around it dropped, runs of
/// blanks made one space. An error when it is not a safe file name on every system the diary may
/// be synced to.
pub fn name(typed: &str) -> Result<String, BadName> {
    let name = typed.split_whitespace().collect::<Vec<_>>().join(" ");
    check(&name)?;
    Ok(name)
}

/// Whether a name found on disk or given by a caller can be a subject's or a note's, as it is.
pub fn check(name: &str) -> Result<(), BadName> {
    if name.trim().is_empty() {
        return Err(BadName::Empty);
    }
    if name.chars().count() > MAX_NAME {
        return Err(BadName::TooLong);
    }
    if let Some(c) =
        name.chars().find(|&c| c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
    {
        return Err(BadName::Character(c));
    }
    if name.starts_with('.') || name.ends_with('.') {
        return Err(BadName::Dots);
    }
    if name.trim() != name {
        return Err(BadName::Blanks);
    }
    let stem = name.split('.').next().unwrap_or_default().trim_end();
    if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(stem)) {
        return Err(BadName::Reserved);
    }
    Ok(())
}

/// Whether two names are the same subject or note: file systems that ignore case would mix them.
pub fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// File name of a note: its name and the Markdown extension.
pub fn file_name(note: &str) -> String {
    format!("{note}.{}", crate::layout::EXTENSION)
}

/// The note a file of a subject folder holds: its name without the extension, for a Markdown file
/// with a name DiaryCraft could have written. Hidden files and temporary files are left out.
pub fn note_of(file: &str) -> Option<&str> {
    let (stem, ext) = file.rsplit_once('.')?;
    if !ext.eq_ignore_ascii_case(crate::layout::EXTENSION) || file.starts_with('.') {
        return None;
    }
    check(stem).ok().map(|()| stem)
}

/// Whether a note is a copy DiaryCraft wrote when the note changed on disk while it was edited.
pub fn is_conflict_copy(note: &str) -> bool {
    note.ends_with(')') && note.contains(" (conflict ")
}

/// Longest computer name and time stamp in a conflict copy's name, so that the note's name keeps
/// some of its characters.
const LABEL: usize = 20;
const STAMP: usize = 24;

/// Name of the copy written when a note changed on disk while it was edited.
pub fn conflict_name(note: &str, label: &str, stamp: &str) -> String {
    let clean: String = label
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_' || *c == ' ')
        .take(40)
        .collect::<String>()
        .trim()
        .to_owned();
    let label: String = if clean.is_empty() { "DiaryCraft".to_owned() } else { clean.chars().take(LABEL).collect() };
    let stamp: String = stamp.chars().filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_').take(STAMP).collect();
    let suffix = format!(" (conflict {} {stamp})", label.trim_end());
    // The note's name is cut so that the whole copy's name is a note's name too, and is listed.
    let room = MAX_NAME.saturating_sub(suffix.chars().count());
    let note: String = note.chars().take(room).collect::<String>().trim_end().to_owned();
    file_name(&format!("{note}{suffix}"))
}

/// Headings of the purpose and principles page, in the language of whoever makes the subject.
#[derive(Debug, Clone, Copy)]
pub struct Template<'a> {
    pub purpose: &'a str,
    pub principles: &'a str,
    pub includes: &'a str,
    pub excludes: &'a str,
}

impl Template<'_> {
    /// The first text of the purpose and principles page of a subject.
    pub fn page(&self, subject: &str) -> String {
        let Template { purpose, principles, includes, excludes } = self;
        format!("# {subject}\n\n## {purpose}\n\n## {principles}\n\n## {includes}\n\n## {excludes}\n")
    }
}

/// The headings in English, for the command line and agents.
pub const ENGLISH: Template<'static> =
    Template { purpose: "Purpose", principles: "Principles", includes: "Includes", excludes: "Leaves out" };

/// A note with a line added at its end: a new note starts with its name as the heading. A line
/// that follows a list item joins the list; any other text is left a blank line before it.
/// Everything that was there stays as it was.
pub fn append(note_text: &str, note: &str, line: &str) -> String {
    let nl = if note_text.contains("\r\n") { "\r\n" } else { "\n" };
    if crate::text::is_blank(note_text) {
        return format!("# {note}{nl}{nl}{line}{nl}");
    }
    let mut out = note_text.to_owned();
    if !out.ends_with('\n') {
        out.push_str(nl);
    }
    let last = note_text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or_default();
    let in_list = matches!(last.trim_start().get(..2), Some("- " | "* " | "+ "));
    // A blank line is there already when the text ends with two line breaks or more.
    let blank_after = out.get(out.trim_end().len()..).unwrap_or_default().matches('\n').count() >= 2;
    if !in_list && !blank_after {
        out.push_str(nl);
    }
    out.push_str(line);
    out.push_str(nl);
    out
}
