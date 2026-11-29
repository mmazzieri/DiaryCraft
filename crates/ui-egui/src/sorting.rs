//! Sorting in the window: the thoughts of the day on screen, each with a button that moves it into
//! a note of a subject, and the links of the formatted view that lead to a day or a note.

use crate::app::{Action, Conflict, DiaryCraftApp, computer_name, open_with_system, stamp};
use crate::subjects::shown_name;
use chrono::NaiveDate;
use diarycraft_engine::speed_list::{self, Place, Thought};
use diarycraft_engine::{layout, subject};
use diarycraft_file::{Saved, Sort, Sorting};
use std::path::PathBuf;

/// The thought being sorted, and where the owner is sending it.
#[derive(Debug, Clone)]
pub struct SortForm {
    pub date: NaiveDate,
    pub number: u64,
    pub thought: Thought,
    pub subject: String,
    pub note: String,
}

impl DiaryCraftApp {
    /// Opens the form for a thought of the day on screen: the thought's `@subject` is chosen when
    /// the diary has it, and the note is named after its hint or first words.
    pub fn start_sort(&mut self, number: u64) {
        let Some(page) = &self.page else { return };
        let Some(item) = speed_list::items(&page.text).into_iter().find(|i| i.number == number) else { return };
        let subject = item
            .thought
            .subject
            .as_deref()
            .and_then(|wanted| self.subjects.iter().find(|s| subject::same(s, wanted)))
            .cloned()
            .unwrap_or_default();
        let note = speed_list::note_name(&item.thought);
        self.sorting = Some(SortForm { date: page.loaded.date, number, thought: item.thought, subject, note });
    }

    /// Sorts the thought of the form: the note first, then the day on screen with its line marked,
    /// saved with whatever the editor holds. The form stays open on an error that the owner can
    /// put right.
    pub fn do_sort(&mut self) {
        let lang = self.lang();
        let s = self.strings();
        let Some(form) = self.sorting.clone() else { return };
        if self.conflict.is_some() {
            self.error = Some(s.sort_locked.to_owned());
            return;
        }
        let note = match subject::name(&form.note) {
            Ok(note) => note,
            Err(reason) => {
                self.error = Some(lang.describe(&diarycraft_file::Error::BadName { name: form.note.clone(), reason }));
                return;
            }
        };
        // A note kept unsaved would no longer match its file once the thought is in it.
        let key = (form.subject.to_lowercase(), note.to_lowercase());
        if self.note_drafts.get(&key).is_some_and(|k| k.dirty_since.is_some() || k.conflict.is_some()) {
            self.error = Some(s.sort_note_unsaved.to_owned());
            return;
        }
        let (Some(diary), Some(page)) = (&mut self.diary, &mut self.page) else { return };
        if page.loaded.date != form.date {
            self.sorting = None;
            return;
        }
        // The day may have been reloaded from disk while the form was open: the thought is sorted
        // only if it is still the one the form shows.
        let current = speed_list::items(&page.text).into_iter().find(|i| i.number == form.number);
        if current.is_none_or(|i| i.thought != form.thought || i.sorted.is_some()) {
            self.error = Some(s.sort_changed.to_owned());
            self.sorting = None;
            return;
        }
        let sort = Sort { number: form.number, subject: &form.subject, note: Some(&note) };
        match diary.sort_thought(&page.loaded, &page.text, sort, &computer_name(), &stamp()) {
            Ok(Sorting::Done(done)) => {
                let place = Place { subject: done.note.subject.clone(), note: done.note.name.clone() };
                // The editor shows the day as it was written, line marked.
                page.text = done.text;
                match done.day {
                    Saved::Written { base, path } => {
                        page.loaded.written(base, path);
                        self.seen = Some(Some(base));
                        self.dirty_since = None;
                    }
                    Saved::Skipped => {}
                    Saved::Conflict { copy, disk } => {
                        self.seen = Some(disk.base);
                        self.conflict = Some(Conflict { copy, disk_text: disk.text.clone(), disk, comparing: false });
                        self.dirty_since = None;
                    }
                }
                let shown = format!("{} \u{203a} {}", place.subject, shown_name(&place.note, s.pp_name));
                self.notice = Some((format!("{} {} {} {shown}", s.thought_word, form.number, s.sorted_into), 0.0));
                self.error = None;
                self.sorting = None;
                self.refresh_recent();
            }
            Ok(Sorting::NoteConflict { copy }) => {
                self.error = Some(format!("{}: {}", s.conflict_title, copy.display()));
                self.sorting = None;
            }
            Err(e) => self.error = Some(lang.describe(&e)),
        }
    }

