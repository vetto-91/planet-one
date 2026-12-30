//! Contenitori del mondo (ADR 0023): bauli, armadi, botti, casse e scaffali con un loro inventario.
//!
//! I mobili sono registrati dagli edifici (`Interior.containers`); il contenuto vive nella risorsa
//! [`Containers`], con una chiave stabile, così sopravvive alla ricostruzione degli edifici (F4).
//! Come l'inventario del giocatore, non viene salvato su disco.

use crate::AppState;
use crate::entities::Interactable;
use crate::hut::{PropKind, PropState};
use crate::inventory::{Equipment, Inventory, ItemKind, ItemStack};
use crate::inventory_ui::{ItemIcons, normalize, paint_icon};
use crate::thievery::Thievery;
use one_engine::prelude::*;
use one_engine::ui::{EguiContexts, egui};
use std::collections::HashMap;

/// Riferimento per le capienze: quanto porta il giocatore (kg). Non è un limite applicato a lui.
pub const PLAYER_CARRY_KG: f32 = 30.0;

/// Quanto può contenere un mobile. `Unlimited` è per la casa e il deposito del giocatore.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Capacity {
    Limited(f32),
    #[allow(dead_code)] // usato quando arriveranno casa di proprietà e deposito
    Unlimited,
}

impl Capacity {
    /// Peso ancora libero con `used` kg già dentro.
    fn free(self, used: f32) -> f32 {
        match self {
            Capacity::Limited(kg) => (kg - used).max(0.0),
            Capacity::Unlimited => f32::INFINITY,
        }
    }

    fn label(self, used: f32) -> String {
        match self {
            Capacity::Limited(kg) => format!("{used:.1} / {kg:.0} kg"),
            Capacity::Unlimited => format!("{used:.1} kg (illimitata)"),
        }
    }
}

/// Tipo di mobile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContainerKind {
    Shelf,
    Crate,
    Barrel,
    Chest,
    Wardrobe,
    /// Fuori dalle case (Atto I, ADR 0078): il nido di una gazza e un mucchietto sulla riva.
    Nest,
    Heap,
    /// Il cuore di un tronco cavo (gli eventi dell'Atto I, ADR 0079).
    Hollow,
}

impl ContainerKind {
    pub fn name(self) -> &'static str {
        match self {
            ContainerKind::Shelf => "scaffale",
            ContainerKind::Crate => "cassa",
            ContainerKind::Barrel => "botte",
            ContainerKind::Chest => "baule",
            ContainerKind::Wardrobe => "armadio",
            ContainerKind::Nest => "nido",
            ContainerKind::Heap => "mucchio",
            ContainerKind::Hollow => "tronco cavo",
        }
    }

    /// Multiplo di quanto porta il giocatore, secondo la grandezza del mobile.
    fn size_factor(self) -> f32 {
        match self {
            ContainerKind::Shelf => 5.0,
            ContainerKind::Crate => 6.0,
            ContainerKind::Barrel => 7.0,
            ContainerKind::Chest => 8.0,
            ContainerKind::Wardrobe => 10.0,
            ContainerKind::Nest | ContainerKind::Heap | ContainerKind::Hollow => 5.0,
        }
    }

    pub fn capacity(self) -> Capacity {
        Capacity::Limited(PLAYER_CARRY_KG * self.size_factor())
    }
}

/// Dove sta un mobile dentro il suo edificio (coordinate locali).
#[derive(Clone, Copy, Debug)]
pub struct ContainerSpot {
    pub pos: Vec3,
    pub kind: ContainerKind,
}

/// Maniglia di un contenitore nel mondo.
#[derive(Component)]
pub struct Container {
    pub key: String,
    pub kind: ContainerKind,
    pub building: String,
    /// La casa precisa, come in `abitanti.txt` («casa-media 0»); vuota fuori dalle case.
    pub home: String,
}

/// Componenti di un contenitore nel mondo.
pub fn bundle(kind: ContainerKind, pos: Vec3, key: String, building: &str) -> impl Bundle {
    bundle_in(kind, pos, key, building, "")
}

