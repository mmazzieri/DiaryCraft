//! DiaryCraft storage: the diary folder on disk.
//!
//! The rule that matters more than any feature: **the text of the owner is never lost.** Every
//! write goes to a temporary file in the same folder and is then renamed over the entry, so a
//! crash leaves either the old text or the new one. Before writing, the file on disk is compared
//! with the version the editor started from; if somebody else changed it (another computer through
//! the sync client, another editor), DiaryCraft does not overwrite it: it writes the editor's text
//! beside it as a conflict copy and says so. Files are never deleted.
//!
//! Entries are Markdown. A plain-text entry of the 2014 layouts is read where it is, and the first
//! time the owner changes it, it is moved to its standard name (`YYYY/MM/YYYY-MM-DD.md`) and
//! written there in UTF-8: the file is renamed, never deleted, and only when it is still the
//! version the editor read.
#![forbid(unsafe_code)]

mod encoding;

use chrono::NaiveDate;
use diarycraft_engine::{layout, speed_list, subject};
use diarycraft_model::{DiaryConfig, EntryRef, FORMAT_VERSION, Layout, WeekStart};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub use encoding::{Encoding, decode, encode};

/// Folder of DiaryCraft's own files inside the diary.
pub const META_DIR: &str = ".diarycraft";
const CONFIG_FILE: &str = "config.json";
/// Largest entry DiaryCraft opens: a diary page this big is not a diary page.
pub const MAX_ENTRY_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("{0} is not a folder")]
    NotAFolder(PathBuf),
    #[error("{path}: the diary settings cannot be read: {message}")]
    Config { path: PathBuf, message: String },
    #[error("this diary was written by a newer DiaryCraft (format {found}, this version reads up to {FORMAT_VERSION})")]
    TooNew { found: u32 },
    #[error("{path}: the entry is larger than {MAX_ENTRY_BYTES} bytes and is not opened")]
    TooLarge { path: PathBuf },
    #[error("{name:?}: {reason}")]
    BadName { name: String, reason: subject::BadName },
    #[error("there is no subject {0:?}")]
    NoSubject(String),
    #[error("thought {number}: {reason}")]
    NotSorted { number: u64, reason: speed_list::NotSorted },
    #[error("the entry of {0} changed on disk since it was read; nothing was written")]
    DayChanged(NaiveDate),
}

pub type Result<T> = std::result::Result<T, Error>;

fn io_err(path: &Path) -> impl FnOnce(io::Error) -> Error + '_ {
    move |source| Error::Io { path: path.to_owned(), source }
}

/// Identifies one version of a file: SHA-256 of its bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fingerprint([u8; 32]);

impl Fingerprint {
    pub fn of(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }

    /// The fingerprint as lowercase hexadecimal, the form the command line and agents see.
    pub fn to_hex(self) -> String {
        self.0.iter().map(|b| format!("{b:02x}")).collect()
    }
}

/// An entry as read from disk, with what is needed to write it back safely.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    pub date: NaiveDate,
    pub text: String,
    /// The version on disk the text comes from; `None` when the day has no file yet.
    pub base: Option<Fingerprint>,
    /// Where the text is written back: the file it was read from, or the standard name.
    pub path: PathBuf,
    pub encoding: Encoding,
}

impl Loaded {
    /// Takes in a successful save: the version now on disk and the file it is in, which differs
    /// from the one read when a plain-text entry was moved to its Markdown name. A Windows-1252
    /// entry is UTF-8 from its first save on.
    pub fn written(&mut self, base: Fingerprint, path: PathBuf) {
        self.base = Some(base);
        self.path = path;
        if self.encoding == Encoding::Windows1252 {
            self.encoding = Encoding::Utf8;
        }
    }
}

/// What happened to a save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saved {
    /// The text is on disk, in `path`; `base` is the new version to compare with at the next
    /// save. Pass both to [`Loaded::written`].
    Written { base: Fingerprint, path: PathBuf },
    /// Nothing to write: the text is blank and the day has no file.
    Skipped,
    /// The file changed on disk since it was read. It was left as it is and the editor's text
    /// was written to `copy`; `disk` is what the file holds now.
    Conflict { copy: PathBuf, disk: Loaded },
}

