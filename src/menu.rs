//! Menu Esc (egui): toggle pausa, lista tasti, slider sensibilità, reset scena e FPS overlay.

use crate::{
    AppState,
    camera::OrbitCamera,
    entities::{DialogState, NearestInteract},
    hud,
    inventory::Inventory,
    map,
    player::PlayerHealth,
    quests::{
        Barks, ObjState, QuestEntry, QuestStatus, QuestTexts,
        denaro_rubato::{QuestStage, QuestState},
    },
};
use one_engine::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use one_engine::ecs::system::SystemParam;
use one_engine::prelude::*;
use one_engine::ui::{EguiContexts, egui};

/// Risorsa che decide se mostrare il contatore FPS (default: sì).
#[derive(Resource)]
pub struct ShowFps(pub bool);

impl Default for ShowFps {
    fn default() -> Self {
        Self(true)
    }
}

/// L'interfaccia nascosta col tasto H o con `hud off` nella shell (salvata nelle impostazioni).
#[derive(Resource, Default)]
pub struct HudHidden(pub bool);

/// Sistema: H nasconde e rimostra l'interfaccia di gioco; la scelta resta nelle impostazioni.
pub fn toggle_hud(
    keys: Res<ButtonInput<KeyCode>>,
    dialog: Res<crate::entities::DialogState>,
    mut audio: ResMut<crate::audio::AudioSettings>,
) {
    if keys.just_pressed(KeyCode::KeyH) && !dialog.open {
        audio.hide_hud = !audio.hide_hud;
        audio.dirty = true;
        info!(
            "[INPUT] interfaccia {}",
            if audio.hide_hud {
                "nascosta"
            } else {
                "visibile"
            }
        );
    }
}

/// Gli stati in cui il mondo è fermo: menu, pannelli, mappa, chat, shell e nota di F12.
pub fn world_paused(state: &AppState) -> bool {
    matches!(
        state,
        AppState::Paused
            | AppState::Journal
            | AppState::Wait
            | AppState::Map
            | AppState::Chat
            | AppState::Inventory
            | AppState::Character
            | AppState::Container
            | AppState::Lockpick
            | AppState::Awakening
            | AppState::Shell
            | AppState::Shop
            | AppState::BugNote
    )
}

/// Sistema: ferma il tempo del mondo (animazioni, fisica, particelle, abitanti) quando si apre un
/// menu o un pannello e lo fa ripartire in gioco (ADR 0059). I pannelli, la musica, gli avvisi e
/// il pilota automatico contano il tempo reale.
pub fn pause_world(state: Res<State<AppState>>, mut time: ResMut<Time<Virtual>>) {
    let stop = world_paused(state.get());
    if stop && !time.is_paused() {
        time.pause();
        info!("[TIME] mondo in pausa ({:?})", state.get());
    } else if !stop && time.is_paused() {
        time.unpause();
        info!("[TIME] mondo ripartito");
    }
}

/// Toggle del menu: `Esc` alterna `Playing` ↔ `Paused` in entrambe le direzioni.
///
/// La finestra di Bevy NON si chiude con Esc perché `close_on_escape`
/// è disattivato in `main.rs`: Esc serve solo al menu.
pub fn toggle(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<AppState>>,
    dialog: Res<crate::entities::DialogState>,
    inventory_ui: Res<crate::inventory_ui::InventoryUi>,
    mut next: ResMut<NextState<AppState>>,
) {
    // J: diario, T: "Aspetta" (non durante un dialogo).
    if !dialog.open && !matches!(*state.get(), AppState::Chat | AppState::Shop) {
        let (key, panel) = if keys.just_pressed(KeyCode::KeyJ) {
            (true, AppState::Journal)
        } else if keys.just_pressed(KeyCode::KeyT) {
            (true, AppState::Wait)
        } else if keys.just_pressed(KeyCode::KeyM) {
            (true, AppState::Map)
        } else if keys.just_pressed(KeyCode::KeyK) && *state.get() != AppState::Map {
            (true, AppState::Character)
        } else if keys.just_pressed(KeyCode::KeyI)
            && !(inventory_ui.typing && *state.get() == AppState::Inventory)
        {
            (true, AppState::Inventory)
        } else {
            (false, AppState::Playing)
        };
        if key {
            if *state.get() == AppState::Playing {
                next.set(panel);
            } else if *state.get() == panel {
                next.set(AppState::Playing);
            }
            return;
        }
    }
    if !keys.just_pressed(KeyCode::Escape) {
        return;
    }
    // Se un dialogo è aperto, Esc lo chiude (gestito da advance_dialog):
    // qui non apriamo il menu. `block_interact` copre il caso in cui il dialogo
    // sia già stato chiuso da advance_dialog nello stesso frame.
    if dialog.open || dialog.block_interact {
        return;
    }
    match state.get() {
        AppState::Playing => next.set(AppState::Paused),
        AppState::Paused
        | AppState::Journal
        | AppState::Wait
        | AppState::Map
        | AppState::Chat
        | AppState::Inventory
        | AppState::Shell
        | AppState::Container
        | AppState::Lockpick
        | AppState::Character
        | AppState::Shop => next.set(AppState::Playing),
        // Durante il reset ESC non fa nulla: è uno stato transitorio. Il risveglio va concluso.
        // La nota di F12 si chiude con Esc dalla sua casella (`bugreport::bug_note_window`).
        AppState::Resetting
        | AppState::Loading
        | AppState::MainMenu
        | AppState::Awakening
        | AppState::BugNote => {}
    }
}

/// Ciò che il menu Esc può chiedere.
#[derive(SystemParam)]
pub struct MenuActions<'w> {
    pub save: ResMut<'w, crate::save::SaveRequest>,
    pub session: Res<'w, crate::save::Session>,
    pub menu_ui: ResMut<'w, crate::main_menu::MenuUi>,
    pub settings: ResMut<'w, crate::settings_ui::SettingsPanel>,
}