/// Come [`bundle`], per un mobile di una casa precisa (`home`, «casa-media 0»).
pub fn bundle_in(
    kind: ContainerKind,
    pos: Vec3,
    key: String,
    building: &str,
    home: &str,
) -> impl Bundle {
    (
        Container {
            key,
            kind,
            building: building.to_string(),
            home: home.to_string(),
        },
        PropKind::Container,
        PropState { on: false },
        Interactable {
            prompt: container_prompt(kind, false),
            range: 2.6,
            aim: Some(0.45),
            use_from: None,
        },
        Transform::from_translation(pos),
    )
}

/// Contenuto di un mobile.
#[derive(Clone, Debug)]
pub struct Store {
    pub capacity: Capacity,
    pub items: Vec<ItemStack>,
}

impl Store {
    pub fn empty(capacity: Capacity) -> Self {
        Self {
            capacity,
            items: Vec::new(),
        }
    }

    pub fn weight(&self) -> f32 {
        self.items
            .iter()
            .filter_map(|s| s.kind.weight_kg().map(|w| w * s.qty as f32))
            .sum::<f32>()
            .abs() // la somma vuota è -0.0
    }

    pub fn qty(&self, kind: ItemKind) -> u32 {
        self.items
            .iter()
            .find(|s| s.kind == kind)
            .map_or(0, |s| s.qty)
    }

    fn add(&mut self, kind: ItemKind, qty: u32) {
        match self.items.iter_mut().find(|s| s.kind == kind) {
            Some(slot) => slot.qty += qty,
            None => self.items.push(ItemStack { kind, qty }),
        }
    }

    fn remove(&mut self, kind: ItemKind, qty: u32) {
        if let Some(slot) = self.items.iter_mut().find(|s| s.kind == kind) {
            slot.qty = slot.qty.saturating_sub(qty);
        }
        self.items.retain(|s| s.qty > 0);
    }
}

/// Dal mobile al giocatore; restituisce quanti ne ha spostati.
pub fn take(store: &mut Store, inventory: &mut Inventory, kind: ItemKind, qty: u32) -> u32 {
    let moved = qty.min(store.qty(kind));
    if moved > 0 {
        store.remove(kind, moved);
        inventory.add(kind, moved);
    }
    moved
}

/// Dal giocatore al mobile, senza superare la capienza; restituisce quanti ne ha spostati.
pub fn put(store: &mut Store, inventory: &mut Inventory, kind: ItemKind, qty: u32) -> u32 {
    let mut moved = qty.min(inventory.qty(kind));
    if let Some(weight) = kind.weight_kg() {
        let fits = (store.capacity.free(store.weight()) / weight + 1e-4).floor();
        moved = moved.min(fits as u32);
    }
    if moved > 0 {
        inventory.consume(kind, moved);
        store.add(kind, moved);
    }
    moved
}

/// Numero pseudo-casuale stabile in 0..1 dalla chiave del mobile.
pub(crate) fn roll(key: &str, salt: u32) -> f32 {
    let mut h: u32 = 0x811C_9DC5 ^ salt.wrapping_mul(0x9E37_79B1);
    for b in key.bytes() {
        h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
    }
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 13;
    (h & 0xFF_FFFF) as f32 / 0x100_0000 as f32
}

