//! Draws the library: sources on the left, tracks on the right.

use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use eframe::egui::{
    self, Rect, Sense, Stroke, TextStyle, WidgetInfo,
    accesskit::Role,
    pos2,
    text::{LayoutJob, TextWrapping},
    vec2,
};
use looped_engine::{DECKS, DeckId};

use super::columns::{Column, GAP};
use super::details::{Details, length};
use super::lists::QUEUE;
use super::panel;
use super::rating::{counted, plays, show_stars};
use super::{Entry, Focus, Kind, Library, Playing, Source, track_key, written_bpm};
use crate::covers::Size;
use crate::desktop::local_date;
use crate::icons::{self, Icon};
use crate::key::Key;
use crate::prelisten::Heard;
use crate::style::{self, BUTTON, Button, DIM, EDGE, INK, LIGHTER};
use crate::waveform_view;

const SOURCES_WIDTH: f32 = 210.0;
/// Of the button that makes the library large.
const LARGE: egui::Vec2 = vec2(28.0, 26.0);
const SOURCE_HEIGHT: f32 = 26.0;
/// In a low window, where every track counts, and otherwise.
const ROW_HEIGHTS: [f32; 2] = [24.0, 28.0];
const HEADINGS_HEIGHT: f32 = 24.0;
/// Before the title, for the letter of the deck where the track is.
const BADGES_WIDTH: f32 = 28.0;
const BADGE: f32 = 18.0;
/// How much lower than its row a cover is.
const COVER_GAP: f32 = 4.0;
/// Width of the button to prelisten a row.
const PRELISTEN: f32 = 28.0;
/// The size of a star, at most.
const STAR: f32 = 14.0;
/// After it, for the place in the queue, or for when the track was played.
const MARK_WIDTH: f32 = 38.0;
/// With fewer files to be read, nobody has the time to wonder.
const MANY_FILES: usize = 50;

/// The columns that are drawn, and where.
type Layout = Vec<(Column, egui::Rangef)>;

/// Path of the track being dragged.
pub type Dragged = std::path::PathBuf;

/// What the user asked for, that the library cannot do by itself.
#[derive(Clone, Copy, PartialEq)]
pub enum Request {
    AddFolder,
    /// Look for BPM and key of the tracks of the source.
    Analyse,
    StopAnalysing,
    NewNight,
    /// Make the library large, or no longer.
    Resize,
    /// Put the selected track on a deck.
    Load(DeckId),
    /// Hear the selected track in the headphones, or stop.
    Prelisten,
    /// Hear it from a point, from 0 to 1.
    PrelistenFrom(f64),
}

/// What the library has to know of the rest of the window.
pub struct Around<'a> {
    pub can_add: bool,
    /// How many tracks have been analysed, and out of how many.
    pub analysing: Option<(usize, usize)>,
    /// The tracks on the decks.
    pub loaded: [Option<&'a Path>; DECKS],
    /// The one to go on from.
    pub playing: Option<Playing>,
    /// Whether there are headphones.
    pub can_prelisten: bool,
    /// The track heard in them without a deck.
    pub heard: Option<Heard<'a>>,
    pub is_large: bool,
    /// Whether the window is low.
    pub is_low: bool,
    /// Whether there is room for the panel of the track.
    pub has_panel: bool,
    /// The decks chosen on each side.
    pub chosen: [DeckId; 2],
}

/// What was chosen with a right click on a track.
enum Choice {
    Queue(Arc<Entry>),
    AddTo(i64, Arc<Entry>),
    RemoveFrom(i64, Arc<Entry>),
    NotPlayed(Arc<Entry>),
    Rate(Arc<Entry>, u8),
}

impl Around<'_> {
    /// If this is the track heard in the headphones.
    pub(super) fn hears(&self, entry: &Entry) -> Option<Heard<'_>> {
        self.heard.filter(|heard| heard.path == entry.path)
    }

    /// Without its name and its size.
    pub(super) fn prelisten_button(&self, entry: &Entry) -> Button<'static> {
        let heard = self.hears(entry);
        let is_reading = heard.is_some_and(|heard| heard.is_reading);
        Button {
            hint: match heard {
                _ if !self.can_prelisten => "the headphones need a sound card with 4 channels",
                _ if !entry.exists => "the file is not there",
                Some(_) if is_reading => "reading the file. Press again to give up",
                Some(_) => "press again to stop",
                None => "in the headphones, without loading it",
            },
            icon: Some(if is_reading {
                Icon::Clock
            } else {
                Icon::Headphones
            }),
            selected: heard.is_some(),
            enabled: self.can_prelisten && entry.exists,
            ..Default::default()
        }
    }
}

