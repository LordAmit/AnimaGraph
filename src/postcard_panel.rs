//! Under the Border card while Postcard is chosen: which card the photo is
//! centred on.

use eframe::egui;

use crate::app::StudioApp;
use crate::border::Card;
use crate::theme;

pub fn card_choice(app: &mut StudioApp, ui: &mut egui::Ui) {
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Card").size(12.0).color(theme::TEXT_DIM));
        for card in Card::ALL {
            let tip = match card {
                Card::Wide => "A 16:9 card, standing (9:16) for a tall photo",
                Card::InstagramPost => "A 4:5 card, the tallest Instagram post (1080 × 1350), for wide and tall photos alike",
            };
            ui.selectable_value(&mut app.border.card, card, card.label()).on_hover_text(tip);
        }
    });
}