/// Contenuto iniziale: poche cose a tema, sempre uguali per lo stesso mobile. Alcuni sono vuoti.
pub fn starting_items(
    kind: ContainerKind,
    building: &str,
    home: &str,
    key: &str,
) -> Vec<(ItemKind, u32)> {
    use ContainerKind as K;
    use ItemKind::*;
    // I mobili della casa che ti sei costruito sono vuoti: li riempi tu.
    if building == crate::house::KIND {
        return Vec::new();
    }
    // I rottami del naufragio sulla spiaggia (piazzamenti P-1280…1282, ADR 0047).
    // Gli eventi dell'isola (ADR 0053): la cassa del relitto e il sacchetto nel tronco cavo.
    // Le casse della trama dell'Atto I (ADR 0076).
    if let Some(items) = crate::act_one::chest_contents(key) {
        return items;
    }
    // Gli eventi dell'Atto I (ADR 0079).
    if let Some(items) = crate::north_events::contents(key) {
        return items;
    }
    match key {
        "evento:ec01" => return vec![(Coin, 8), (HealthPotion, 1)],
        "evento:ec09" => return vec![(Coin, 12), (Arrow, 6)],
        // La cassa sommersa al largo della spiaggia del relitto, da aprire in apnea (ADR 0055).
        crate::diving::SUNKEN_KEY => return vec![(Coin, 45), (HealthPotion, 2), (Lockpick, 2)],
        _ => {}
    }
    match key.split(':').next() {
        Some("1280") => return vec![(Apple, 2), (HealthPotion, 1)],
        Some("1281") => return vec![(Coin, 6), (Apple, 1)],
        Some("1282") => return vec![(Satchel, 1)],
        _ => {}
    }
    // Indizi: nel primo mobile di certi edifici c'è un quaderno o una lettera (ADR 0045).
    let first = key.ends_with(":0") && key.matches(':').count() == 2;
    let clue = crate::karma::clue_in(building)
        .or_else(|| crate::karma::clue_in(home))
        .filter(|_| first)
        .map(|r| (ItemKind::Relic(r), 1));
    if roll(key, 0) < 0.2 {
        return clue.into_iter().collect();
    }
    let n = |salt: u32, lo: u32, hi: u32| lo + (roll(key, salt) * (hi - lo + 1) as f32) as u32;
    let chance = |salt: u32, p: f32| roll(key, salt) < p;
    let mut out = Vec::new();
    match (kind, building) {
        (K::Crate, "bancarella-frutta") => out.push((Apple, n(1, 4, 9))),
        (K::Crate, "bancarella-pesce") | (K::Crate | K::Barrel, "molo") => {
            out.push((Fish, n(1, 2, 6)));
        }
        (K::Crate, "bancarella-erbe") => out.push((HealthPotion, n(1, 1, 3))),
        (_, "arcere") => {
            out.push((Arrow, n(1, 8, 20)));
            if chance(2, 0.15) {
                out.push((Bow, 1));
            }
        }
        (_, "fabbro") => {
            if chance(1, 0.35) {
                out.push((ShortSword, 1));
            }
            out.push((Coin, n(2, 2, 8)));
        }
        (K::Chest | K::Wardrobe, "caserma") => {
            out.push((Arrow, n(1, 5, 12)));
            if chance(2, 0.2) {
                out.push((Shield, 1));
            }
        }
        // Casse delle mareggiate: lucchetto di bronzo, nessun padrone (ADR 0046).
        (K::Chest, "mareggiata") => {
            out.push((Coin, n(1, 8, 24)));
            if chance(2, 0.5) {
                out.push((HealthPotion, 1));
            }
            if chance(3, 0.35) {
                out.push((Arrow, n(4, 5, 12)));
            }
            if chance(5, 0.25) {
                out.push((Lockpick, 1));
            }
        }
        (K::Chest, "grotta") => {
            out.push((Coin, n(1, 25, 70)));
            if chance(2, 0.6) {
                out.push((HealthPotion, 2));
            }
            if chance(3, 0.3) {
                out.push((LongSword, 1));
            }
        }
        (K::Chest, _) => {
            out.push((Coin, n(1, 3, 18)));
            if chance(2, 0.35) {
                out.push((HealthPotion, 1));
            }
        }
        (K::Barrel, _) => out.push((Apple, n(1, 2, 6))),
        (K::Crate, _) => out.push((Apple, n(1, 1, 4))),
        (K::Shelf, _) => {
            if chance(1, 0.4) {
                out.push((HealthPotion, 1));
            } else {
                out.push((Apple, n(2, 1, 3)));
            }
        }
        (K::Wardrobe, _) => {
            if chance(1, 0.4) {
                out.push((Coin, n(2, 1, 6)));
            }
        }
        (K::Nest | K::Heap | K::Hollow, _) => {}
    }
    out.extend(clue);
    out
}

/// Contenuti di tutti i mobili aperti almeno una volta e mobile aperto ora.
#[derive(Resource, Default)]
pub struct Containers {
    stores: HashMap<String, Store>,
    kinds: HashMap<String, ContainerKind>,
    open: Option<(String, ContainerKind)>,
    /// Il mobile aperto è il baule di qualcuno: ciò che se ne prende è refurtiva.
    open_owned: bool,
}