    /// Follows a link of the formatted view: a day or a note of the diary opens here, anything
    /// else with the program the system uses for it.
    pub fn open_link(&mut self, path: PathBuf) {
        if let Some(diary) = &self.diary
            && let Ok(inside) = path.strip_prefix(diary.root())
        {
            let parts: Vec<String> = inside.iter().map(|p| p.to_string_lossy().into_owned()).collect();
            match parts.as_slice() {
                [dir, name, file] if dir == subject::DIR => {
                    if let Some(note) = subject::note_of(file).map(str::to_owned) {
                        let name = name.clone();
                        self.open_note(&name, &note);
                        return;
                    }
                }
                [year, month, file] => {
                    if let Some((y, m)) = layout::year_month(year, month)
                        && let Some(entry) = layout::parse(y, m, file)
                    {
                        self.select(entry.date);
                        return;
                    }
                }
                _ => {}
            }
        }
        open_with_system(&path);
    }
}

/// The thoughts of the day on screen, above the editor: a Sort button for each one still to sort,
/// and the note it went to for each one sorted.
pub fn thoughts(ui: &mut egui::Ui, app: &mut DiaryCraftApp) {
    let s = app.strings();
    let Some(page) = &app.page else { return };
    let items = speed_list::items(&page.text);
    if items.is_empty() {
        return;
    }
    let locked = app.conflict.is_some();
    let title = format!("{} ({})", s.thoughts, items.len());
    // However many thoughts, the editor below keeps most of the height.
    let most = (ui.available_height() * 0.3).max(80.0);
    egui::CollapsingHeader::new(title).id_salt("thoughts").default_open(true).show(ui, |ui| {
        egui::ScrollArea::vertical().id_salt("thoughts_list").max_height(most).auto_shrink([false, true]).show(
            ui,
            |ui| {
                thought_rows(ui, app, &items, locked);
            },
        );
    });
}

fn thought_rows(ui: &mut egui::Ui, app: &mut DiaryCraftApp, items: &[speed_list::Item], locked: bool) {
    let s = app.strings();
    for item in items {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(format!("{}.", item.number)).weak());
            if let Some(hint) = &item.thought.hint {
                ui.label(egui::RichText::new(hint).strong());
            }
            ui.label(&item.thought.text);
            match &item.sorted {
                Some(place) => {
                    ui.label(egui::RichText::new("\u{2192}").weak());
                    let shown = format!("{} \u{203a} {}", place.subject, shown_name(&place.note, s.pp_name));
                    if ui.link(shown).clicked() {
                        app.actions.push(Action::OpenSubjectNote(place.subject.clone(), place.note.clone()));
                    }
                }
                None => {
                    let button = ui.add_enabled(!locked, egui::Button::new(s.sort_open).small());
                    if button.on_hover_text(s.sort_tip).clicked() {
                        app.actions.push(Action::StartSort(item.number));
                    }
                }
            }
        });
    }
}

/// The form that sends a thought to a note of a subject.
pub fn sort_window(ctx: &egui::Context, app: &mut DiaryCraftApp) {
    let s = app.strings();
    let subjects = app.subjects.clone();
    // The notes of the chosen subject, offered as choices; the purpose page and conflict copies
    // are not places for a thought.
    let notes: Vec<String> = app
        .sorting
        .as_ref()
        .filter(|f| !f.subject.is_empty())
        .and_then(|f| app.notes_of(&f.subject))
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n != subject::PP && !subject::is_conflict_copy(n))
        .collect();
    let Some(form) = &mut app.sorting else { return };
    let mut open = true;
    let (mut go, mut cancel) = (false, false);
    egui::Window::new(s.sort_title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .open(&mut open)
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(format!("{}.", form.number)).weak());
                if let Some(hint) = &form.thought.hint {
                    ui.label(egui::RichText::new(hint).strong());
                }
                ui.label(&form.thought.text);
            });
            ui.add_space(6.0);
            if subjects.is_empty() {
                ui.label(s.sort_no_subjects);
            } else {
                egui::Grid::new("sort_form").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                    ui.label(s.subject);
                    let chosen = if form.subject.is_empty() { "\u{2014}".to_owned() } else { form.subject.clone() };
                    egui::ComboBox::from_id_salt("sort_subject").selected_text(chosen).width(220.0).show_ui(ui, |ui| {
                        for name in &subjects {
                            ui.selectable_value(&mut form.subject, name.clone(), name);
                        }
                    });
                    ui.end_row();
                    ui.label(s.note);
                    ui.add(egui::TextEdit::singleline(&mut form.note).hint_text(s.sort_note_hint).desired_width(220.0));
                    ui.end_row();
                });
                if !notes.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(format!("{}:", s.notes)).weak());
                        for note in &notes {
                            if ui.selectable_label(subject::same(note, &form.note), note).clicked() {
                                form.note = note.clone();
                            }
                        }
                    });
                }
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let ready = !form.subject.is_empty() && !form.note.trim().is_empty();
                if ui.add_enabled(ready, egui::Button::new(egui::RichText::new(s.sort).strong())).clicked() {
                    go = true;
                }
                if ui.button(s.cancel).clicked() {
                    cancel = true;
                }
            });
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                cancel = true;
            }
        });
    if go {
        app.actions.push(Action::DoSort);
    }
    if cancel || !open {
        app.actions.push(Action::CancelSort);
    }
}