/// UI egui: hint discreto in gioco, menu completo in pausa.
///
/// - In `Playing`: solo un piccolo hint in alto a sinistra ("ESC = menu").
/// - In `Paused`: pannello centrale con la lista dei tasti, lo slider della
///   sensibilità del mouse, il checkbox per il contatore FPS, il pulsante
///   "Riprendi" e il pulsante "Reset scena" (ricostruzione da zero di
///   terreno, luci e player).
// Parametri "query-heavy" della UI, raggruppati in uno struct SystemParam:
// Bevy 0.20 supporta al massimo 16 parametri per sistema.
#[derive(SystemParam)]
pub struct UiQueries<'w, 's> {
    pub actions: MenuActions<'w>,
    pub hud_hidden: Res<'w, HudHidden>,
    pub cheats: Res<'w, crate::shell::Cheats>,
    pub character: Res<'w, crate::character::Character>,
    pub load: Res<'w, crate::character::Load>,
    pub vitals: Res<'w, crate::vitals::Vitals>,
    pub karma: Res<'w, crate::karma::Karma>,
    pub awareness: Res<'w, crate::stealth::Awareness>,
    pub exploration: Res<'w, crate::places::Exploration>,
    pub magic: Res<'w, crate::magic::Magic>,
    pub secrets: Res<'w, crate::karma::Secrets>,
    pub health: Query<'w, 's, &'static PlayerHealth, With<crate::player::Player>>,
    pub enemies: Query<
        'w,
        's,
        (
            Entity,
            &'static GlobalTransform,
            &'static crate::combat::EnemyHealth,
            Option<&'static crate::quests::denaro_rubato::QuestThief>,
        ),
        With<crate::entities::Enemy>,
    >,
    pub cameras: Query<'w, 's, (&'static Camera, &'static GlobalTransform), With<Camera3d>>,
    pub transforms: Query<'w, 's, &'static GlobalTransform>,
    pub npcs: Query<
        'w,
        's,
        (
            Entity,
            &'static GlobalTransform,
            &'static crate::entities::Npc,
            &'static Visibility,
        ),
    >,
    pub anchors: Query<'w, 's, &'static crate::hud::NameAnchor>,
    pub companions: Query<
        'w,
        's,
        (
            &'static crate::entities::Npc,
            &'static crate::companions::Companion,
        ),
    >,
    pub styled: Local<'s, bool>,
    pub audio: ResMut<'w, crate::audio::AudioSettings>,
    pub chat: ResMut<'w, crate::ai::AiChat>,
    pub ai: Res<'w, crate::ai::AiState>,
    pub weather: Res<'w, crate::weather::WeatherState>,
    pub stt: Res<'w, crate::ai::stt::SttState>,
    pub village: Res<'w, crate::village::VillageInfo>,
    pub equip: Res<'w, crate::inventory::Equipment>,
    pub icons: Option<Res<'w, crate::inventory_ui::ItemIcons>>,
    pub shop: ResMut<'w, crate::shop::ShopState>,
    pub occluded: Res<'w, hud::Occluded>,
    pub map_view: Res<'w, map::MapView>,
    pub missions: Res<'w, crate::quests::missions::Missions>,
    pub known: Res<'w, crate::places::Known>,
    pub fast_travel: ResMut<'w, crate::places::FastTravel>,
    pub clock: ResMut<'w, crate::daynight::GameClock>,
    pub wait: ResMut<'w, crate::daynight::WaitUi>,
    pub player_pos: Query<'w, 's, &'static GlobalTransform, With<crate::player::Player>>,
    pub thief_pos: Query<
        'w,
        's,
        &'static GlobalTransform,
        (
            With<crate::quests::denaro_rubato::QuestThief>,
            Without<crate::player::Player>,
        ),
    >,
    pub coins_pos:
        Query<'w, 's, &'static GlobalTransform, With<crate::quests::denaro_rubato::QuestCoin>>,
    pub tracked: ResMut<'w, crate::quests::Tracked>,
    pub field: Option<Res<'w, crate::terrain::TerrainField>>,
}