impl Containers {
    /// Apre un mobile; alla prima apertura ne genera il contenuto.
    pub fn open(&mut self, c: &Container) {
        self.kinds.insert(c.key.clone(), c.kind);
        self.stores.entry(c.key.clone()).or_insert_with(|| {
            let mut store = Store::empty(c.kind.capacity());
            for (item, qty) in starting_items(c.kind, &c.building, &c.home, &c.key) {
                store.add(item, qty);
            }
            store
        });
        self.open = Some((c.key.clone(), c.kind));
        self.open_owned = crate::thievery::owned_chest(c.kind, &c.building);
        info!("[CONTAINER] aperto {} ({})", c.key, c.kind.name());
    }

    /// Il mobile è vuoto? Senza aprirlo: se non è mai stato aperto conta il contenuto iniziale.
    pub fn is_empty(&self, c: &Container) -> bool {
        match self.stores.get(&c.key) {
            Some(store) => store.items.is_empty(),
            None => starting_items(c.kind, &c.building, &c.home, &c.key).is_empty(),
        }
    }

    /// Mobili aperti almeno una volta e ormai vuoti (chiave e tipo): il bottino può tornare.
    pub fn emptied(&self) -> Vec<(String, ContainerKind)> {
        self.stores
            .iter()
            .filter(|(_, s)| s.items.is_empty())
            .filter_map(|(k, _)| Some((k.clone(), *self.kinds.get(k)?)))
            .collect()
    }

    /// Rimette qualcosa in un mobile (bottino che si rigenera, ADR 0046).
    pub fn refill(&mut self, key: &str, items: &[(ItemKind, u32)]) {
        if let Some(store) = self.stores.get_mut(key) {
            for (item, qty) in items {
                store.add(*item, *qty);
            }
        }
    }

    /// Dimentica un mobile: alla prossima apertura il contenuto torna quello iniziale (gli eventi che
    /// ricominciano, ADR 0079).
    pub fn forget(&mut self, key: &str) {
        self.stores.remove(key);
        self.kinds.remove(key);
    }

    /// Il mobile è già stato aperto almeno una volta (un baule così non è più chiuso a chiave).
    pub fn was_opened(&self, key: &str) -> bool {
        self.stores.contains_key(key)
    }

    /// Contenuto del mobile aperto (per lo stato del pilota automatico).
    pub fn open_items(&self) -> Option<(String, Vec<ItemStack>)> {
        let (key, _) = self.open.as_ref()?;
        Some((key.clone(), self.stores.get(key)?.items.clone()))
    }

    /// Il mobile aperto è il baule di qualcuno?
    pub fn open_owned(&self) -> bool {
        self.open.is_some() && self.open_owned
    }

    /// Prende tutto dal mobile aperto (come il tasto R); restituisce quanti pezzi. Se è il baule di
    /// qualcuno, ciò che si prende è refurtiva.
    pub fn take_all_open(&mut self, inventory: &mut Inventory, thievery: &mut Thievery) -> u32 {
        let owned = self.open_owned();
        let Some((key, _)) = self.open.clone() else {
            return 0;
        };
        let Some(store) = self.stores.get_mut(&key) else {
            return 0;
        };
        let mut moved = 0;
        for s in store.items.clone() {
            let n = take(store, inventory, s.kind, s.qty);
            if owned {
                thievery.add_stolen(s.kind, n);
            }
            moved += n;
        }
        moved
    }

    /// Contenuti per il salvataggio: solo i mobili già aperti, gli altri si rigenerano uguali.
    pub fn snapshot(&self) -> Vec<crate::save::ContainerSave> {
        let mut list: Vec<crate::save::ContainerSave> = self
            .stores
            .iter()
            .map(|(key, store)| crate::save::ContainerSave {
                key: key.clone(),
                kind: self.kinds.get(key).copied().unwrap_or(ContainerKind::Crate),
                items: store.items.iter().map(|s| (s.kind, s.qty)).collect(),
            })
            .collect();
        list.sort_by(|a, b| a.key.cmp(&b.key));
        list
    }