impl Library {
    pub fn show(&mut self, ui: &mut egui::Ui, around: &Around) -> Option<Request> {
        let analysing = around.analysing;
        // Those at the end of the bar.
        let corner = 1 + usize::from(around.has_panel);
        let corner = corner as f32 * (LARGE.x + ui.spacing().item_spacing.x);
        let mut request = None;
        self.drop_hint = None;
        let bar = ui.available_rect_before_wrap();
        let bar = ui.horizontal(|ui| {
            // The last buttons are always in the same place, whatever comes before.
            ui.set_max_width(bar.width() - corner);
            self.show_search(ui);
            let matches = Button {
                selected: self.matches,
                ..button(
                    "Matches",
                    "only the tracks that go well with the one playing",
                    "Matches",
                    Some(Icon::Tick),
                )
            };
            if matches.show(ui).clicked() {
                self.matches = !self.matches;
                self.reveal = true;
                self.list();
            }
            let add = Button {
                enabled: around.can_add,
                ..button(
                    "Add folder",
                    "with its tracks",
                    "Add folder",
                    Some(Icon::Folder),
                )
            };
            if add.show(ui).clicked() {
                request = Some(Request::AddFolder);
            }
            let source = self.sources.get(self.source);
            if source.is_some_and(|source| source.folder().is_some()) {
                let remove = button(
                    "Remove folder",
                    "its files stay where they are",
                    "Remove folder",
                    None,
                );
                if remove.show(ui).clicked() {
                    self.remove_folder();
                }
            }
            self.show_new_playlist(ui);
            if self.show_own_buttons(ui) {
                request = Some(Request::NewNight);
            }
            if analysing.is_some() {
                let hint = "the tracks done so far keep their BPM and key";
                if button("Stop", hint, "Stop", None).show(ui).clicked() {
                    request = Some(Request::StopAnalysing);
                }
            } else {
                let hint = "finds BPM and key of the tracks of this source";
                let analyse = button("Analyse", hint, "Analyse", Some(Icon::Grid));
                if analyse.show(ui).clicked() {
                    request = Some(Request::Analyse);
                }
            }
            let hint = "reads Serato and the folders again";
            let refresh = button("Refresh library", hint, "", Some(Icon::Refresh));
            if refresh.show(ui).clicked() {
                self.refresh();
            }
            if let Some((done, total)) = analysing {
                ui.label(format!("Analysing {done} of {total}"));
            }
            ui.weak(match self.shown.len() {
                1 => "1 track".into(),
                count => format!("{count} tracks"),
            });
            if self.matches {
                match (self.reference(), self.unknown) {
                    (Err(reason), _) => ui.add(egui::Label::new(reason).truncate()),
                    (Ok(_), 0) => ui.weak(""),
                    (Ok(_), count) => {
                        let text = format!("{count} without BPM or key");
                        ui.add(egui::Label::new(egui::RichText::new(text).weak()).truncate())
                    }
                };
            }
            if self.is_reading() {
                ui.weak("Reading...");
            }
            if let Some((done, total)) = self.details.progress()
                && total > MANY_FILES
            {
                let text = format!("Reading files, {done} of {total}");
                ui.add(egui::Label::new(egui::RichText::new(text).weak()).truncate());
            }
            for message in [&self.notice, &self.message].into_iter().flatten() {
                ui.add(egui::Label::new(message).truncate());
            }
        });
        let bar = bar.response.rect.with_max_x(ui.max_rect().right());
        let place = vec2(corner - ui.spacing().item_spacing.x, LARGE.y);
        let place = egui::Align2::RIGHT_CENTER.align_size_within_rect(place, bar);
        let large = Button {
            selected: around.is_large,
            size: LARGE,
            ..button(
                "Large library",
                "in place of decks and mixer",
                "",
                Some(Icon::Taller),
            )
        };
        let layout = egui::Layout::left_to_right(egui::Align::Center);
        let mut corner = ui.new_child(egui::UiBuilder::new().max_rect(place).layout(layout));
        if around.has_panel {
            let hint = "cover, wave and details of the selected track";
            let panel = Button {
                selected: self.shows_panel,
                size: LARGE,
                ..button("Track panel", hint, "", Some(Icon::Panel))
            };
            if panel.show(&mut corner).clicked() {
                self.shows_panel = !self.shows_panel;
            }
        }
        if large.show(&mut corner).clicked() {
            request = Some(Request::Resize);
            self.reveal = true;
        }
        let mut area = ui.available_rect_before_wrap();
        if around.has_panel && self.shows_panel {
            let list;
            (list, area) = area.split_left_right_at_x(area.right() - panel::WIDTH);
            let panel = area.with_min_x(area.left() + 6.0);
            ui.painter().rect_filled(panel, 4.0, style::WELL);
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(panel));
            request = self.show_panel(&mut ui, around).or(request);
            area = list;
        }
        let (sources, tracks) = area.split_left_right_at_x(area.left() + SOURCES_WIDTH);
        for (rect, focus) in [(sources, Focus::Sources), (tracks, Focus::Tracks)] {
            if self.focus == focus {
                let stroke = Stroke::new(1.0, EDGE);
                let inside = egui::StrokeKind::Inside;
                ui.painter().rect_stroke(rect, 4.0, stroke, inside);
            }
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(3.0)));
            match focus {
                Focus::Sources => self.show_sources(&mut ui),
                Focus::Tracks => request = self.show_tracks(&mut ui, around).or(request),
            }
        }
        self.reveal = false;
        request
    }

    /// The button to make a playlist, empty or with what is in the list.
    fn show_new_playlist(&mut self, ui: &mut egui::Ui) {
        let hint = "makes one, also with the tracks listed now";
        let new = button("New playlist", hint, "New playlist", Some(Icon::Disc)).show(ui);
        if new.clicked() {
            self.name.clear();
        }
        let mut with = None;
        stay_open(&new).show(|ui| {
            name_field(ui, &mut self.name);
            if ui.button("Create empty").clicked() {
                with = Some(false);
            }
            let text = format!("With the {} tracks listed", self.shown.len());
            let all = egui::Button::new(text);
            if ui.add_enabled(!self.shown.is_empty(), all).clicked() {
                with = Some(true);
            }
            if with.is_some() {
                ui.close();
            }
        });
        if let Some(with_all) = with {
            let shown = 0..if with_all { self.shown.len() } else { 0 };
            let tracks = shown.map(|row| self.shown_track(row).clone()).collect();
            let name = std::mem::take(&mut self.name);
            self.new_playlist(&name, tracks);
        }
    }

    /// The buttons for the lists of looped, on the one that is open. Returns whether to begin a
    /// new night.
    fn show_own_buttons(&mut self, ui: &mut egui::Ui) -> bool {
        let Some(source) = self.sources.get(self.source) else {
            return false;
        };
        let is_empty = source.tracks.is_empty();
        if source.is_playlist() {
            let source_name = source.name.clone();
            let rename = button("Rename", "this playlist", "Rename", None).show(ui);
            if rename.clicked() {
                self.name.clone_from(&source_name);
            }
            let mut is_done = false;
            stay_open(&rename).show(|ui| {
                name_field(ui, &mut self.name);
                is_done = ui.button("Save name").clicked();
                if is_done {
                    ui.close();
                }
            });
            if is_done {
                let name = std::mem::take(&mut self.name);
                self.rename(&name);
            }
            let question = format!("Delete {source_name}? The files stay where they are.");
            let delete = button("Delete", "this playlist, not its files", "Delete", None);
            if confirm(ui, delete, &question, "Yes, delete it") {
                self.delete_playlist();
            }
        } else if matches!(source.kind, Kind::List(QUEUE)) {
            let empty = Button {
                enabled: !is_empty,
                ..button("Empty", "takes every track out of the queue", "Empty", None)
            };
            if confirm(ui, empty, "Empty the queue?", "Yes, empty it") {
                self.empty_queue();
            }
        } else if matches!(source.kind, Kind::Tonight) {
            let new = Button {
                enabled: !is_empty,
                ..button(
                    "New night",
                    "no track is marked any more",
                    "New night",
                    None,
                )
            };
            let question = "Begin a new night? This one stays below, among the past ones.";
            return confirm(ui, new, question, "Yes, begin");
        }
        false
    }

    /// What would happen to the track being dragged, if it were let go in the library now.
    pub fn drop_hint(&self) -> Option<&str> {
        self.drop_hint.as_deref()
    }

    /// Whether the user is writing what to look for.
    pub fn is_searching(&self, ui: &egui::Ui) -> bool {
        ui.memory(|memory| memory.has_focus(search_id()))
    }

    pub fn start_searching(&self, ui: &egui::Ui) {
        ui.memory_mut(|memory| memory.request_focus(search_id()));
    }

    pub fn stop_searching(&self, ui: &egui::Ui) {
        ui.memory_mut(|memory| memory.surrender_focus(search_id()));
    }

    fn show_search(&mut self, ui: &mut egui::Ui) {
        let field = egui::TextEdit::singleline(&mut self.search)
            .id(search_id())
            .hint_text("Search")
            .margin(egui::Margin {
                left: 28,
                right: 8,
                top: 5,
                bottom: 5,
            })
            .desired_width(SOURCES_WIDTH + 90.0);
        let search = style::field(ui, field);
        let centre = search.rect.left_center() + vec2(15.0, 0.0);
        icons::paint(ui.painter(), Icon::Search, centre, 14.0, DIM);
        search.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, "Search"));
        if search.changed() {
            self.reveal = true;
            self.list();
        }
    }

    fn show_sources(&mut self, ui: &mut egui::Ui) {
        let (mut chosen, mut dropped, mut drop_hint) = (None, None, None);
        ui.spacing_mut().item_spacing.y = 1.0;
        // As many whole rows as there is room for.
        let row = SOURCE_HEIGHT + ui.spacing().item_spacing.y;
        let room = (ui.available_height() / row).floor().max(1.0) * row;
        let scroll = egui::ScrollArea::vertical()
            .id_salt("sources")
            .min_scrolled_height(room)
            .max_height(room);
        scroll.auto_shrink(false).show(ui, |ui| {
            for (index, source) in self.sources.iter().enumerate() {
                let is_revealed = index == self.source && self.reveal;
                let place = Rect::from_min_size(ui.cursor().min, vec2(1.0, SOURCE_HEIGHT));
                // A scroll area shows a few points more than its room.
                if !is_revealed && !ui.is_rect_visible(place.shrink(4.0)) {
                    ui.allocate_space(place.size());
                    continue;
                }
                let response = show_source(ui, source, index == self.source);
                if let Kind::List(id) = source.kind {
                    if response.dnd_hover_payload::<Dragged>().is_some() {
                        drop_hint = Some(format!("Add to {}", source.name));
                    }
                    if let Some(track) = response.dnd_release_payload::<Dragged>() {
                        dropped = Some((id, track));
                    }
                }
                if let Some(folder) = source.folder() {
                    let path = folder.path.display().to_string();
                    if response.clone().on_hover_text(path).clicked() {
                        chosen = Some(index);
                    }
                } else if response.clicked() {
                    chosen = Some(index);
                }
                if is_revealed {
                    response.scroll_to_me(None);
                }
            }
        });
        if let Some(index) = chosen {
            self.focus = Focus::Sources;
            self.choose_source(index);
        }
        self.drop_hint = drop_hint;
        if let Some((id, path)) = dropped {
            let mut tracks = self.sources.iter().flat_map(|source| &source.tracks);
            let entry = tracks.find(|entry| entry.path == *path).cloned();
            self.add_to(id, entry);
        }
    }

    fn show_tracks(&mut self, ui: &mut egui::Ui, around: &Around) -> Option<Request> {
        let (loaded, playing) = (around.loaded, around.playing);
        let row_height = ROW_HEIGHTS[usize::from(!around.is_low)];
        let heard = playing.and_then(|playing| Some((playing.deck, playing.key?)));
        // Room for the scroll bar.
        let width = ui.available_width() - 12.0;
        let layout = self.columns.layout(width - BADGES_WIDTH - MARK_WIDTH);
        self.show_headings(ui, width, &layout);
        let order = *self.order_mut();

        ui.spacing_mut().item_spacing.y = 0.0;
        let selected = self.selected_row();
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("tracks")
            .auto_shrink(false);
        let count = self.shown.len();
        if self.reveal {
            // Rows out of sight are not drawn, so they cannot ask to be seen.
            let row = selected.unwrap_or(0) as f32 * row_height;
            let room = ui.available_height();
            // Asked to go past the end, egui would do it, and come back at the next redraw.
            let last = (count as f32 * row_height - room).max(0.0);
            scroll = scroll.vertical_scroll_offset((row - room / 2.0).clamp(0.0, last));
        }
        // Only as they were put, or nobody could tell what "before this one" means.
        let source = self.sources.get(self.source);
        let list = source.and_then(|source| match source.kind {
            Kind::List(id) => Some(id),
            _ => None,
        });
        let is_night = source.is_some_and(|source| !source.times.is_empty());
        let is_whole = source.is_some_and(|source| source.tracks.len() == count);
        let can_move = list.is_some() && order.is_none() && is_whole;
        // Crates look like playlists, but their order belongs to Serato.
        let is_crate = source.is_some_and(|source| {
            matches!(source.kind, Kind::Serato) && source.name != super::serato::WHOLE
        });
        let (mut choice, mut moved) = (None, None);
        let mut request = None;
        scroll.show_rows(ui, row_height, count, |ui, rows: Range<usize>| {
            // Drawn at the end, so that the rows do not change when one appears.
            let mut prelistens = Vec::new();
            for row in rows {
                let (rect, response) =
                    ui.allocate_exact_size(vec2(width, row_height), Sense::click_and_drag());
                let entry = self.shown_track(row).clone();
                let is_selected = selected == Some(row);
                response.widget_info(|| {
                    let name = format!("{}, {}", entry.title, entry.artist);
                    WidgetInfo::selected(Role::ListItem, entry.exists, is_selected, name)
                });
                let bpm = written_bpm(&self.analysed, &entry);
                let fill = match () {
                    () if is_selected => LIGHTER,
                    () if response.hovered() => BUTTON,
                    () if row % 2 == 0 => ui.visuals().faint_bg_color,
                    () => egui::Color32::TRANSPARENT,
                };
                ui.painter().rect_filled(rect, 3.0, fill);
                // Among those played it would tell nothing.
                let is_played = !is_night && self.played.contains_key(&entry.key);
                let details = self.details.of(&entry);
                draw(ui, rect, &layout, &entry, &bpm, &details, is_played);
                if let Some(cell) = cell(rect, &layout, Column::Cover) {
                    let place = Rect::from_center_size(
                        cell.center(),
                        egui::Vec2::splat(row_height - COVER_GAP),
                    );
                    let cover = self.covers.get(&entry.key, &entry.path, Size::Small);
                    style::cover(ui.painter(), place, cover, EDGE);
                    if cover.is_some() {
                        let text = format!("Cover of {}", entry.title);
                        style::say(ui, place, ("cover", row), &text);
                    }
                }
                if let Some(cell) = cell(rect, &layout, Column::Wave)
                    && let Some(wave) = self.waves.get(&entry.key)
                {
                    let cell = cell.shrink2(vec2(0.0, 3.0));
                    waveform_view::small(ui.painter(), cell, wave);
                    let text = format!("Wave of {}", entry.title);
                    style::say(ui, cell, ("wave", row), &text);
                }
                if let Some(about) = bpm.strip_prefix('~')
                    && let Some(cell) = cell(rect, &layout, Column::Bpm)
                {
                    let text = format!("{} is at about {about} BPM", entry.title);
                    style::say(ui, cell, format!("about {row}"), &text);
                }
                let is_analysed = self
                    .analysed
                    .get(&entry.key)
                    .is_some_and(|k| k.key.is_some());
                let key = track_key(&self.analysed, &entry);
                if (is_analysed || key.is_some())
                    && let Some(cell) = cell(rect, &layout, Column::Key)
                {
                    show_key(ui, cell, &entry, key, heard);
                }
                self.show_mark(ui, rect, row, &entry);
                let is_here = |deck: &DeckId| loaded[*deck as usize] == Some(&entry.path);
                show_badges(ui, rect, DeckId::ALL.into_iter().filter(is_here).collect());
                if entry.exists {
                    response.dnd_set_drag_payload(Dragged::from(&entry.path));
                }
                if is_crate
                    && let Some(path) = response.dnd_hover_payload::<Dragged>()
                    && *path != entry.path
                {
                    self.drop_hint = Some("Serato crate: to reorder it, make a playlist".into());
                }
                if can_move && response.dnd_hover_payload::<Dragged>().is_some() {
                    let pointer = ui.ctx().pointer_latest_pos().unwrap_or(rect.min);
                    let is_after = pointer.y > rect.center().y;
                    let y = if is_after { rect.bottom() } else { rect.top() };
                    ui.painter().hline(rect.x_range(), y, Stroke::new(2.0, INK));
                    self.drop_hint = Some("Move here".into());
                    if let Some(path) = response.dnd_release_payload::<Dragged>() {
                        moved = Some((path, row + usize::from(is_after)));
                    }
                }
                let is_pressed = response.is_pointer_button_down_on() || response.clicked();
                response.context_menu(|ui| {
                    choice = self.show_choices(ui, &entry, list).or(choice.take());
                });
                if is_pressed && !is_selected {
                    self.selected = Some(entry.path.clone());
                    self.focus = Focus::Tracks;
                }
                let is_under_mouse =
                    ui.rect_contains_pointer(rect) && !egui::DragAndDrop::has_any_payload(ui.ctx());
                if (is_under_mouse || around.hears(&entry).is_some())
                    && let Some(cell) = cell(rect, &layout, Column::Title)
                {
                    prelistens.push((cell, entry));
                }
            }
            for (cell, entry) in prelistens {
                let size = vec2(PRELISTEN, cell.height() - 4.0);
                let place = egui::Align2::RIGHT_CENTER.align_size_within_rect(size, cell);
                let builder = egui::UiBuilder::new()
                    .id_salt(("prelisten", &entry.key))
                    .max_rect(place);
                let button = Button {
                    name: format!("Prelisten {}", entry.title),
                    size,
                    ..around.prelisten_button(&entry)
                };
                if button.show(&mut ui.new_child(builder)).clicked() {
                    self.selected = Some(entry.path.clone());
                    self.focus = Focus::Tracks;
                    request = Some(Request::Prelisten);
                }
            }
        });
        match choice {
            Some(Choice::Queue(entry)) => self.queue_or_not(&entry),
            Some(Choice::AddTo(id, entry)) => self.add_to(id, [entry]),
            Some(Choice::RemoveFrom(id, entry)) => self.remove_from(id, &entry.key),
            Some(Choice::NotPlayed(entry)) => self.was_not_played(&entry.key),
            Some(Choice::Rate(entry, stars)) => self.rate(&entry.key, stars),
            None => {}
        }
        if let Some((path, place)) = moved {
            self.move_to(&path, place);
        }
        request
    }

    /// The names of the columns: a click sorts, a right click chooses which ones are shown, and
    /// their left edges can be dragged.
    fn show_headings(&mut self, ui: &mut egui::Ui, width: f32, layout: &Layout) {
        let order = *self.order_mut();
        let (row, mut all) = ui.allocate_exact_size(vec2(width, HEADINGS_HEIGHT), Sense::click());
        let (mut sorted, mut widened) = (None, None);
        for (column, _) in layout {
            let Some(cell) = cell(row, layout, *column) else {
                continue;
            };
            let order = match order {
                Some((sorted, false)) if sorted == *column => " A-Z",
                Some((sorted, true)) if sorted == *column => " Z-A",
                _ => "",
            };
            let text = format!("{}{order}", column.name());
            let text = egui::RichText::new(text).font(style::bold(11.5)).color(DIM);
            let place = egui::UiBuilder::new()
                .max_rect(cell)
                .layout(egui::Layout::left_to_right(egui::Align::Center));
            let mut place = ui.new_child(place);
            let heading = match column {
                // Too narrow for a word, and it needs none.
                Column::Cover => continue,
                Column::Wave => place.add(egui::Label::new(text).selectable(false).truncate()),
                _ => place.add(egui::Button::new(text).frame(false).truncate()),
            };
            if heading.clicked() && column.is_text() {
                sorted = Some(*column);
            }
            all |= heading;
            // The title takes what is left, so its edge is that of the others.
            if *column == Column::Title {
                continue;
            }
            let edge = Rect::from_x_y_ranges(cell.left() - GAP..=cell.left(), row.y_range());
            let id = ui.scope_id().with(("edge", column.name()));
            let edge = ui.interact(edge, id, Sense::drag());
            let edge = edge.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            if edge.hovered() || edge.dragged() {
                let stroke = Stroke::new(1.0, if edge.dragged() { INK } else { EDGE });
                ui.painter()
                    .vline(edge.rect.center().x, row.y_range(), stroke);
            }
            if edge.dragged() {
                widened = Some((*column, -edge.drag_delta().x));
            }
        }
        if let Some(column) = sorted {
            self.sort_by(column);
        }
        if let Some((column, by)) = widened {
            let room = width - BADGES_WIDTH - MARK_WIDTH;
            self.columns.widen(column, by, room);
        }
        let close = egui::PopupCloseBehavior::CloseOnClickOutside;
        egui::Popup::context_menu(&all)
            .close_behavior(close)
            .show(|ui| {
                let choices = Column::ALL.into_iter();
                for column in choices.filter(|column| !column.is_always_shown()) {
                    let mut shown = self.columns.is_shown(column);
                    if ui.checkbox(&mut shown, column.name()).changed() {
                        self.columns.show(column, shown);
                    }
                }
                let is_drawn = |column| layout.iter().any(|(drawn, _)| *drawn == column);
                let mut shown = Column::ALL.into_iter();
                if shown.any(|column| self.columns.is_shown(column) && !is_drawn(column)) {
                    ui.weak("There is no room for all of them");
                }
                ui.separator();
                if ui.button("Usual columns").clicked() {
                    self.columns = Default::default();
                    ui.close();
                }
            });
    }

    /// What can be done with a track. `list` is the queue or the playlist it is shown in.
    fn show_choices(
        &self,
        ui: &mut egui::Ui,
        entry: &Arc<Entry>,
        list: Option<i64>,
    ) -> Option<Choice> {
        let rating = self.details.of(entry).rating;
        let mut choice = show_stars(ui, rating).map(|stars| Choice::Rate(entry.clone(), stars));
        let queue = if self.queued.contains_key(&entry.key) {
            "Remove from Up next"
        } else {
            "Add to Up next"
        };
        if ui.button(queue).clicked() {
            choice = Some(Choice::Queue(entry.clone()));
        }
        let playlists = self.sources.iter().filter(|source| source.is_playlist());
        for source in playlists {
            if let Kind::List(id) = source.kind
                && list != Some(id)
                && ui.button(format!("Add to {}", source.name)).clicked()
            {
                choice = Some(Choice::AddTo(id, entry.clone()));
            }
        }
        if let Some(id) = list.filter(|id| *id != QUEUE)
            && ui.button("Remove from this playlist").clicked()
        {
            choice = Some(Choice::RemoveFrom(id, entry.clone()));
        }
        if self.played.contains_key(&entry.key) && ui.button("Not played").clicked() {
            choice = Some(Choice::NotPlayed(entry.clone()));
        }
        if choice.is_some() {
            ui.close();
        }
        choice
    }

    /// The place of a track in the queue, or when it was played.
    fn show_mark(&self, ui: &egui::Ui, row: Rect, index: usize, entry: &Entry) {
        let room = Rect::from_min_size(
            row.min + vec2(BADGES_WIDTH, 0.0),
            vec2(MARK_WIDTH - 4.0, row.height()),
        );
        let font = egui::FontId::proportional(11.0);
        let centre = egui::Align2::CENTER_CENTER;
        // In a past night, the time is that of then.
        let times = &self.sources[self.source].times;
        let time = times.get(self.shown[index]).or(self.played.get(&entry.key));
        let text = if let Some(place) = self.queued.get(&entry.key) {
            let text = place.to_string();
            let width = 18.0_f32.max(8.0 + 7.0 * text.len() as f32);
            let edge = Rect::from_center_size(room.center(), vec2(width, 16.0));
            let inside = egui::StrokeKind::Inside;
            let stroke = Stroke::new(1.0, INK);
            ui.painter().rect_stroke(edge, 4.0, stroke, inside);
            let painter = ui.painter();
            painter.text(room.center(), centre, text, style::bold(11.0), INK);
            format!("{} is number {place} in Up next", entry.title)
        } else if let Some(time) = time {
            // Without the date.
            let hour = time.rsplit(' ').next().unwrap_or_default();
            ui.painter().text(room.center(), centre, hour, font, DIM);
            format!("{} was played at {hour}", entry.title)
        } else {
            return;
        };
        style::say(ui, room, ("mark", row.top().to_bits()), &text);
    }
}