/// A note of a subject as read from disk, with what is needed to write it back safely.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// The subject's folder name, as it is on disk.
    pub subject: String,
    /// The note's name, without the extension; [`subject::PP`] for the purpose and principles page.
    pub name: String,
    pub text: String,
    /// The version on disk the text comes from; `None` when the note has no file yet.
    pub base: Option<Fingerprint>,
    pub path: PathBuf,
}

/// What happened to the save of a note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteSaved {
    /// The text is on disk; `base` is the new version to compare with at the next save.
    Written { base: Fingerprint },
    /// Nothing to write: the text is blank and the note has no file.
    Skipped,
    /// The note changed on disk since it was read. It was left as it is and the editor's text
    /// was written to `copy`, beside it; `disk` is what the note holds now.
    Conflict { copy: PathBuf, disk: Note },
}

/// What happened to the sorting of a thought.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sorting {
    /// The thought is in its note.
    Done(Box<Sorted>),
    /// The note changed on disk between its reading and its writing: it was left as it is, the
    /// note with the thought is in `copy`, and the day was not changed.
    NoteConflict { copy: PathBuf },
}

/// A thought sorted into its note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sorted {
    /// The note with the thought at its end, as it is on disk now.
    pub note: Note,
    /// Whether the note was made for the thought.
    pub created: bool,
    /// The save of the day with the thought marked: a conflict there leaves the marked text in
    /// a copy, and the thought is in the note all the same.
    pub day: Saved,
    /// The day's text with the thought marked, as it was written.
    pub text: String,
}

/// Which thought goes where.
#[derive(Debug, Clone, Copy)]
pub struct Sort<'a> {
    /// The thought's number in the day's speed list.
    pub number: u64,
    pub subject: &'a str,
    /// The note's name; without it, the thought's hint or its first words.
    pub note: Option<&'a str>,
}

/// A subject made, or found already there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    /// The folder name on disk: the existing one when a subject of that name, in any case, was
    /// already there.
    pub name: String,
    pub created: bool,
}

/// A diary folder.
#[derive(Debug)]
pub struct Diary {
    root: PathBuf,
    config: DiaryConfig,
    /// The entries found by the last scan, with the naming each was found with.
    entries: BTreeMap<NaiveDate, Layout>,
    /// Conflict copies found by the last scan.
    copies: Vec<(NaiveDate, PathBuf)>,
}

impl Diary {
    /// Opens a diary folder, creating its settings file if there is none.
    pub fn open(root: &Path) -> Result<Self> {
        let meta = fs::metadata(root).map_err(io_err(root))?;
        if !meta.is_dir() {
            return Err(Error::NotAFolder(root.to_owned()));
        }
        let config = match read_config(root)? {
            Some(config) => config,
            None => {
                let config = DiaryConfig::default();
                write_config(root, &config)?;
                config
            }
        };
        let mut diary = Self { root: root.to_owned(), config, entries: BTreeMap::new(), copies: Vec::new() };
        diary.scan()?;
        Ok(diary)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn config(&self) -> &DiaryConfig {
        &self.config
    }

    /// Changes the first day of the week for every computer that opens the diary. The settings
    /// file is read again first, so that what another computer wrote there meanwhile is kept, and
    /// read once more just before it is replaced: if it changed in between, the change starts again
    /// from the new version, so a setting written by somebody else is not lost.
    pub fn set_week_start(&mut self, start: WeekStart) -> Result<()> {
        let path = self.root.join(META_DIR).join(CONFIG_FILE);
        for _ in 0..CONFIG_TRIES {
            let before = read_config_bytes(&path)?;
            let mut config = parse_config(&path, before.as_deref())?.unwrap_or_default();
            config.set_week_start(start);
            if read_config_bytes(&path)? != before {
                continue;
            }
            write_config(&self.root, &config)?;
            self.config = config;
            return Ok(());
        }
        Err(Error::Config { path, message: "the settings kept changing while they were written; try again".into() })
    }

    /// Reads the settings file again, for a change made on another computer. When it cannot be
    /// read the settings stay as they were, and the error says why.
    pub fn reload_config(&mut self) -> Result<()> {
        if let Some(config) = read_config(&self.root)? {
            self.config = config;
        }
        Ok(())
    }

    /// Looks through the folder again for entries and conflict copies.
    pub fn scan(&mut self) -> Result<()> {
        let mut entries = BTreeMap::new();
        let mut copies = Vec::new();
        for (year_name, year_path) in dirs(&self.root)? {
            for (month_name, month_path) in dirs(&year_path)? {
                let Some((year, month)) = layout::year_month(&year_name, &month_name) else {
                    continue;
                };
                let list = fs::read_dir(&month_path).map_err(io_err(&month_path))?;
                for item in list.flatten() {
                    if !item.file_type().is_ok_and(|t| t.is_file()) {
                        continue;
                    }
                    let Some(name) = item.file_name().to_str().map(str::to_owned) else {
                        continue;
                    };
                    if let Some(r) = layout::parse(year, month, &name) {
                        if let Some(hidden) = add_entry(&mut entries, r) {
                            copies.push((r.date, self.path_of(hidden)));
                        }
                    } else if let Some(date) = layout::conflict_copy(year, month, &name) {
                        copies.push((date, item.path()));
                    }
                }
            }
        }
        copies.sort();
        self.entries = entries;
        self.copies = copies;
        Ok(())
    }

    /// Days that have an entry, oldest first.
    pub fn dates(&self) -> impl DoubleEndedIterator<Item = NaiveDate> + '_ {
        self.entries.keys().copied()
    }