    /// Ripristina i contenuti letti da un salvataggio.
    pub fn restore(&mut self, saved: &[crate::save::ContainerSave]) {
        self.stores.clear();
        self.kinds.clear();
        self.open = None;
        self.open_owned = false;
        for c in saved {
            let mut store = Store::empty(c.kind.capacity());
            for (item, qty) in &c.items {
                store.add(*item, *qty);
            }
            self.stores.insert(c.key.clone(), store);
            self.kinds.insert(c.key.clone(), c.kind);
        }
    }
}

/// Scelta fatta nella finestra.
enum Action {
    Take(ItemKind, u32),
    Put(ItemKind, u32),
    TakeAll,
}

/// Una riga: icona, nome, quantità e i pulsanti per spostare una unità o tutte.
fn row(
    ui: &mut egui::Ui,
    icons: Option<&ItemIcons>,
    stack: &ItemStack,
    (one, all): (&str, &str),
) -> Option<u32> {
    let mut chosen = None;
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), egui::Sense::hover());
        paint_icon(ui, icons, stack.kind, rect);
        ui.vertical(|ui| {
            ui.set_width(130.0);
            ui.label(egui::RichText::new(stack.kind.name()).strong());
            let weight = stack.kind.weight_kg().map_or_else(
                || format!("×{}", stack.qty),
                |w| format!("×{} · {:.1} kg", stack.qty, w * stack.qty as f32),
            );
            ui.label(egui::RichText::new(weight).size(13.0));
        });
        if ui.button(one).clicked() {
            chosen = Some(1);
        }
        if stack.qty > 1 && ui.button(all).clicked() {
            chosen = Some(stack.qty);
        }
    });
    chosen
}

fn sorted(items: &[ItemStack]) -> Vec<ItemStack> {
    let mut list: Vec<ItemStack> = items.iter().filter(|s| s.qty > 0).cloned().collect();
    list.sort_by_cached_key(|s| normalize(s.kind.name()));
    list
}