#[allow(clippy::too_many_arguments)]
pub fn ui(
    mut contexts: EguiContexts,
    state: Res<State<AppState>>,
    mut next: ResMut<NextState<AppState>>,
    orbit: Res<OrbitCamera>,
    show_fps: Res<ShowFps>,
    diagnostics: Res<DiagnosticsStore>,
    dialog: Res<DialogState>,
    nearest: Res<NearestInteract>,
    inventory: Res<Inventory>,
    mut exit: MessageWriter<AppExit>,
    quest: Res<QuestState>,
    keys: Res<ButtonInput<KeyCode>>,
    texts: Res<QuestTexts>,
    barks: Res<Barks>,
    mut tab: ResMut<JournalTab>,
    mut q: UiQueries,
) {
    let Ok(ctx) = contexts.ctx_mut() else {
        return; // Contesto egui non ancora pronto (primi frame).
    };
    // Tema condiviso (colori e dimensioni dell'HUD) applicato una volta sola.
    if !*q.styled {
        crate::ui_style::apply_style(ctx);
        *q.styled = true;
    }

    match state.get() {
        AppState::Playing => {
            let hidden = q.hud_hidden.0;
            draw_status(
                ctx,
                &q,
                &inventory,
                &quest,
                &texts,
                &orbit,
                &show_fps,
                &diagnostics,
            );
            // Prompt di interazione: appare quando il player e' vicino a un
            // NPC interagibile (il sistema entities::interact gestisce il range).
            // Mostriamo "[E] Parla" quando un dialogo non e' aperto e c'e'
            // un interagibile vicino: lo deduciamo da una query separata.
            // (semplificato: mostriamo il prompt se DialogState non e' aperto
            // e il player e' fermo vicino all'NPC — gestito sotto via query)
            show_interact_prompt(ctx, &dialog, &nearest.prompt);

            // Pannello dialogo in basso (stile RPG) quando aperto.
            if dialog.open {
                show_dialog_panel(ctx, &dialog);
            }

            // HUD di gioco: barra vita (basso-sx), crosshair, inventario.
            if !hidden && let Ok(hp) = q.health.single() {
                let spell = q.magic.selected;
                let price =
                    crate::magic::cost(spell, crate::skills::rank(crate::skills::Skill::Magic));
                hud::draw_hud(
                    ctx,
                    hp,
                    &q.vitals,
                    Some((spell.name(), price)),
                    &inventory,
                    &q.equip,
                    q.icons.as_deref(),
                    q.companions.iter().next().map(|(n, c)| (n.name, c.hp)),
                    crate::stealth::bar_visible(q.awareness.max).then_some(q.awareness.max),
                );
            }

            // Barre vita dei nemici sopra le loro teste (proiezione world→screen).
            if !hidden && let Ok(pp) = q.player_pos.single() {
                hud::draw_enemy_bars(
                    ctx,
                    &q.enemies,
                    &q.cameras,
                    pp.translation(),
                    &barks,
                    &q.occluded,
                );
                hud::draw_npc_labels(
                    ctx,
                    &q.npcs,
                    &q.cameras,
                    pp.translation(),
                    &barks,
                    &q.occluded,
                );
            }

            if let Some((text, _t)) = &quest.title {
                draw_title_banner(ctx, text);
            }
            // Obiettivi (TAB): la missione seguita, con le tappe fatte e quella in corso.
            if keys.pressed(KeyCode::Tab) {
                let entries = crate::quests::journal_entries(&quest, &texts, &q.missions);
                if let Some(entry) = q.tracked.pick(&entries) {
                    draw_objectives(ctx, entry);
                }
            }
            draw_barks(ctx, &barks, &q.transforms, &q.cameras, &q.anchors);
        }
        AppState::Paused => {
            // In pausa restano visibili ora, data, bussola, coordinate e FPS.
            draw_status(
                ctx,
                &q,
                &inventory,
                &quest,
                &texts,
                &orbit,
                &show_fps,
                &diagnostics,
            );
            // Con «Carica» aperto disegna tutto `main_menu::main_menu_ui`.
            if q.actions.menu_ui.screen != crate::main_menu::Screen::Load
                && !q.actions.settings.open
            {
                let frame = egui::Frame::default()
                    .fill(egui::Color32::from_rgba_unmultiplied(10, 12, 20, 240))
                    .stroke(egui::Stroke::new(2.0, crate::ui_style::GOLD))
                    .inner_margin(egui::Margin::symmetric(36, 22))
                    .corner_radius(egui::CornerRadius::same(10));
                egui::Area::new(egui::Id::new("pause_menu"))
                    .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                    .show(ctx, |ui| {
                        frame.show(ui, |ui| {
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    egui::RichText::new("Planet One")
                                        .strong()
                                        .size(34.0)
                                        .color(crate::ui_style::GOLD),
                                );
                                ui.label(crate::version::GAME_VERSION);
                                if let Some(line) = crate::ai::setup_ui::status_line() {
                                    ui.label(line);
                                }
                                ui.add_space(12.0);
                                let bsize = egui::vec2(260.0, 40.0);
                                let btn =
                                    |t: &str| egui::Button::new(egui::RichText::new(t).strong());
                                let a = &mut q.actions;
                                let active = a.session.active;
                                if ui.add_sized(bsize, btn("Riprendi")).clicked() {
                                    next.set(AppState::Playing);
                                }
                                if ui
                                    .add_enabled_ui(active, |ui| {
                                        ui.add_sized(bsize, btn("Salva")).clicked()
                                    })
                                    .inner
                                {
                                    a.save.kind = Some(crate::save::SaveKind::Manual);
                                }
                                if ui.add_sized(bsize, btn("Carica")).clicked() {
                                    a.menu_ui.open_load();
                                }
                                if ui.add_sized(bsize, btn("Impostazioni")).clicked() {
                                    a.settings.open = true;
                                }
                                if ui.add_sized(bsize, btn("Menu principale")).clicked() {
                                    if active {
                                        a.save.kind = Some(crate::save::SaveKind::Auto);
                                        a.save.after = crate::save::AfterSave::MainMenu;
                                    } else {
                                        next.set(AppState::MainMenu);
                                    }
                                }
                                if ui.add_sized(bsize, btn("Esci dal gioco")).clicked() {
                                    info!("[EVENT] richiesta uscita dal gioco");
                                    if active {
                                        a.save.kind = Some(crate::save::SaveKind::Auto);
                                        a.save.after = crate::save::AfterSave::Exit;
                                    } else {
                                        exit.write(AppExit::Success);
                                    }
                                }
                            });
                        });
                    });
            }
        }
        AppState::Wait => {
            let mut wait_now = false;
            let mut close = false;
            egui::Window::new("Aspetta")
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} — {}",
                            q.clock.date_label(),
                            q.clock.label()
                        ))
                        .size(18.0),
                    );
                    ui.add_space(6.0);
                    ui.add(egui::Slider::new(&mut q.wait.hours, 1..=24).text("ore da attendere"));
                    let mut after = q.clock.clone();
                    after.advance(q.wait.hours as f32);
                    ui.label(format!(
                        "Dopo l'attesa: {} — {}",
                        after.date_label(),
                        after.label()
                    ));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Aspetta").clicked() {
                            wait_now = true;
                        }
                        if ui.button("Annulla").clicked() {
                            close = true;
                        }
                    });
                    ui.label("T / Esc = chiudi");
                });
            if wait_now {
                q.clock.advance(q.wait.hours as f32);
                crate::perf::event(
                    crate::perf::Event::Wait,
                    &format!(
                        "{} h, ora {} del {}",
                        q.wait.hours,
                        q.clock.label(),
                        q.clock.date_label()
                    ),
                );
                info!(
                    "[TIME] attesa di {} h: ora {}",
                    q.wait.hours,
                    q.clock.label()
                );
                next.set(AppState::Playing);
            } else if close {
                next.set(AppState::Playing);
            }
        }
        AppState::Map => {
            let heading = (-orbit.yaw).to_degrees().rem_euclid(360.0);
            if let Ok(pp) = q.player_pos.single()
                && !q.map_view.bare
            {
                let picked = map::draw_map_overlay(
                    ctx,
                    q.cameras.single().ok(),
                    pp.translation(),
                    heading,
                    npc_position(&q, "Viandante"),
                    (q.village.poly.len() >= 3).then(|| {
                        let north = q.village.poly.iter().map(|p| p.y).fold(f32::MAX, f32::min);
                        (
                            q.village.spec.name.as_str(),
                            Vec3::new(q.village.center.x, 0.0, north - 10.0),
                        )
                    }),
                    q.map_view.zoom,
                    &q.known,
                    &q.exploration,
                    q.map_view.under.map(|_| q.map_view.showing_under),
                );
                if picked.is_some() {
                    q.fast_travel.0 = picked;
                }
            }
        }
        AppState::Journal => {
            let entries = crate::quests::journal_entries(&quest, &texts, &q.missions);
            draw_journal(
                ctx,
                &entries,
                &mut tab,
                &q.karma,
                &q.secrets,
                &mut q.tracked,
            );
        }
        AppState::Shop => {
            let coins = inventory.qty(crate::inventory::ItemKind::Coin);
            crate::shop::shop_panel(
                ctx,
                &mut q.shop,
                coins,
                q.icons.as_deref(),
                q.character.stats,
            );
        }
        AppState::Chat => {
            let status = q.ai.status.clone();
            let mic = q.audio.stt_enabled.then_some(&q.stt.status);
            crate::ai::ui::chat_panel(ctx, &mut q.chat, &status, mic);
        }
        // L'inventario ha un suo sistema (`inventory_ui::inventory_window`).
        AppState::Inventory => {}
        // Anche la shell ha il suo sistema (`shell::shell_panel`).
        AppState::Shell => {}
        // I mobili aperti hanno il loro sistema (`containers::container_window`).
        AppState::Container | AppState::Lockpick | AppState::Awakening | AppState::BugNote => {}
        AppState::Character => {}
        // Menu principale e attesa hanno i loro sistemi.
        AppState::MainMenu | AppState::Loading => {}
        // Durante Resetting non mostriamo nulla; la UI riapparirà in Playing/Paused.
        AppState::Resetting => {}
    }
}