    pub fn has_entry(&self, date: NaiveDate) -> bool {
        self.entries.contains_key(&date)
    }

    /// Conflict copies found by the last scan, by day.
    pub fn conflict_copies(&self) -> &[(NaiveDate, PathBuf)] {
        &self.copies
    }

    /// The file of a day: the one found by the scan, or the standard name for a new entry.
    pub fn entry_path(&self, date: NaiveDate) -> PathBuf {
        let layout = self.entries.get(&date).copied().unwrap_or(Layout::Standard);
        self.path_of(EntryRef { date, layout })
    }

    fn path_of(&self, r: EntryRef) -> PathBuf {
        let [year, month, file] = layout::parts(r.date, r.layout);
        self.root.join(year).join(month).join(file)
    }

    /// Reads the entry of a day; a day without a file reads as empty.
    pub fn read(&self, date: NaiveDate) -> Result<Loaded> {
        let path = self.entry_path(date);
        match read_bytes(&path)? {
            None => Ok(Loaded { date, text: String::new(), base: None, path, encoding: Encoding::Utf8 }),
            Some(bytes) => {
                let (text, encoding) = encoding::decode(&bytes);
                Ok(Loaded { date, text, base: Some(Fingerprint::of(&bytes)), path, encoding })
            }
        }
    }

    /// Writes the text of a day, unless the file changed on disk since `loaded` was read.
    ///
    /// `label` names this computer in a conflict copy and `stamp` makes its name unique (the
    /// caller passes the time: the storage has no clock of its own).
    pub fn save(&mut self, loaded: &Loaded, text: &str, label: &str, stamp: &str) -> Result<Saved> {
        let current = read_bytes(&loaded.path)?;
        let current_print = current.as_deref().map(Fingerprint::of);
        if current_print != loaded.base {
            let copy = self.conflict_path(loaded.date, label, stamp);
            write_atomic(&copy, &encoding::encode(text, loaded.encoding))?;
            self.scan()?;
            let disk = match current {
                Some(bytes) => {
                    let (text, encoding) = encoding::decode(&bytes);
                    Loaded { text, base: current_print, encoding, ..loaded.clone() }
                }
                None => Loaded { text: String::new(), base: None, encoding: Encoding::Utf8, ..loaded.clone() },
            };
            return Ok(Saved::Conflict { copy, disk });
        }
        if current.is_none() && diarycraft_engine::text::is_blank(text) {
            return Ok(Saved::Skipped);
        }
        let bytes = encoding::encode(text, loaded.encoding);
        let base = Fingerprint::of(&bytes);
        let standard = self.path_of(EntryRef { date: loaded.date, layout: Layout::Standard });
        if loaded.path != standard && !standard.exists() {
            // A plain-text entry becomes Markdown. The file is moved first, so that the old text
            // is never without a name: if the write after it fails, the entry still holds it.
            if current.is_some() {
                fs::rename(&loaded.path, &standard).map_err(io_err(&loaded.path))?;
            }
            write_atomic(&standard, &bytes)?;
            self.scan()?;
            return Ok(Saved::Written { base, path: standard });
        }
        write_atomic(&loaded.path, &bytes)?;
        if current.is_none() {
            self.scan()?;
        }
        Ok(Saved::Written { base, path: loaded.path.clone() })
    }