/// Sistema (egui): due colonne, oggetti del giocatore e del mobile.
#[allow(clippy::too_many_arguments)]
pub fn container_window(
    mut contexts: EguiContexts,
    mut containers: ResMut<Containers>,
    mut inventory: ResMut<Inventory>,
    mut equip: ResMut<Equipment>,
    icons: Option<Res<ItemIcons>>,
    mut next: ResMut<NextState<AppState>>,
    load: Res<crate::character::Load>,
    mut thievery: ResMut<Thievery>,
) {
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    let Some((key, kind)) = containers.open.clone() else {
        next.set(AppState::Playing);
        return;
    };
    let owned = containers.open_owned();
    let Some(store) = containers.stores.get_mut(&key) else {
        next.set(AppState::Playing);
        return;
    };
    let size = ctx.viewport_rect().size();
    let width = 860.0_f32.min(size.x - 30.0);
    let frame = egui::Frame::default()
        .fill(egui::Color32::from_rgba_unmultiplied(10, 12, 20, 250))
        .stroke(egui::Stroke::new(2.0, crate::ui_style::GOLD))
        .inner_margin(egui::Margin::symmetric(20, 14))
        .corner_radius(egui::CornerRadius::same(10));
    let mut action = None;
    let mut close = ctx.input(|i| i.key_pressed(egui::Key::E) || i.key_pressed(egui::Key::Tab));
    if ctx.input(|i| i.key_pressed(egui::Key::R)) && !store.items.is_empty() {
        action = Some(Action::TakeAll);
    }
    let list_height = (size.y - 240.0).max(120.0);
    egui::Area::new(egui::Id::new("container_panel"))
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.set_width(width);
            frame.show(ui, |ui| {
                ui.set_min_width(width - 40.0);
                ui.columns(2, |cols| {
                    cols[0].label(
                        egui::RichText::new("Il tuo inventario")
                            .strong()
                            .size(20.0)
                            .color(crate::ui_style::GOLD),
                    );
                    cols[0].label(format!("{:.1} / {:.1} kg", load.weight, load.capacity));
                    cols[0].separator();
                    egui::ScrollArea::vertical()
                        .id_salt("container_player")
                        .max_height(list_height)
                        .show(&mut cols[0], |ui| {
                            for s in sorted(&inventory.slots) {
                                if let Some(q) = row(ui, icons.as_deref(), &s, ("Posa", "Tutti")) {
                                    action = Some(Action::Put(s.kind, q));
                                }
                            }
                        });
                    let title = {
                        let name = kind.name();
                        let mut c = name.chars();
                        c.next().map_or_else(String::new, |f| {
                            f.to_uppercase().collect::<String>() + c.as_str()
                        })
                    };
                    cols[1].label(
                        egui::RichText::new(title)
                            .strong()
                            .size(20.0)
                            .color(crate::ui_style::GOLD),
                    );
                    cols[1].label(store.capacity.label(store.weight()));
                    cols[1].separator();
                    egui::ScrollArea::vertical()
                        .id_salt("container_store")
                        .max_height(list_height)
                        .show(&mut cols[1], |ui| {
                            if store.items.is_empty() {
                                ui.label("Vuoto.");
                            }
                            for s in sorted(&store.items) {
                                if let Some(q) = row(ui, icons.as_deref(), &s, ("Prendi", "Tutti"))
                                {
                                    action = Some(Action::Take(s.kind, q));
                                }
                            }
                        });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !store.items.is_empty(),
                            egui::Button::new("Prendi tutto (R)"),
                        )
                        .clicked()
                    {
                        action = Some(Action::TakeAll);
                    }
                    if ui.button("Chiudi").clicked() {
                        close = true;
                    }
                    ui.label("R = prendi tutto   •   E, Tab o Esc = chiudi");
                });
            });
        });
    match action {
        Some(Action::Take(item, qty)) => {
            let n = take(store, &mut inventory, item, qty);
            if owned {
                thievery.add_stolen(item, n);
            }
        }
        Some(Action::Put(item, qty)) => {
            let n = put(store, &mut inventory, item, qty);
            if owned {
                thievery.return_stolen(item, n);
            }
        }
        Some(Action::TakeAll) => {
            for s in store.items.clone() {
                let n = take(store, &mut inventory, s.kind, s.qty);
                if owned {
                    thievery.add_stolen(s.kind, n);
                }
            }
        }
        None => {}
    }
    // Ciò che non si possiede più non resta addosso.
    equip.drop_missing(&inventory);
    if close {
        next.set(AppState::Playing);
    }
}

/// Prompt di un mobile: «(Vuoto)» accanto se non contiene niente, così non serve aprirlo per
/// saperlo (segnalazione 2026-11-18_22-56-48).
fn container_prompt(kind: ContainerKind, empty: bool) -> String {
    let base = format!("[E] Apri {}", kind.name());
    if empty {
        format!("{base} (Vuoto)")
    } else {
        base
    }
}

