//! Subjects in the window: the list beside the calendar, and a note of a subject in the editor in
//! place of the day. A note is saved as a day is: after the last keystroke with autosave on, with
//! Save with it off, and never over a version changed on disk.

use crate::app::{DiaryCraftApp, computer_name, stamp};
use diarycraft_engine::subject;
use diarycraft_file::{Fingerprint, Note, NoteSaved};
use std::path::PathBuf;

/// A note open in the editor, or kept unsaved with autosave off.
#[derive(Debug, Clone)]
pub struct NotePage {
    pub note: Note,
    pub text: String,
    /// The notes of its subject, for the list above the editor.
    pub notes: Vec<String>,
    pub dirty_since: Option<f64>,
    /// The note changed on disk while it was edited: the copy the text went to, and the note now.
    pub conflict: Option<(PathBuf, Note)>,
    /// Fingerprint of the note as last seen on disk.
    pub seen: Option<Option<Fingerprint>>,
}

impl NotePage {
    /// Where a kept note is filed: by subject and note, ignoring case as the disk may.
    pub fn key(&self) -> (String, String) {
        (self.note.subject.to_lowercase(), self.note.name.to_lowercase())
    }

    /// The name shown for a note: the purpose and principles page has a name in words.
    pub fn title(&self, pp_name: &str) -> String {
        shown_name(&self.note.name, pp_name)
    }
}

pub fn shown_name(note: &str, pp_name: &str) -> String {
    if note == subject::PP { pp_name.to_owned() } else { note.to_owned() }
}

impl DiaryCraftApp {
    /// Reads the list of subjects again.
    pub fn refresh_subjects(&mut self) {
        let Some(diary) = &self.diary else { return };
        match diary.subjects() {
            Ok(list) => self.subjects = list,
            Err(e) => self.error = Some(self.lang().describe(&e)),
        }
    }

    /// Makes a subject from the name typed beside the list, and opens its purpose page.
    pub fn make_subject(&mut self) {
        let lang = self.lang();
        let Some(diary) = &self.diary else { return };
        let template = lang.template();
        match diary.create_subject(&self.new_subject, |name| template.page(name)) {
            Ok(made) => {
                self.new_subject.clear();
                if !made.created {
                    self.notice = Some((lang.strings().subject_exists.to_owned(), 0.0));
                }
                self.refresh_subjects();
                self.open_note(&made.name, subject::PP);
            }
            Err(e) => self.error = Some(lang.describe(&e)),
        }
    }

    /// Makes a note in the subject open, from the name typed above the editor, and opens it. A
    /// note of that name already there is opened as it is.
    pub fn make_note(&mut self) {
        let lang = self.lang();
        let Some(current) = &self.note else { return };
        let subject_name = current.note.subject.clone();
        match subject::name(&self.new_note) {
            Ok(name) => {
                self.new_note.clear();
                self.open_note(&subject_name, &name);
            }
            Err(reason) => {
                let e = diarycraft_file::Error::BadName { name: self.new_note.clone(), reason };
                self.error = Some(lang.describe(&e));
            }
        }
    }

    /// Opens a note of a subject in the editor, after leaving the day or the note on screen.
    pub fn open_note(&mut self, subject_name: &str, note: &str) {
        if let Some(open) = &self.note
            && subject::same(&open.note.subject, subject_name)
            && subject::same(&open.note.name, note)
        {
            return;
        }
        // A conflict of the day is settled first: the note would hide it.
        if self.conflict.is_some() || !self.leave_note() {
            return;
        }
        // The day stays where it was; with autosave on, it is written first.
        if !self.prefs.manual_save {
            self.flush();
            if self.conflict.is_some() {
                return;
            }
        }
        let lang = self.lang();
        let Some(diary) = &self.diary else { return };
        let key = (subject_name.to_lowercase(), note.to_lowercase());
        if let Some(mut kept) = self.note_drafts.remove(&key) {
            kept.notes = self.notes_of(&kept.note.subject).unwrap_or_else(|| kept.notes.clone());
            self.note = Some(kept);
            return;
        }
        match diary.read_note(subject_name, note) {
            Ok(read) => {
                let notes = self.notes_of(&read.subject).unwrap_or_default();
                self.note = Some(NotePage {
                    seen: Some(read.base),
                    text: read.text.clone(),
                    note: read,
                    notes,
                    dirty_since: None,
                    conflict: None,
                });
            }
            Err(e) => self.error = Some(lang.describe(&e)),
        }
    }

    /// The notes of a subject for the list above the editor: those on disk and those kept unsaved
    /// that have no file yet. `None` when the folder cannot be read.
    pub fn notes_of(&self, subject_name: &str) -> Option<Vec<String>> {
        let mut notes = self.diary.as_ref()?.notes(subject_name).ok()?;
        for kept in self.note_drafts.values().filter(|k| subject::same(&k.note.subject, subject_name)) {
            if !notes.iter().any(|n| subject::same(n, &kept.note.name)) {
                notes.push(kept.note.name.clone());
            }
        }
        notes.sort_by_key(|n| (n != subject::PP, n.to_lowercase(), n.clone()));
        Some(notes)
    }