    fn conflict_path(&self, date: NaiveDate, label: &str, stamp: &str) -> PathBuf {
        let [year, month, _] = layout::parts(date, Layout::Standard);
        let dir = self.root.join(year).join(month);
        let mut path = dir.join(layout::conflict_name(date, label, stamp));
        let mut n = 2u32;
        while path.exists() && n < 1000 {
            path = dir.join(layout::conflict_name(date, label, &format!("{stamp}-{n}")));
            n += 1;
        }
        path
    }

    /// The text of every entry, for search. Files that cannot be read are skipped.
    pub fn load_all(&self) -> Vec<(NaiveDate, String)> {
        self.entries
            .iter()
            .filter_map(|(&date, &layout)| {
                let bytes = read_bytes(&self.path_of(EntryRef { date, layout })).ok()??;
                Some((date, encoding::decode(&bytes).0))
            })
            .collect()
    }

    /// The folder of a day's attachments.
    pub fn attachments_dir(&self, date: NaiveDate) -> PathBuf {
        let [year, month, day] = layout::attachments_parts(date);
        self.root.join(year).join(month).join(day)
    }

    /// The attachments of a day, by name.
    pub fn attachments(&self, date: NaiveDate) -> Vec<PathBuf> {
        let Ok(list) = fs::read_dir(self.attachments_dir(date)) else {
            return Vec::new();
        };
        let mut files: Vec<PathBuf> =
            list.flatten().filter(|i| i.file_type().is_ok_and(|t| t.is_file())).map(|i| i.path()).collect();
        files.sort();
        files
    }

    /// Copies a file into the attachments of a day and returns its path there. An attachment
    /// with the same name is never replaced: the copy gets a number.
    pub fn attach(&self, date: NaiveDate, source: &Path) -> Result<PathBuf> {
        let dir = self.attachments_dir(date);
        fs::create_dir_all(&dir).map_err(io_err(&dir))?;
        let name = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
        let (stem, ext) = match name.rsplit_once('.') {
            Some((s, e)) if !s.is_empty() => (s.to_owned(), format!(".{e}")),
            _ => (name.clone(), String::new()),
        };
        let mut target = dir.join(&name);
        let mut n = 2u32;
        while target.exists() && n < 10_000 {
            target = dir.join(format!("{stem} ({n}){ext}"));
            n += 1;
        }
        fs::copy(source, &target).map_err(io_err(source))?;
        Ok(target)
    }
    /// The folder of the subjects.
    pub fn subjects_dir(&self) -> PathBuf {
        self.root.join(subject::DIR)
    }

    /// The subjects, by name ignoring case. Folders with names DiaryCraft could not have written
    /// are left out.
    pub fn subjects(&self) -> Result<Vec<String>> {
        let dir = self.subjects_dir();
        if !dir.is_dir() {
            return Ok(Vec::new());
        }
        let mut names: Vec<String> =
            dirs(&dir)?.into_iter().map(|(name, _)| name).filter(|n| subject::check(n).is_ok()).collect();
        names.sort_by_key(|n| (n.to_lowercase(), n.clone()));
        Ok(names)
    }

    /// The subject of that name on disk, matched ignoring case.
    pub fn find_subject(&self, name: &str) -> Result<Option<String>> {
        Ok(self.subjects()?.into_iter().find(|n| subject::same(n, name)))
    }