/// Sistema: aggiorna i prompt dei mobili quando il loro contenuto cambia o ne compaiono di nuovi.
pub fn label_empty_containers(
    containers: Res<Containers>,
    mut all: Query<(&Container, &mut Interactable)>,
    added: Query<(), Added<Container>>,
) {
    if !containers.is_changed() && added.is_empty() {
        return;
    }
    for (c, mut inter) in &mut all {
        let want = container_prompt(c.kind, containers.is_empty(c));
        if inter.prompt != want {
            inter.prompt = want;
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Containers>()
        .add_systems(Update, label_empty_containers);
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [ContainerKind; 5] = [
        ContainerKind::Shelf,
        ContainerKind::Crate,
        ContainerKind::Barrel,
        ContainerKind::Chest,
        ContainerKind::Wardrobe,
    ];

    #[test]
    fn capacity_is_five_to_ten_times_the_player() {
        for k in ALL {
            let Capacity::Limited(kg) = k.capacity() else {
                panic!("{k:?}: i mobili del paese hanno un limite");
            };
            let times = kg / PLAYER_CARRY_KG;
            assert!((5.0..=10.0).contains(&times), "{k:?}: {times}");
        }
        assert_eq!(
            ContainerKind::Shelf.size_factor() as u32,
            5,
            "il più piccolo vale 5"
        );
        assert_eq!(
            ContainerKind::Wardrobe.size_factor() as u32,
            10,
            "il più grande vale 10"
        );
    }

    #[test]
    fn items_move_both_ways() {
        let mut store = Store::empty(Capacity::Limited(10.0));
        let mut inv = Inventory::default();
        inv.add(ItemKind::Apple, 4);
        assert_eq!(put(&mut store, &mut inv, ItemKind::Apple, 3), 3);
        assert_eq!(
            (store.qty(ItemKind::Apple), inv.qty(ItemKind::Apple)),
            (3, 1)
        );
        assert_eq!(take(&mut store, &mut inv, ItemKind::Apple, 9), 3);
        assert!(store.items.is_empty());
        assert_eq!(inv.qty(ItemKind::Apple), 4);
    }

    #[test]
    fn limited_capacity_stops_at_the_weight() {
        // Scudi da 3,5 kg in 8 kg: ne entrano due.
        let mut store = Store::empty(Capacity::Limited(8.0));
        let mut inv = Inventory::default();
        inv.add(ItemKind::Shield, 5);
        assert_eq!(put(&mut store, &mut inv, ItemKind::Shield, 5), 2);
        assert_eq!(inv.qty(ItemKind::Shield), 3);
        // Monete e frecce non pesano: entrano comunque.
        inv.add(ItemKind::Arrow, 100);
        assert_eq!(put(&mut store, &mut inv, ItemKind::Arrow, 100), 100);
    }

    #[test]
    fn unlimited_capacity_never_refuses() {
        let mut store = Store::empty(Capacity::Unlimited);
        let mut inv = Inventory::default();
        inv.add(ItemKind::Shield, 100_000);
        assert_eq!(
            put(&mut store, &mut inv, ItemKind::Shield, 100_000),
            100_000
        );
        assert!(store.capacity.label(store.weight()).contains("illimitata"));
    }

    #[test]
    fn starting_items_repeat_and_fit() {
        let mut filled = 0;
        let mut empty = 0;
        for i in 0..200 {
            let key = format!("12:0:{i}");
            for building in [
                "casa-media",
                "bancarella-frutta",
                "molo",
                "arcere",
                "fabbro",
                "caserma",
            ] {
                for k in ALL {
                    let a = starting_items(k, building, "", &key);
                    assert_eq!(a, starting_items(k, building, "", &key));
                    let mut store = Store::empty(k.capacity());
                    for (item, qty) in a.iter().copied() {
                        store.add(item, qty);
                    }
                    let Capacity::Limited(kg) = k.capacity() else {
                        unreachable!();
                    };
                    assert!(store.weight() <= kg);
                    if a.is_empty() {
                        empty += 1;
                    } else {
                        filled += 1;
                    }
                }
            }
        }
        assert!(filled > 0 && empty > 0);
    }

    #[test]
    fn contents_survive_a_rebuilt_building() {
        let mut all = Containers::default();
        let chest = |key: &str| Container {
            key: key.to_string(),
            kind: ContainerKind::Chest,
            building: "casa".to_string(),
            home: String::new(),
        };
        all.open(&chest("7:0:1"));
        let mut inv = Inventory::default();
        inv.add(ItemKind::Shield, 1);
        let store = all.stores.get_mut("7:0:1").unwrap();
        put(store, &mut inv, ItemKind::Shield, 1);
        // La nuova entità (edificio rifatto con F4) ha la stessa chiave: nulla si rigenera.
        all.open(&chest("7:0:1"));
        assert_eq!(all.stores["7:0:1"].qty(ItemKind::Shield), 1);
    }

    #[test]
    fn furniture_registers_containers() {
        let int = crate::buildings::model("casa-media", 3).interior;
        for k in [
            ContainerKind::Shelf,
            ContainerKind::Barrel,
            ContainerKind::Chest,
        ] {
            assert!(int.containers.iter().any(|c| c.kind == k), "{k:?}");
        }
        assert!(
            !crate::buildings::model("bancarella-pesce", 3)
                .interior
                .containers
                .is_empty()
        );
        assert!(
            !crate::buildings::model("molo", 3)
                .interior
                .containers
                .is_empty()
        );
    }
}