/// Mostra il prompt di interazione in basso al centro quando il player e'
/// nel range di un interagibile (NPC). Il prompt usa il testo di
/// `Interactable::prompt` del nearest.
fn show_interact_prompt(
    ctx: &egui::Context,
    dialog: &DialogState,
    nearest_prompt: &Option<String>,
) {
    if dialog.open {
        return;
    }
    let Some(prompt) = nearest_prompt else {
        return;
    };
    let size = ctx.viewport_rect().size();
    // Il tasto fra parentesi quadre (es. "[E]") in oro, il resto in bianco.
    let (key, action) = match prompt.split_once("] ") {
        Some((k, rest)) => (format!("{k}]"), rest.to_string()),
        None => (String::new(), prompt.clone()),
    };
    let font = egui::FontId::proportional(26.0);
    let painter = ctx.layer_painter(egui::LayerId::background());
    let mut job = egui::text::LayoutJob::default();
    if !key.is_empty() {
        job.append(
            &format!("{key} "),
            0.0,
            egui::TextFormat::simple(font.clone(), crate::ui_style::GOLD),
        );
    }
    job.append(
        &action,
        0.0,
        egui::TextFormat::simple(font, crate::ui_style::TEXT),
    );
    let galley = painter.layout_job(job);
    let pad = egui::vec2(16.0, 8.0);
    let rect = egui::Rect::from_center_size(
        egui::pos2(size.x / 2.0, size.y - 120.0),
        galley.size() + pad * 2.0,
    );
    painter.rect_filled(
        rect,
        egui::CornerRadius::same(8),
        crate::ui_style::PANEL_FILL,
    );
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(8),
        egui::Stroke::new(2.0, crate::ui_style::GOLD_EDGE),
        egui::StrokeKind::Inside,
    );
    painter.galley(rect.min + pad, galley, crate::ui_style::TEXT);
}

/// Pannello del dialogo in basso, stile RPG: nome parlante + riga corrente +
/// hint per avanzare/chiudere.
fn show_dialog_panel(ctx: &egui::Context, dialog: &DialogState) {
    let size = ctx.viewport_rect().size();
    let panel_w = 780.0_f32.min(size.x - 40.0);
    let panel_h = if dialog.choosing { 250.0 } else { 190.0 };
    let gold = egui::Color32::from_rgb(255, 214, 102);
    let frame = egui::Frame::default()
        .fill(egui::Color32::from_rgba_unmultiplied(10, 12, 20, 250))
        .stroke(egui::Stroke::new(2.0, gold))
        .inner_margin(egui::Margin::symmetric(26, 18))
        .corner_radius(egui::CornerRadius::same(10));

    egui::Area::new(egui::Id::new("dialog_panel"))
        .fixed_pos(egui::pos2(
            size.x / 2.0 - panel_w / 2.0,
            size.y - panel_h - 48.0,
        ))
        .show(ctx, |ui| {
            ui.set_width(panel_w);
            ui.set_min_height(panel_h);
            frame.show(ui, |ui| {
                ui.set_min_width(panel_w - 52.0);
                // Nome del parlante: grande e colorato.
                ui.label(
                    egui::RichText::new(&dialog.speaker)
                        .strong()
                        .size(26.0)
                        .color(gold),
                );
                ui.add_space(8.0);
                // Riga corrente: testo grande, bianco pieno.
                if let Some(line) = dialog.lines.get(dialog.index) {
                    ui.label(
                        egui::RichText::new(line)
                            .size(23.0)
                            .color(egui::Color32::from_rgb(250, 252, 255)),
                    );
                }
                // Scelte (dopo l'ultima riga): quella evidenziata è in oro.
                if dialog.choosing {
                    ui.add_space(12.0);
                    for (i, choice) in dialog.choices.iter().enumerate() {
                        let selected = i == dialog.selected;
                        let (prefix, color) = if selected {
                            ("> ", gold)
                        } else {
                            ("   ", egui::Color32::from_rgb(190, 198, 215))
                        };
                        let mut text = egui::RichText::new(format!("{prefix}{choice}"))
                            .size(22.0)
                            .color(color);
                        if selected {
                            text = text.strong();
                        }
                        ui.label(text);
                    }
                }
                ui.add_space(10.0);
                let hint = if dialog.choosing {
                    "Su/Giù = scegli   •   E / Invio = conferma   •   Esc = chiudi"
                } else {
                    "E / Invio = continua   •   Esc = chiudi"
                };
                ui.label(
                    egui::RichText::new(hint)
                        .size(15.0)
                        .color(egui::Color32::from_rgb(175, 185, 205)),
                );
            });
        });
}