    /// Makes a subject with its purpose and principles page, written with `page`. A subject of
    /// that name, in any case, is not made again and its files are left as they are.
    pub fn create_subject(&self, typed: &str, page: impl FnOnce(&str) -> String) -> Result<Made> {
        let name = subject::name(typed).map_err(|reason| Error::BadName { name: typed.to_owned(), reason })?;
        if let Some(existing) = self.find_subject(&name)? {
            // A subject whose page could not be written the first time gets it now; a page that
            // is there is left as it is.
            // The page in any case counts: `p&p.md` holds the owner's text as well.
            let pp = self.note_path(&existing, subject::PP)?;
            if fs::symlink_metadata(&pp).is_err() {
                write_new(&pp, page(&existing).as_bytes())?;
            }
            return Ok(Made { name: existing, created: false });
        }
        let dir = self.subjects_dir().join(&name);
        // Something of that name that is not a folder, a link above all, is never followed: the
        // page would be written wherever it leads.
        if fs::symlink_metadata(&dir).is_ok() {
            let source = io::Error::new(io::ErrorKind::AlreadyExists, "something else has this name");
            return Err(Error::Io { path: dir, source });
        }
        fs::create_dir_all(&dir).map_err(io_err(&dir))?;
        let pp = dir.join(subject::file_name(subject::PP));
        write_new(&pp, page(&name).as_bytes())?;
        Ok(Made { name, created: true })
    }

    /// The notes of a subject: the purpose and principles page first, then the others by name.
    /// Conflict copies are among them, so that their text is not out of sight.
    pub fn notes(&self, subject_name: &str) -> Result<Vec<String>> {
        Ok(self.note_files(subject_name)?.into_iter().map(|(note, _)| note).collect())
    }

    /// The notes of a subject with their files, as they are named on disk (`Roses.MD` too).
    fn note_files(&self, subject_name: &str) -> Result<Vec<(String, PathBuf)>> {
        let dir = self.subject_dir(subject_name)?;
        let list = fs::read_dir(&dir).map_err(io_err(&dir))?;
        let mut notes: Vec<(String, PathBuf)> = list
            .flatten()
            .filter(|i| i.file_type().is_ok_and(|t| t.is_file()))
            .filter_map(|i| {
                let note = i.file_name().to_str().and_then(subject::note_of).map(str::to_owned)?;
                Some((note, i.path()))
            })
            .collect();
        notes.sort_by_key(|(n, _)| (n != subject::PP, n.to_lowercase(), n.clone()));
        Ok(notes)
    }

    /// The folder of an existing subject, named as on disk or in another case.
    fn subject_dir(&self, name: &str) -> Result<PathBuf> {
        subject::check(name).map_err(|reason| Error::BadName { name: name.to_owned(), reason })?;
        let found = self.find_subject(name)?.ok_or_else(|| Error::NoSubject(name.to_owned()))?;
        Ok(self.subjects_dir().join(found))
    }

    /// The file of a note of an existing subject; the note need not exist yet.
    pub fn note_path(&self, subject_name: &str, note: &str) -> Result<PathBuf> {
        subject::check(note).map_err(|reason| Error::BadName { name: note.to_owned(), reason })?;
        let dir = self.subject_dir(subject_name)?;
        // A note in another case is the same note on a system that ignores case, and a note found
        // on disk keeps its file as it is named there.
        let existing = self.note_files(subject_name)?.into_iter().find(|(n, _)| subject::same(n, note));
        Ok(existing.map(|(_, path)| path).unwrap_or_else(|| dir.join(subject::file_name(note))))
    }