fn button<'a>(name: &str, hint: &'a str, text: &'a str, icon: Option<Icon>) -> Button<'a> {
    Button {
        name: name.into(),
        hint,
        text,
        icon,
        ..Default::default()
    }
}

/// What a button opens to write or to answer. It closes with a click elsewhere.
fn stay_open(button: &egui::Response) -> egui::Popup<'_> {
    let close = egui::PopupCloseBehavior::CloseOnClickOutside;
    egui::Popup::menu(button).close_behavior(close)
}

fn search_id() -> egui::Id {
    egui::Id::unique("search")
}

fn name_field(ui: &mut egui::Ui, name: &mut String) {
    let field = egui::TextEdit::singleline(name)
        .hint_text("Name")
        .desired_width(220.0);
    style::field(ui, field).accessible_name("Playlist name");
}

/// A button that asks before doing something. Returns whether the answer was yes.
fn confirm(ui: &mut egui::Ui, button: Button, question: &str, yes: &str) -> bool {
    let response = button.show(ui);
    let mut is_sure = false;
    stay_open(&response).show(|ui| {
        ui.label(question);
        is_sure = ui.button(yes).clicked();
        if is_sure {
            ui.close();
        }
    });
    is_sure
}

/// A row of the list of sources.
fn show_source(ui: &mut egui::Ui, source: &Source, is_chosen: bool) -> egui::Response {
    let size = vec2(ui.available_width(), SOURCE_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let label = format!("{} ({})", source.name, source.tracks.len());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, is_chosen, &label));
    let (fill, colour) = match (is_chosen, response.hovered()) {
        (true, _) => (LIGHTER, INK),
        (false, true) => (BUTTON, INK),
        (false, false) => (egui::Color32::TRANSPARENT, DIM),
    };
    ui.painter().rect_filled(rect, 4.0, fill);
    let icon = match &source.kind {
        Kind::Folder(_) => Icon::Folder,
        Kind::Serato if source.name == super::serato::WHOLE => Icon::List,
        Kind::List(QUEUE) => Icon::Play,
        Kind::Tonight | Kind::Night(_) => Icon::Clock,
        Kind::Serato | Kind::List(_) => Icon::Disc,
    };
    let centre = rect.left_center() + vec2(16.0, 0.0);
    icons::paint(ui.painter(), icon, centre, 14.0, colour);
    let text = Rect::from_min_max(pos2(rect.left() + 30.0, rect.top()), rect.max);
    write(ui, text, &label, colour);
    response
}