/// Disegna la bussola in alto al centro: cerchio con freccia verso il target
/// della quest + coordinate x,z del player.
fn draw_compass(
    ctx: &egui::Context,
    target: Option<Vec3>,
    player_pos: Vec3,
    orbit: &crate::camera::OrbitCamera,
) {
    let size = ctx.viewport_rect().size();
    let center = egui::pos2(size.x / 2.0, 30.0);

    // Heading della camera in gradi compass (0 = N = -Z, 90 = E = +X).
    // La camera guarda in direzione (-sin yaw, -cos yaw): bearing = -yaw.
    let heading_deg = (-orbit.yaw).to_degrees().rem_euclid(360.0);
    const BAR_W: f32 = 440.0;
    const BAR_H: f32 = 52.0;
    const WIN_HALF_DEG: f32 = 45.0; // finestra visibile ~90°

    egui::Area::new(egui::Id::new("compass"))
        .fixed_pos(egui::pos2(center.x - BAR_W / 2.0, 10.0))
        .show(ctx, |ui| {
            let (rect, _resp) =
                ui.allocate_exact_size(egui::vec2(BAR_W, BAR_H), egui::Sense::hover());
            let painter = ui.painter().clone();
            painter.rect_filled(
                rect,
                egui::CornerRadius::same(8),
                egui::Color32::from_rgba_unmultiplied(10, 14, 22, 205),
            );

            // Disco: tacche ogni 10°, centrate sullo sguardo.
            let mid_x = rect.center().x;
            let px_per_deg = (BAR_W - 40.0) / (2.0 * WIN_HALF_DEG);
            for step in 0..36 {
                let bearing = step as f32 * 10.0;
                let mut off = (bearing - heading_deg).rem_euclid(360.0);
                if off > 180.0 {
                    off -= 360.0;
                }
                if off.abs() > WIN_HALF_DEG {
                    continue;
                }
                let x = mid_x + off * px_per_deg;
                // Cardinali: lettera (N/E/S/W) grande; altri gradi: numero piccolo.
                let cardinal = match bearing as i32 {
                    0 => Some(("N", egui::Color32::from_rgb(255, 210, 80))),
                    90 => Some(("E", egui::Color32::from_rgb(245, 248, 255))),
                    180 => Some(("S", egui::Color32::from_rgb(245, 248, 255))),
                    270 => Some(("W", egui::Color32::from_rgb(245, 248, 255))),
                    _ => None,
                };
                let (text, color, font, tick_len) = match cardinal {
                    Some((letter, c)) => (
                        letter.to_string(),
                        c,
                        egui::FontId::proportional(18.0),
                        12.0,
                    ),
                    None => (
                        format!("{}", bearing as i32),
                        egui::Color32::from_rgb(170, 180, 200),
                        egui::FontId::monospace(12.0),
                        7.0,
                    ),
                };
                painter.line_segment(
                    [
                        egui::pos2(x, rect.top() + 4.0),
                        egui::pos2(x, rect.top() + 4.0 + tick_len),
                    ],
                    egui::Stroke::new(1.5, color),
                );
                painter.text(
                    egui::pos2(x, rect.top() + 30.0),
                    egui::Align2::CENTER_CENTER,
                    text,
                    font,
                    color,
                );
            }

            // Indicatore fisso al centro (direzione di sguardo).
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(mid_x - 5.0, rect.top() + 1.0),
                    egui::pos2(mid_x + 5.0, rect.top() + 1.0),
                    egui::pos2(mid_x, rect.top() + 8.0),
                ],
                egui::Color32::WHITE,
                egui::Stroke::NONE,
            ));

            // Indicatore del target sulla tacca del suo bearing (stesso asse
            // dei gradi): allineato alla posizione reale. Fuori dalla finestra
            // di ±45° resta sul bordo, con la punta rivolta verso il target.
            if let Some(t) = target {
                let to = t - player_pos;
                let bearing = to.x.atan2(-to.z).to_degrees().rem_euclid(360.0);
                let mut off = (bearing - heading_deg).rem_euclid(360.0);
                if off > 180.0 {
                    off -= 360.0;
                }
                let inside = off.abs() <= WIN_HALF_DEG;
                let x = mid_x + off.clamp(-WIN_HALF_DEG, WIN_HALF_DEG) * px_per_deg;
                let red = egui::Color32::from_rgb(255, 80, 60);
                let stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);
                if inside {
                    // Linea verticale sulla tacca + triangolo che punta in alto.
                    painter.line_segment(
                        [
                            egui::pos2(x, rect.top() + 4.0),
                            egui::pos2(x, rect.bottom() - 12.0),
                        ],
                        egui::Stroke::new(1.5, red),
                    );
                    painter.add(egui::Shape::convex_polygon(
                        vec![
                            egui::pos2(x, rect.bottom() - 12.0),
                            egui::pos2(x - 6.0, rect.bottom() - 2.0),
                            egui::pos2(x + 6.0, rect.bottom() - 2.0),
                        ],
                        red,
                        stroke,
                    ));
                } else {
                    // Target fuori vista: freccia sul bordo verso il lato giusto.
                    let cy = rect.center().y;
                    let s = if off > 0.0 { 1.0 } else { -1.0 };
                    painter.add(egui::Shape::convex_polygon(
                        vec![
                            egui::pos2(x + s * 6.0, cy),
                            egui::pos2(x - s * 4.0, cy - 7.0),
                            egui::pos2(x - s * 4.0, cy + 7.0),
                        ],
                        red,
                        stroke,
                    ));
                }
            }
        });
}

/// Le informazioni di stato: monete, ora e data, meteo, sovraccarico, bussola, coordinate e FPS.
/// In gioco e in pausa; con l'interfaccia nascosta restano solo le coordinate dei trucchi.
#[allow(clippy::too_many_arguments)]
fn draw_status(
    ctx: &egui::Context,
    q: &UiQueries,
    inventory: &Inventory,
    quest: &QuestState,
    texts: &QuestTexts,
    orbit: &OrbitCamera,
    show_fps: &ShowFps,
    diagnostics: &DiagnosticsStore,
) {
    let player = q.player_pos.single().ok().map(|p| p.translation());
    if q.cheats.coords
        && let Some(p) = player
    {
        draw_coords(ctx, p);
    }
    if q.hud_hidden.0 {
        return;
    }
    egui::Area::new(egui::Id::new("hint"))
        .fixed_pos(egui::pos2(12.0, 12.0))
        .show(ctx, |ui| {
            hud_chip(ui, "ESC = menu");
        });
    let coins = inventory.qty(crate::inventory::ItemKind::Coin);
    egui::Area::new(egui::Id::new("coins"))
        .fixed_pos(egui::pos2(12.0, 58.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                hud_chip(ui, &format!("Monete: {coins}"));
                karma_chip(ui, q.karma.global);
            });
        });
    egui::Area::new(egui::Id::new("clock"))
        .fixed_pos(egui::pos2(12.0, 104.0))
        .show(ctx, |ui| {
            hud_chip(
                ui,
                &format!("{} — {}", q.clock.date_label(), q.clock.label()),
            );
        });
    egui::Area::new(egui::Id::new("weather"))
        .fixed_pos(egui::pos2(12.0, 150.0))
        .show(ctx, |ui| {
            hud_chip(ui, &q.weather.label());
        });
    if q.load.overloaded {
        egui::Area::new(egui::Id::new("overload"))
            .fixed_pos(egui::pos2(12.0, 196.0))
            .show(ctx, |ui| {
                hud_chip(
                    ui,
                    &format!(
                        "Sovraccarico: {:.1} / {:.1} kg",
                        q.load.weight, q.load.capacity
                    ),
                );
            });
    }
    if let Some(p) = player {
        let entries = crate::quests::journal_entries(quest, texts, &q.missions);
        let target = q
            .tracked
            .pick(&entries)
            .and_then(|e| quest_target(e, quest, p, q));
        draw_compass(ctx, target, p, orbit);
        if let Some(t) = target {
            draw_target_marker(ctx, t, p, &q.cameras);
        }
    }
    if show_fps.0
        && let Some(fps) = diagnostics
            .get(&FrameTimeDiagnosticsPlugin::FPS)
            .and_then(|d| d.smoothed())
    {
        let size = ctx.viewport_rect().size();
        egui::Area::new(egui::Id::new("fps"))
            .pivot(egui::Align2::RIGHT_TOP)
            .fixed_pos(egui::pos2(size.x - 12.0, 12.0))
            .show(ctx, |ui| {
                hud_chip(ui, &format!("FPS: {:.0}", fps));
            });
    }
}