    /// Reads a note of a subject; a note without a file reads as empty.
    pub fn read_note(&self, subject_name: &str, note: &str) -> Result<Note> {
        let path = self.note_path(subject_name, note)?;
        let subject = self.find_subject(subject_name)?.unwrap_or_else(|| subject_name.to_owned());
        let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| note.to_owned());
        Ok(match read_bytes(&path)? {
            None => Note { subject, name, text: String::new(), base: None, path },
            Some(bytes) => {
                let text = encoding::decode(&bytes).0;
                Note { subject, name, text, base: Some(Fingerprint::of(&bytes)), path }
            }
        })
    }

    /// Writes a note, unless its file changed on disk since `note` was read. Notes are UTF-8.
    pub fn save_note(&self, note: &Note, text: &str, label: &str, stamp: &str) -> Result<NoteSaved> {
        let current = read_bytes(&note.path)?;
        let current_print = current.as_deref().map(Fingerprint::of);
        if current_print != note.base {
            let dir = note.path.parent().unwrap_or(&self.root).to_owned();
            let mut copy = dir.join(subject::conflict_name(&note.name, label, stamp));
            let mut n = 2u32;
            while copy.exists() && n < 1000 {
                copy = dir.join(subject::conflict_name(&note.name, label, &format!("{stamp}-{n}")));
                n += 1;
            }
            write_new(&copy, text.as_bytes())?;
            let disk_text = current.as_deref().map(|b| encoding::decode(b).0).unwrap_or_default();
            let disk = Note { text: disk_text, base: current_print, ..note.clone() };
            return Ok(NoteSaved::Conflict { copy, disk });
        }
        if current.is_none() && diarycraft_engine::text::is_blank(text) {
            return Ok(NoteSaved::Skipped);
        }
        write_atomic(&note.path, text.as_bytes())?;
        Ok(NoteSaved::Written { base: Fingerprint::of(text.as_bytes()) })
    }

    /// Sorts a thought of the day's speed list into a note of a subject: the thought goes
    /// at the end of the note, which is made if it is not there, with a link back to the day; the
    /// thought's line in the day stays, marked with a link to the note. `text` is the day as the
    /// caller has it, written with the mark against `loaded`, the version it comes from.
    ///
    /// Nothing is written when the day changed on disk since it was read, nor when the thought
    /// cannot be sorted. The note is written before the day, so the thought is never only in a
    /// day that says it went elsewhere.
    pub fn sort_thought(
        &mut self,
        loaded: &Loaded,
        text: &str,
        sort: Sort,
        label: &str,
        stamp: &str,
    ) -> Result<Sorting> {
        let Sort { number, subject: subject_name, note } = sort;
        let not_sorted = |reason| Error::NotSorted { number, reason };
        let item = speed_list::items(text)
            .into_iter()
            .find(|i| i.number == number)
            .ok_or(not_sorted(speed_list::NotSorted::NoThought))?;
        if item.sorted.is_some() {
            return Err(not_sorted(speed_list::NotSorted::AlreadySorted));
        }
        let subject_name = self.find_subject(subject_name)?.ok_or_else(|| Error::NoSubject(subject_name.to_owned()))?;
        let note_name = match note {
            Some(typed) => subject::name(typed).map_err(|reason| Error::BadName { name: typed.to_owned(), reason })?,
            None => speed_list::note_name(&item.thought),
        };
        if read_bytes(&loaded.path)?.as_deref().map(Fingerprint::of) != loaded.base {
            return Err(Error::DayChanged(loaded.date));
        }
        let mut note = self.read_note(&subject_name, &note_name)?;
        let place = speed_list::Place { subject: note.subject.clone(), note: note.name.clone() };
        // The link names the note's file as it is on disk (`Roses.MD` too).
        let file = note.path.file_name().map(|f| f.to_string_lossy().into_owned());
        let marked = speed_list::mark_sorted(text, number, &place, file.as_deref()).map_err(not_sorted)?;
        let line = speed_list::note_line(&item.thought, loaded.date);
        let created = note.base.is_none();
        // A thought the note holds already, from a try whose day could not be written, is not
        // added again: the day is marked and nothing else changes. The same words thought twice
        // that day are two thoughts: the note has one line for each one sorted there before. They
        // are counted by the line they give, which leaves out an `@subject`.
        let in_note = note.text.lines().filter(|l| l.trim_end() == line).count();
        let sorted_before = speed_list::items(text)
            .iter()
            .filter(|i| speed_list::note_line(&i.thought, loaded.date) == line)
            .filter(|i| {
                i.sorted
                    .as_ref()
                    .is_some_and(|p| subject::same(&p.subject, &place.subject) && subject::same(&p.note, &place.note))
            })
            .count();
        if in_note <= sorted_before {
            let note_text = subject::append(&note.text, &note.name, &line);
            match self.save_note(&note, &note_text, label, stamp)? {
                NoteSaved::Written { base } => {
                    note.base = Some(base);
                    note.text = note_text;
                }
                NoteSaved::Conflict { copy, .. } => return Ok(Sorting::NoteConflict { copy }),
                // The note's text is never blank: it holds the thought.
                NoteSaved::Skipped => {}
            }
        }
        let day = self.save(loaded, &marked, label, stamp)?;
        Ok(Sorting::Done(Box::new(Sorted { note, created, day, text: marked })))
    }
}

