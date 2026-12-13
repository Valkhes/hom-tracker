use egui::RichText;
use hom_application::TrackerSnapshot;

use crate::runtime::{UiCommand, WorkerHandle};
use crate::theme::{
    self, ACCENT, PRISMATIC, SUCCESS, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, WARNING,
};

#[derive(Debug, Default)]
pub struct SettingsViewState {
    pub api_key_input: String,
    pub reveal_key: bool,
}

pub fn render(
    ui: &mut egui::Ui,
    snapshot: &TrackerSnapshot,
    state: &mut SettingsViewState,
    worker: &WorkerHandle,
) {
    ui.label(
        RichText::new("Paramètres & Connexion GW2")
            .size(19.0)
            .strong()
            .color(TEXT_PRIMARY),
    );
    ui.add_space(10.0);

    // ArenaNet API Key card
    theme::accent_card(ui, ACCENT, |ui| {
        ui.label(
            RichText::new("Clé API ArenaNet (v2 — lecture seule)")
                .size(15.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.add_space(3.0);
        ui.label(
            RichText::new(
                "Permissions requises : account + progression. La clé reste enregistrée uniquement en local dans %APPDATA%\\Valkhes\\hom-tracker\\preferences.json.",
            )
            .size(12.5)
            .color(TEXT_SECONDARY),
        );
        ui.add_space(8.0);

        if let Some(existing) = &snapshot.prefs.api_key {
            ui.horizontal(|ui| {
                theme::status_pill(ui, "CLÉ CONFIGURÉE", SUCCESS);
                ui.label(RichText::new(existing.masked()).monospace().color(TEXT_PRIMARY));
                if ui.button("Supprimer la clé").clicked() {
                    worker.send(UiCommand::ClearApiKey);
                }
            });
            ui.add_space(8.0);
        }

        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.api_key_input)
                    .password(!state.reveal_key)
                    .hint_text("XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXXXXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX")
                    .desired_width(480.0),
            );
            ui.checkbox(&mut state.reveal_key, "Afficher");
        });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if theme::primary_button(ui, "Vérifier & Enregistrer la clé").clicked() {
                let raw = state.api_key_input.trim().to_owned();
                if !raw.is_empty() {
                    worker.send(UiCommand::SaveApiKey(raw));
                    state.api_key_input.clear();
                }
            }
            if ui.button("Créer une clé sur account.arena.net ↗").clicked() {
                let _ = open::that("https://account.arena.net/applications");
            }
        });
    });

    ui.add_space(12.0);

    // Sync & Demo Mode card
    theme::card_frame().show(ui, |ui| {
        ui.label(
            RichText::new("Synchronisation & Mode Démo")
                .size(15.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.add_space(8.0);

        let mut secs = snapshot.prefs.auto_sync_seconds;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Intervalle d'auto-synchronisation API GW2 :").color(TEXT_SECONDARY));
            let resp = ui.add(egui::Slider::new(&mut secs, 60..=600).suffix(" s"));
            if resp.drag_stopped() || resp.lost_focus() {
                worker.send(UiCommand::SetAutoSyncSeconds(secs));
            }
        });
        ui.label(
            RichText::new(
                "Recommandé : 180 s (le cache serveur de l'API ArenaNet se rafraîchit toutes les 2 à 5 minutes).",
            )
            .size(12.0)
            .color(TEXT_MUTED),
        );

        ui.add_space(10.0);
        let mut demo = snapshot.prefs.demo_mode;
        if ui
            .checkbox(&mut demo, "Activer le Mode Démo (compte simulé sans clé API)")
            .changed()
        {
            worker.send(UiCommand::SetDemoMode(demo));
        }
    });

    ui.add_space(12.0);

    // Live MumbleLink Diagnostics card
    let mumble_color = if snapshot.live.game_running {
        SUCCESS
    } else {
        WARNING
    };
    theme::accent_card(ui, mumble_color, |ui| {
        ui.label(
            RichText::new("Connexion temps réel au jeu — MumbleLink (100 % légal)")
                .size(15.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.add_space(3.0);
        ui.label(
            RichText::new(
                "Lit uniquement la mémoire partagée officielle MumbleLink exposée par Guild Wars 2 (aucune injection DLL, lecture seule).",
            )
            .size(12.5)
            .color(TEXT_SECONDARY),
        );
        ui.add_space(8.0);

        if snapshot.live.game_running {
            theme::status_pill(ui, "CONNECTÉ À GUILD WARS 2", SUCCESS);
            ui.add_space(6.0);
            ui.label(format!(
                "Personnage : {}",
                snapshot
                    .live
                    .character_name
                    .as_deref()
                    .unwrap_or("Inconnu (écran de sélection)")
            ));
            ui.label(format!(
                "Map ID : {}",
                snapshot
                    .live
                    .map_id
                    .map_or_else(|| "-".to_owned(), |id| id.to_string())
            ));
            ui.label(format!(
                "Mode détecté : {}",
                snapshot
                    .live
                    .current_mode
                    .map_or("Inconnu", |m| m.label_fr())
            ));
            ui.label(format!(
                "En combat : {}",
                if snapshot.live.in_combat { "Oui" } else { "Non" }
            ));
            ui.label(
                RichText::new(format!("Tick MumbleLink : {}", snapshot.live.tick))
                    .size(11.5)
                    .color(TEXT_MUTED),
            );
        } else {
            theme::status_pill(ui, "EN ATTENTE DE GUILD WARS 2", WARNING);
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Lance Guild Wars 2 et connecte un personnage : le tracker détectera automatiquement ton mode (PvE, Fractales, Raids, JcJ, McM).",
                )
                .size(12.5)
                .color(PRISMATIC),
            );
        }
    });
}