    /// Closes the note on screen: written first with autosave on, kept unsaved with it off. A
    /// note with a conflict to settle stays open. Returns whether it is closed.
    pub fn leave_note(&mut self) -> bool {
        let Some(open) = &self.note else { return true };
        if open.conflict.is_some() {
            return false;
        }
        if open.dirty_since.is_some() {
            if self.prefs.manual_save {
                if let Some(open) = self.note.take() {
                    self.note_drafts.insert(open.key(), open);
                }
                return true;
            }
            self.flush_note();
            if self.note.as_ref().is_some_and(|n| n.conflict.is_some() || n.dirty_since.is_some()) {
                return false;
            }
        }
        self.note = None;
        true
    }

    /// Writes the note on screen if it has changes.
    pub fn flush_note(&mut self) {
        let lang = self.lang();
        let (Some(diary), Some(open)) = (&self.diary, &mut self.note) else { return };
        if open.dirty_since.is_none() {
            return;
        }
        match diary.save_note(&open.note, &open.text, &computer_name(), &stamp()) {
            Ok(NoteSaved::Written { base }) => {
                open.note.base = Some(base);
                open.seen = Some(Some(base));
                open.dirty_since = None;
                if !open.notes.iter().any(|n| n == &open.note.name) {
                    open.notes = diary.notes(&open.note.subject).unwrap_or_else(|_| open.notes.clone());
                }
            }
            Ok(NoteSaved::Skipped) => open.dirty_since = None,
            Ok(NoteSaved::Conflict { copy, disk }) => {
                open.seen = Some(disk.base);
                open.conflict = Some((copy, disk));
                open.dirty_since = None;
                open.notes = diary.notes(&open.note.subject).unwrap_or_else(|_| open.notes.clone());
            }
            Err(e) => self.error = Some(lang.describe(&e)),
        }
    }

    /// Writes the kept notes, as Save does for the kept days. A kept note that changed on disk
    /// keeps its conflict to be settled: on screen if the screen is free, else when it is opened
    /// again. A conflict not yet settled is not saved again.
    pub fn save_note_drafts(&mut self) {
        let lang = self.lang();
        let Some(diary) = &self.diary else { return };
        for (key, mut kept) in std::mem::take(&mut self.note_drafts) {
            if kept.conflict.is_some() {
                self.note_drafts.insert(key, kept);
                continue;
            }
            match diary.save_note(&kept.note, &kept.text, &computer_name(), &stamp()) {
                Ok(NoteSaved::Written { .. } | NoteSaved::Skipped) => {}
                Ok(NoteSaved::Conflict { copy, disk }) => {
                    self.error = Some(format!("{}: {}", lang.strings().conflict_title, copy.display()));
                    kept.seen = Some(disk.base);
                    kept.conflict = Some((copy, disk));
                    kept.dirty_since = None;
                    self.note_drafts.insert(key, kept);
                }
                Err(e) => {
                    self.error = Some(lang.describe(&e));
                    self.note_drafts.insert(key, kept);
                }
            }
        }
        if self.note.is_none()
            && let Some(key) = self.note_drafts.iter().find(|(_, k)| k.conflict.is_some()).map(|(k, _)| k.clone())
        {
            self.note = self.note_drafts.remove(&key);
        }
    }

    /// Kept notes whose text is not on disk: those with a conflict have it in their copy.
    pub fn unsaved_note_drafts(&self) -> impl Iterator<Item = &NotePage> {
        self.note_drafts.values().filter(|k| k.conflict.is_none())
    }

    /// Reloads the note on screen if its file changed on disk and the editor has nothing unsaved.
    pub fn poll_note(&mut self) {
        let lang = self.lang();
        let (Some(diary), Some(open)) = (&self.diary, &mut self.note) else { return };
        if open.dirty_since.is_some() || open.conflict.is_some() {
            return;
        }
        let Ok(disk) = diary.read_note(&open.note.subject, &open.note.name) else { return };
        if Some(disk.base) == open.seen {
            return;
        }
        open.seen = Some(disk.base);
        if disk.base != open.note.base {
            open.text = disk.text.clone();
            open.note = disk;
            self.notice = Some((lang.strings().reloaded.to_owned(), 0.0));
        }
    }

    /// The conflict of the note: the text on disk goes in the editor.
    pub fn note_use_disk(&mut self) {
        let Some(open) = &mut self.note else { return };
        if let Some((_, disk)) = open.conflict.take() {
            open.text = disk.text.clone();
            open.note = disk;
            open.dirty_since = None;
        }
    }

    /// The conflict of the note: the editor's text goes over the version now on disk, which the
    /// sync client keeps in its history; the editor's text is in the conflict copy too.
    pub fn note_keep_mine(&mut self) {
        let Some(open) = &mut self.note else { return };
        if let Some((_, disk)) = open.conflict.take() {
            open.note = disk;
            open.dirty_since = Some(0.0);
        }
        self.flush_note();
    }

    /// The notes with unsaved changes, as `subject › note`.
    pub fn unsaved_notes(&self) -> Vec<String> {
        let pp = self.strings().pp_name;
        let shown = |n: &NotePage| format!("{} › {}", n.note.subject, n.title(pp));
        let mut list: Vec<String> = self.unsaved_note_drafts().map(shown).collect();
        if let Some(open) = self.note.as_ref().filter(|n| n.dirty_since.is_some()) {
            list.push(shown(open));
        }
        list.sort();
        list
    }
}