/// La posizione di un abitante, cercato per nome (anche solo una parte, senza maiuscole).
fn npc_position(q: &UiQueries, name: &str) -> Option<Vec3> {
    let wanted = name.to_lowercase();
    let mut found = None;
    for (_, t, npc, _) in q.npcs.iter() {
        let have = npc.name.to_lowercase();
        if have == wanted {
            return Some(t.translation());
        }
        if found.is_none() && have.contains(&wanted) {
            found = Some(t.translation());
        }
    }
    found
}

/// Il punto verso cui portano bussola e segnalino per la voce seguita.
fn quest_target(
    entry: &QuestEntry,
    quest: &QuestState,
    player: Vec3,
    q: &UiQueries,
) -> Option<Vec3> {
    // «Denaro Rubato»: il ladro e le monete si muovono, li si cerca qui.
    if entry.id == "denaro_rubato" {
        match quest.stage {
            QuestStage::SeekThief => return q.thief_pos.single().ok().map(|t| t.translation()),
            QuestStage::Collecting => {
                return q
                    .coins_pos
                    .iter()
                    .map(|t| t.translation())
                    .min_by(|a, b| a.distance(player).total_cmp(&b.distance(player)));
            }
            _ => {}
        }
    }
    match entry.target.as_ref()? {
        crate::quests::Target::Npc(name) => npc_position(q, name),
        // Un punto dell'altra regione qui non esiste: niente bussola né segnalino.
        crate::quests::Target::At(_) if entry.region != crate::region::current() => None,
        crate::quests::Target::At(p) => {
            let ground = q
                .field
                .as_ref()
                .map_or(player.y, |f| f.height_at(p.x, p.y).max(0.0));
            Some(Vec3::new(p.x, ground + 1.0, p.y))
        }
    }
}

/// Il segnalino dell'obiettivo sullo schermo, con la distanza. Fuori dallo schermo (o alle spalle)
/// resta sul bordo e punta dalla parte giusta.
fn draw_target_marker(
    ctx: &egui::Context,
    target: Vec3,
    player: Vec3,
    cameras: &Query<(&Camera, &GlobalTransform), With<Camera3d>>,
) {
    let Ok((camera, cam_t)) = cameras.single() else {
        return;
    };
    let dist = target.distance(player);
    if dist < 2.5 {
        return;
    }
    let view = ctx.viewport_rect();
    let margin = 48.0;
    let inner = view.shrink(margin);
    let gold = crate::ui_style::GOLD;
    let shadow = egui::Color32::from_black_alpha(170);
    let local = cam_t
        .affine()
        .inverse()
        .transform_point3(target + Vec3::Y * 0.6);
    let on_screen = (local.z < 0.0)
        .then(|| camera.world_to_viewport(cam_t, target + Vec3::Y * 0.6).ok())
        .flatten()
        .map(|p| crate::ui_style::screen_to_ui(ctx, p))
        .filter(|p| inner.contains(*p));
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Background,
        egui::Id::new("quest_marker"),
    ));
    let label = if dist >= 1000.0 {
        format!("{:.1} km", dist / 1000.0)
    } else {
        format!("{dist:.0} m")
    };
    let font = egui::FontId::proportional(15.0);
    match on_screen {
        Some(at) => {
            // Un rombo dorato con una punta verso il basso, e la distanza sotto.
            let r = 9.0;
            let diamond = vec![
                at + egui::vec2(0.0, -r),
                at + egui::vec2(r, 0.0),
                at + egui::vec2(0.0, r),
                at + egui::vec2(-r, 0.0),
            ];
            painter.add(egui::Shape::convex_polygon(
                diamond,
                gold,
                egui::Stroke::new(1.5, shadow),
            ));
            painter.text(
                at + egui::vec2(1.0, r + 9.0),
                egui::Align2::CENTER_TOP,
                &label,
                font.clone(),
                shadow,
            );
            painter.text(
                at + egui::vec2(0.0, r + 8.0),
                egui::Align2::CENTER_TOP,
                &label,
                font,
                egui::Color32::WHITE,
            );
        }
        None => {
            // Sul bordo, nella direzione dell'obiettivo (alle spalle: in basso).
            let mut dir = egui::vec2(local.x, -local.y);
            if local.z >= 0.0 {
                dir.y = dir.y.abs().max(0.3);
            }
            if dir.length() < 1e-3 {
                dir = egui::vec2(0.0, 1.0);
            }
            let dir = dir.normalized();
            let c = view.center();
            let half = inner.size() / 2.0;
            let t = (half.x / dir.x.abs().max(1e-3)).min(half.y / dir.y.abs().max(1e-3));
            let at = c + dir * t;
            let side = egui::vec2(-dir.y, dir.x);
            painter.add(egui::Shape::convex_polygon(
                vec![at + dir * 14.0, at + side * 9.0, at - side * 9.0],
                gold,
                egui::Stroke::new(1.5, shadow),
            ));
            painter.text(
                at - dir * 16.0,
                egui::Align2::CENTER_CENTER,
                &label,
                font,
                egui::Color32::WHITE,
            );
        }
    }
}

/// Coordinate x,z del player in un chip centrato sotto la bussola.
fn draw_coords(ctx: &egui::Context, player_pos: Vec3) {
    let size = ctx.viewport_rect().size();
    egui::Area::new(egui::Id::new("coords"))
        .pivot(egui::Align2::CENTER_TOP)
        .fixed_pos(egui::pos2(size.x / 2.0, 70.0))
        .show(ctx, |ui| {
            hud_chip(
                ui,
                &format!(
                    "X {:.1}   Y {:.1}   Z {:.1}",
                    player_pos.x,
                    player_pos.y - 0.85, // quota dei piedi (centro capsula - metà altezza)
                    player_pos.z
                ),
            );
        });
}

/// Etichetta HUD leggibile: testo chiaro e grande su sfondo scuro semi-opaco.
/// Il karma accanto alle monete (ADR 0066): azzurro se buono, grigio chiaro se neutro, rosso se
/// cattivo, con un pallino del suo colore.
fn karma_chip(ui: &mut egui::Ui, karma: i32) {
    let (word, color) = crate::stealth::karma_look(karma);
    egui::Frame::default()
        .fill(egui::Color32::from_rgba_unmultiplied(8, 11, 18, 245))
        .stroke(egui::Stroke::new(1.5, color))
        .corner_radius(egui::CornerRadius::same(7))
        .inner_margin(egui::Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                ui.painter().circle_filled(dot.center(), 6.0, color);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!("Karma {karma:+} · {word}"))
                            .size(19.0)
                            .strong()
                            .color(color),
                    )
                    .wrap_mode(egui::TextWrapMode::Extend),
                );
            });
        });
}

