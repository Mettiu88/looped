//! The correction of the key of a deck, in the panel that Grid opens.

use eframe::egui::{self, vec2};
use looped_engine::DeckId;

use super::{Key, TrackKey};
use crate::style::{Button, TIGHT};

fn button<'a>(name: String, hint: &'a str, text: &'a str, size: egui::Vec2) -> Button<'a> {
    Button {
        name,
        hint,
        text,
        size,
        padding: TIGHT,
        ..Default::default()
    }
}

/// Shows a button that opens the 24 keys. Returns the one chosen, or None inside it to go back
/// to the one found by the computer. `known` is None while it is being looked for.
pub fn choose(ui: &mut egui::Ui, deck: DeckId, known: Option<TrackKey>) -> Option<Option<Key>> {
    let hint = "corrects the key of the track";
    let open = Button {
        enabled: known.is_some(),
        ..button(format!("Key {deck:?}"), hint, "Key...", vec2(28.0, 24.0))
    };
    let open = open.show(ui);
    let known = known?;
    let mut chosen = None;
    egui::Popup::menu(&open).show(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 2.0);
        egui::Grid::new("keys").show(ui, |ui| {
            for (index, key) in Key::all().enumerate() {
                let (code, name) = (key.code(), key.name());
                let text = format!("{code} {name}");
                let choice = Button {
                    selected: known.key() == Some(key),
                    ..button(
                        format!("Key {code} for deck {deck:?}"),
                        "instead of the one found",
                        &text,
                        vec2(76.0, 22.0),
                    )
                };
                if choice.show(ui).clicked() {
                    chosen = Some(Some(key));
                }
                if index % 2 == 1 {
                    ui.end_row();
                }
            }
        });
        let reset = Button {
            enabled: known.corrected.is_some(),
            ..button(
                format!("Reset key {deck:?}"),
                "back to the one found by the computer",
                "Reset",
                vec2(156.0, 24.0),
            )
        };
        if reset.show(ui).clicked() {
            chosen = Some(None);
        }
    });
    chosen
}