/// Text on a line. If its room is not enough, it ends with "…".
pub(super) fn write(ui: &egui::Ui, room: Rect, text: &str, colour: egui::Color32) {
    let font = TextStyle::Body.resolve(ui.style());
    let mut job = LayoutJob::simple_singleline(text.into(), font, colour);
    job.wrap = TextWrapping::truncate_at_width(room.width());
    let galley = ui.painter().layout_job(job);
    let corner = room.left_center() - vec2(0.0, galley.size().y / 2.0);
    ui.painter().galley(corner, galley, colour);
}

/// The letters of the decks where a track is.
fn show_badges(ui: &egui::Ui, row: Rect, decks: Vec<DeckId>) {
    if decks.is_empty() {
        return;
    }
    // More than one get smaller, in the same place: two on each line.
    let columns = decks.len().min(2);
    let lines = decks.len().div_ceil(2);
    let size = vec2(
        if columns == 1 { BADGE } else { 12.0 },
        if lines == 1 { BADGE } else { 11.0 },
    );
    let room = Rect::from_min_size(row.min, vec2(BADGES_WIDTH - 2.0, row.height()));
    let all = size * vec2(columns as f32, lines as f32);
    let all = Rect::from_center_size(room.center(), all);
    for (index, deck) in decks.into_iter().enumerate() {
        let place = vec2((index % 2) as f32, (index / 2) as f32);
        let rect = Rect::from_min_size(all.min + place * size, size);
        style::badge(ui.painter(), rect, deck);
        let text = format!("On deck {deck:?}");
        style::say(ui, rect, (&text, row.top().to_bits()), &text);
    }
}