fn hud_chip(ui: &mut egui::Ui, text: &str) {
    egui::Frame::default()
        .fill(egui::Color32::from_rgba_unmultiplied(8, 11, 18, 245))
        .stroke(egui::Stroke::new(
            1.5,
            egui::Color32::from_rgb(170, 180, 205),
        ))
        .corner_radius(egui::CornerRadius::same(7))
        .inner_margin(egui::Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(text)
                        .size(19.0)
                        .strong()
                        .color(egui::Color32::WHITE),
                )
                .wrap_mode(egui::TextWrapMode::Extend),
            );
        });
}

/// Banner titolo quest (es. "Denaro Rubato"), sotto bussola e coordinate.
fn draw_title_banner(ctx: &egui::Context, text: &str) {
    let size = ctx.viewport_rect().size();
    let painter = ctx.layer_painter(egui::LayerId::background());
    let galley = painter.layout_no_wrap(
        text.to_string(),
        egui::FontId::proportional(24.0),
        crate::ui_style::GOLD,
    );
    let pad = egui::vec2(24.0, 10.0);
    let rect = egui::Rect::from_center_size(
        egui::pos2(
            size.x / 2.0,
            (size.y * 0.20).max(150.0) + galley.size().y / 2.0,
        ),
        galley.size() + pad * 2.0,
    );
    painter.rect_filled(
        rect,
        egui::CornerRadius::same(8),
        crate::ui_style::PANEL_FILL,
    );
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(8),
        egui::Stroke::new(2.0, crate::ui_style::GOLD_EDGE),
        egui::StrokeKind::Inside,
    );
    painter.galley(rect.min + pad, galley, crate::ui_style::GOLD);
}

/// Stato di un obiettivo della quest nel pannello TAB.
/// Disegna l'icona di stato di un obiettivo (con il painter, senza emoji:
/// i font di egui non garantiscono quei glifi).
fn draw_obj_icon(painter: &egui::Painter, c: egui::Pos2, state: ObjState) {
    let r = 9.0;
    match state {
        ObjState::Done => {
            painter.circle_filled(c, r, egui::Color32::from_rgb(52, 190, 90));
            painter.add(egui::Shape::line(
                vec![
                    egui::pos2(c.x - 4.5, c.y + 0.5),
                    egui::pos2(c.x - 1.0, c.y + 4.0),
                    egui::pos2(c.x + 5.0, c.y - 3.5),
                ],
                egui::Stroke::new(2.4, egui::Color32::WHITE),
            ));
        }
        ObjState::Current => {
            painter.circle_filled(c, r, egui::Color32::from_rgb(56, 150, 255));
            painter.circle_stroke(
                c,
                r,
                egui::Stroke::new(1.5, egui::Color32::from_rgb(190, 225, 255)),
            );
        }
        ObjState::Pending => {
            painter.circle_stroke(
                c,
                r - 1.0,
                egui::Stroke::new(1.5, egui::Color32::from_rgb(120, 130, 150)),
            );
        }
        ObjState::Failed => {
            let red = egui::Color32::from_rgb(235, 60, 55);
            let d = 5.5;
            painter.line_segment(
                [egui::pos2(c.x - d, c.y - d), egui::pos2(c.x + d, c.y + d)],
                egui::Stroke::new(3.0, red),
            );
            painter.line_segment(
                [egui::pos2(c.x - d, c.y + d), egui::pos2(c.x + d, c.y - d)],
                egui::Stroke::new(3.0, red),
            );
        }
    }
}

/// Pannello obiettivi (tenendo premuto TAB) della quest attiva: icone di stato
/// (spunta verde = completato, sfera azzurra = in corso, X rossa = fallito).
fn draw_objectives(ctx: &egui::Context, entry: &QuestEntry) {
    let size = ctx.viewport_rect().size();
    egui::Area::new(egui::Id::new("objectives"))
        .fixed_pos(egui::pos2(size.x - 400.0, size.y / 2.0 - 90.0))
        .show(ctx, |ui| {
            let frame = egui::Frame::default()
                .fill(egui::Color32::from_rgba_unmultiplied(12, 16, 24, 240))
                .stroke(egui::Stroke::new(
                    1.5,
                    egui::Color32::from_rgb(230, 190, 90),
                ))
                .inner_margin(egui::Margin::symmetric(16, 12))
                .corner_radius(egui::CornerRadius::same(8));
            frame.show(ui, |ui| {
                ui.set_max_width(340.0);
                ui.label(
                    egui::RichText::new(format!("Obiettivi — {}", entry.title))
                        .strong()
                        .size(17.0)
                        .color(egui::Color32::from_rgb(255, 214, 102)),
                );
                ui.add_space(8.0);
                objective_rows(ui, &entry.objectives, 340.0, 16.0);
            });
        });
}