/// Keeps one naming per day: DiaryCraft's own wins over the 2014 ones. Returns the file that
/// lost, which is listed with the conflict copies so that its text is not out of sight (a sync
/// client may bring back a `.txt` entry that was moved to its `.md` name on another computer).
pub fn add_entry(entries: &mut BTreeMap<NaiveDate, Layout>, r: EntryRef) -> Option<EntryRef> {
    let rank = |l: Layout| match l {
        Layout::Standard => 0,
        Layout::LegacyCompact => 1,
        Layout::LegacyDay => 2,
    };
    match entries.get(&r.date).copied() {
        Some(old) if rank(old) <= rank(r.layout) => Some(r),
        old => {
            entries.insert(r.date, r.layout);
            old.map(|layout| EntryRef { date: r.date, layout })
        }
    }
}

/// Sub-folders of `dir` with names that are valid text.
fn dirs(dir: &Path) -> Result<Vec<(String, PathBuf)>> {
    let list = fs::read_dir(dir).map_err(io_err(dir))?;
    Ok(list
        .flatten()
        .filter(|i| i.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|i| Some((i.file_name().to_str()?.to_owned(), i.path())))
        .collect())
}

fn read_bytes(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::metadata(path) {
        Ok(meta) if meta.len() > MAX_ENTRY_BYTES => return Err(Error::TooLarge { path: path.to_owned() }),
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(Error::Io { path: path.to_owned(), source: e }),
    }
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::Io { path: path.to_owned(), source: e }),
    }
}

/// Writes a file through a temporary file in the same folder and a rename, so that a crash or a
/// full disk never leaves half a file in place of the entry.
/// How many times a settings change starts again when the file keeps changing under it.
const CONFIG_TRIES: usize = 3;

/// The settings of the diary at `root`, or `None` when it has no settings file yet.
fn read_config(root: &Path) -> Result<Option<DiaryConfig>> {
    let path = root.join(META_DIR).join(CONFIG_FILE);
    let bytes = read_config_bytes(&path)?;
    parse_config(&path, bytes.as_deref())
}

/// The bytes of the settings file, or `None` when there is none.
fn read_config_bytes(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(Error::Io { path: path.to_owned(), source }),
    }
}

fn parse_config(path: &Path, bytes: Option<&[u8]>) -> Result<Option<DiaryConfig>> {
    let Some(bytes) = bytes else { return Ok(None) };
    let config: DiaryConfig =
        serde_json::from_slice(bytes).map_err(|e| Error::Config { path: path.to_owned(), message: e.to_string() })?;
    if config.format_version > FORMAT_VERSION {
        return Err(Error::TooNew { found: config.format_version });
    }
    Ok(Some(config))
}

fn write_config(root: &Path, config: &DiaryConfig) -> Result<()> {
    let path = root.join(META_DIR).join(CONFIG_FILE);
    let text =
        serde_json::to_vec_pretty(config).map_err(|e| Error::Config { path: path.clone(), message: e.to_string() })?;
    write_atomic(&path, &text)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir).map_err(io_err(dir))?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = dir.join(format!(".{name}.tmp-{}", std::process::id()));
    let result = (|| {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)
    })();
    if let Err(source) = result {
        let _ = fs::remove_file(&tmp);
        return Err(Error::Io { path: path.to_owned(), source });
    }
    sync_dir(dir)
}

/// Makes a new name in a folder last through a power cut: on Unix the folder itself is written
/// out. Windows has no such step for folders.
fn sync_dir(dir: &Path) -> Result<()> {
    #[cfg(unix)]
    fs::File::open(dir).and_then(|d| d.sync_all()).map_err(io_err(dir))?;
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

/// Writes a file that must not be there yet. The text goes to a temporary file first; it is put in
/// place only under a name nothing holds, so a file that appeared meanwhile is never replaced.
fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir).map_err(io_err(dir))?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = dir.join(format!(".{name}.tmp-{}", std::process::id()));
    let result = (|| {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        // A hard link fails when the name is taken, where a rename would replace the file. A file
        // system without hard links gets an error, and nothing is put in place.
        fs::hard_link(&tmp, path)
    })();
    let _ = fs::remove_file(&tmp);
    result.map_err(|source| Error::Io { path: path.to_owned(), source })?;
    sync_dir(dir)
}

#[cfg(test)]
mod tests;