/// The code of a key, marked if it agrees with what is heard. Its name is under the mouse.
fn show_key(
    ui: &egui::Ui,
    cell: Rect,
    entry: &Entry,
    key: Option<Key>,
    heard: Option<(DeckId, Key)>,
) {
    let id = ui.scope_id().with(("key", cell.top().to_bits()));
    let response = ui.interact(cell, id, Sense::hover());
    let colour = if entry.exists { INK } else { DIM };
    let Some(key) = key else {
        let text = format!("{} has no clear key", entry.title);
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &text));
        return write(ui, cell, "–", DIM);
    };
    write(ui, cell, &key.code(), colour);
    let mut name = key.name().to_owned();
    if let Some((deck, _)) = heard.filter(|(_, heard)| key.agrees_with(*heard)) {
        let centre = cell.left_center() + vec2(38.0, 0.0);
        icons::paint(
            ui.painter(),
            Icon::Tick,
            centre,
            13.0,
            style::deck_colour(deck),
        );
        name += &format!(", agrees with deck {deck:?}");
    }
    let text = format!("{} is in {} {name}", entry.title, key.code());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &text));
    response.on_hover_text(name);
}

/// None if there is no room for that column.
fn cell(row: Rect, layout: &Layout, column: Column) -> Option<Rect> {
    let (_, place) = layout.iter().find(|(other, _)| *other == column)?;
    let start = row.left() + BADGES_WIDTH + MARK_WIDTH;
    let across = start + place.min..=start + place.max - GAP;
    Some(Rect::from_x_y_ranges(across, row.y_range()))
}