/// Righe obiettivo con icona di stato; i testi lunghi vanno a capo.
fn objective_rows(ui: &mut egui::Ui, objectives: &[(String, ObjState)], w: f32, font: f32) {
    for (text, st) in objectives {
        let color = match st {
            ObjState::Pending => egui::Color32::from_rgb(150, 158, 178),
            _ => egui::Color32::from_rgb(245, 248, 255),
        };
        let galley = ui.painter().layout(
            text.clone(),
            egui::FontId::proportional(font),
            color,
            w - 30.0,
        );
        let h = (galley.size().y + 8.0).max(28.0);
        let (rect, _resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
        draw_obj_icon(
            ui.painter(),
            egui::pos2(rect.left() + 11.0, rect.top() + 14.0),
            *st,
        );
        let first_line = galley
            .rows
            .first()
            .map_or(galley.size().y, |r| r.rect().height());
        ui.painter().galley(
            egui::pos2(rect.left() + 30.0, rect.top() + 14.0 - first_line / 2.0),
            galley,
            color,
        );
    }
}

/// Tab selezionato del diario.
#[derive(Resource, Default, PartialEq, Eq, Clone, Copy)]
pub enum JournalTab {
    #[default]
    Todo,
    Done,
    /// «Volti e segreti»: abitanti incontrati, fiducia e segreti scoperti (ADR 0040).
    Faces,
}

/// Diario delle quest (tasto J): due tab, ogni quest espandibile.
fn draw_journal(
    ctx: &egui::Context,
    entries: &[QuestEntry],
    tab: &mut JournalTab,
    karma: &crate::karma::Karma,
    secrets: &crate::karma::Secrets,
    tracked: &mut crate::quests::Tracked,
) {
    let followed = tracked.pick(entries).map(|e| e.id.clone());
    let todo = entries
        .iter()
        .filter(|e| e.status == QuestStatus::Active)
        .count();
    let done = entries.len() - todo;
    egui::Window::new("Diario")
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .collapsible(false)
        .resizable(false)
        .fixed_size(egui::vec2(600.0, 440.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(tab, JournalTab::Todo, format!("Da fare ({todo})"));
                ui.selectable_value(tab, JournalTab::Done, format!("Completate ({done})"));
                ui.selectable_value(
                    tab,
                    JournalTab::Faces,
                    format!(
                        "Volti e segreti ({})",
                        karma.met.union(&karma.revealed).count()
                    ),
                );
            });
            ui.separator();
            if *tab == JournalTab::Faces {
                draw_faces(ui, karma, secrets);
                ui.separator();
                ui.label("J / Esc = chiudi");
                return;
            }
            let wanted = if *tab == JournalTab::Todo {
                QuestStatus::Active
            } else {
                QuestStatus::Completed
            };
            let shown: Vec<&QuestEntry> = entries.iter().filter(|e| e.status == wanted).collect();
            egui::ScrollArea::vertical().show(ui, |ui| {
                if shown.is_empty() {
                    ui.label("Nessuna quest.");
                }
                // Raggruppate per tipo: storia principale, secondarie, eventi, generate dall'IA.
                for kind in crate::quests::QuestKind::ALL {
                    let group: Vec<&&QuestEntry> =
                        shown.iter().filter(|e| e.kind == kind).collect();
                    if group.is_empty()
                        && !(kind == crate::quests::QuestKind::Ai && wanted == QuestStatus::Active)
                    {
                        continue;
                    }
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(kind.label())
                            .strong()
                            .size(15.0)
                            .color(egui::Color32::from_rgb(170, 178, 196)),
                    );
                    if group.is_empty() {
                        ui.label(
                            egui::RichText::new("Ancora nessuna.")
                                .italics()
                                .color(egui::Color32::from_rgb(150, 158, 178)),
                        );
                    }
                    for e in group {
                        let is_followed = followed.as_deref() == Some(e.id.as_str());
                        let id = ui.make_persistent_id(("quest", &e.id));
                        egui::collapsing_header::CollapsingState::load_with_default_open(
                            ui.ctx(),
                            id,
                            false,
                        )
                        .show_header(ui, |ui| {
                            ui.label(
                                egui::RichText::new(&e.title)
                                    .size(19.0)
                                    .color(egui::Color32::from_rgb(255, 214, 102)),
                            );
                            if e.status == QuestStatus::Active {
                                if is_followed {
                                    ui.label(
                                        egui::RichText::new("★ Seguita")
                                            .color(crate::ui_style::GOLD),
                                    );
                                } else if ui.small_button("Segui").clicked() {
                                    tracked.0 = Some(e.id.clone());
                                    info!("[QUEST] seguita: {}", e.id);
                                }
                            }
                        })
                        .body(|ui| {
                            ui.label(&e.summary);
                            ui.add_space(6.0);
                            objective_rows(ui, &e.objectives, 520.0, 17.0);
                        });
                    }
                }
            });
            ui.separator();
            ui.label("J / Esc = chiudi");
        });
}

/// Scheda «Volti e segreti» del diario: la bilancia del karma e gli abitanti incontrati.
fn draw_faces(ui: &mut egui::Ui, karma: &crate::karma::Karma, secrets: &crate::karma::Secrets) {
    let grey = egui::Color32::from_rgb(170, 178, 196);
    ui.label(
        egui::RichText::new(format!(
            "La Bilancia di Ma'at: {} ({:+})",
            crate::karma::heart(karma.global),
            karma.global
        ))
        .size(18.0)
        .color(crate::ui_style::GOLD),
    );
    ui.add_space(4.0);
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.set_width(560.0);
        let met: Vec<_> = secrets
            .0
            .iter()
            // Chi hai conosciuto, e chi conosci solo per un indizio letto (ADR 0045).
            .filter(|s| karma.met.contains(&s.name.to_lowercase()) || karma.knows_secret(&s.name))
            .collect();
        if met.is_empty() {
            ui.label("Non hai ancora parlato con nessuno.");
        }
        for s in met {
            let trust = karma.trust_of(&s.name);
            let bond = crate::karma::Bond::of(trust);
            egui::CollapsingHeader::new(
                egui::RichText::new(format!("{} — {}", s.name, bond.name()))
                    .size(18.0)
                    .color(crate::ui_style::GOLD),
            )
            .id_salt(&s.name)
            .show(ui, |ui| {
                ui.add(
                    egui::ProgressBar::new(
                        (trust.max(0) as f32 / crate::karma::KINDRED as f32).min(1.0),
                    )
                    .desired_width(220.0)
                    .desired_height(8.0),
                );
                if bond != crate::karma::Bond::Stranger && bond != crate::karma::Bond::Wary {
                    ui.label(egui::RichText::new(format!("Gli è caro: {}", s.dear)).color(grey));
                    if let Some(gift) = s.gift {
                        ui.label(
                            egui::RichText::new(format!("Gradisce in dono: {}", gift.name()))
                                .color(grey),
                        );
                    }
                }
                ui.add_space(4.0);
                if karma.knows_secret(&s.name) {
                    ui.label(&s.summary);
                } else {
                    ui.label(
                        egui::RichText::new("Senti che custodisce ancora un pensiero non detto.")
                            .italics()
                            .color(grey),
                    );
                }
            });
        }
    });
}

/// Fumetti sopra la testa di chi parla (proiezione world→screen).
fn draw_barks(
    ctx: &egui::Context,
    barks: &Barks,
    transforms: &Query<&GlobalTransform>,
    cameras: &Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    anchors: &Query<&crate::hud::NameAnchor>,
) {
    let Ok((camera, cam_t)) = cameras.single() else {
        return;
    };
    for (i, b) in barks.0.iter().enumerate() {
        let Ok(t) = transforms.get(b.entity) else {
            continue;
        };
        // Il fumetto sta SOTTO la targhetta del nome (stesso punto di ancoraggio).
        let h = anchors.get(b.entity).map_or(1.3, |a| a.0);
        let Ok(screen) = camera.world_to_viewport(cam_t, t.translation() + Vec3::Y * h) else {
            continue;
        };
        let screen = crate::ui_style::screen_to_ui(ctx, screen);
        egui::Area::new(egui::Id::new(("bark", i)))
            .pivot(egui::Align2::CENTER_TOP)
            .fixed_pos(egui::pos2(screen.x, screen.y + 8.0))
            .show(ctx, |ui| {
                egui::Frame::default()
                    .fill(egui::Color32::from_rgba_unmultiplied(14, 18, 28, 235))
                    .stroke(egui::Stroke::new(
                        1.5,
                        egui::Color32::from_rgb(230, 190, 90),
                    ))
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .corner_radius(egui::CornerRadius::same(8))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(&b.speaker)
                                .strong()
                                .size(14.0)
                                .color(egui::Color32::from_rgb(255, 214, 102)),
                        );
                        ui.label(
                            egui::RichText::new(&b.text)
                                .size(18.0)
                                .color(egui::Color32::WHITE),
                        );
                    });
            });
    }
}