/// Everything but the key, which is more than a text.
fn draw(
    ui: &egui::Ui,
    row: Rect,
    layout: &Layout,
    entry: &Entry,
    bpm: &str,
    details: &Details,
    is_played: bool,
) {
    let is_new = entry.exists && !is_played;
    for (column, _) in layout {
        let title = &entry.title;
        // What is written, and what it means for who cannot see the heading.
        let (text, meaning) = match column {
            Column::Title if entry.exists => (title.clone(), None),
            Column::Title => (format!("(file not found) {title}"), None),
            Column::Artist => (entry.artist.clone(), None),
            Column::Album => (entry.album.clone(), None),
            Column::Genre => (entry.genre.clone(), None),
            Column::Bpm => (bpm.to_owned(), None),
            Column::Cover | Column::Wave | Column::Key => continue,
            Column::Rating => {
                if let Some((stars, cell)) = details.rating.zip(cell(row, layout, *column)) {
                    let size = (cell.width() / 5.0).min(STAR);
                    style::stars(ui.painter(), cell, stars, size, DIM);
                    let id = (column.name(), row.top().to_bits());
                    let text = format!("{title} has {}", counted(stars.into(), "star"));
                    style::say(ui, cell, id, &text);
                }
                continue;
            }
            Column::Plays => {
                let plays = details.all_plays();
                let text = (plays > 0).then(|| plays.to_string());
                (text.unwrap_or_default(), Some("has a play count of"))
            }
            Column::LastPlayed => {
                let date = details.last_played.map(local_date);
                (date.unwrap_or_default(), Some("was last played on"))
            }
            Column::Length => (details.seconds.map_or(String::new(), length), Some("lasts")),
            Column::Year => {
                let year = details.year.map(|year| year.to_string());
                (year.unwrap_or_default(), Some("is of"))
            }
            Column::Comment => (details.comment.to_owned(), Some("has the comment")),
            Column::Added => {
                let date = details.added.map(local_date);
                (date.unwrap_or_default(), Some("was added on"))
            }
        };
        let Some(cell) = cell(row, layout, *column).filter(|_| !text.is_empty()) else {
            continue;
        };
        let matters = matches!(column, Column::Title | Column::Bpm);
        write(ui, cell, &text, if matters && is_new { INK } else { DIM });
        if let Some(meaning) = meaning {
            let id = (column.name(), row.top().to_bits());
            let said = style::say(ui, cell, id, &format!("{title} {meaning} {text}"));
            if *column == Column::Plays {
                said.on_hover_text(plays(details));
            }
        }
    }
}
