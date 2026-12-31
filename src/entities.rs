//! Entità (Fase 3): NPC con dialogo, trigger di interazione e nemico in patrol.
//!
//! Componenti:
//! - [`Interactable`]: marker su entità interagibili (NPC). Mostra il prompt
//!   "[E] Parla" quando il player è nel range.
//! - [`DialogState`]: resource con le righe del dialogo correntemente aperto.
//! - [`Npc`]: NPC stazionario con dialogo lineare.
//! - [`Enemy`] + [`PatrolState`]: nemico kinematico che patriglia tra waypoint,
//!   usando lo stesso `MoveAndSlide` del player (senza input utente).
//!
//! Interazione: tasto `E` quando si è nel range di un `Interactable`.
//! Dialogo: pannello in basso (stile RPG), `E`/`Invio` per avanzare,
//! `Esc` per chiudere. Il movimento resta libero durante il dialogo.

use crate::combat::EnemyHealth;
use crate::player::Player;
use crate::scene::SceneNode;
use one_engine::physics::prelude::*;
use one_engine::prelude::*;

/// Marker per entità interagibili (NPC, oggetti, ecc.).
#[derive(Component)]
pub struct Interactable {
    /// Testo del prompt mostrato quando il player è nel range.
    pub prompt: String,
    /// Raggio di interazione (m): per gli NPC è la prossimità, per gli oggetti
    /// (`aim: Some`) la distanza massima dal giocatore.
    pub range: f32,
    /// `Some(raggio)`: l'oggetto si usa solo **guardandolo** col mirino (raggio in
    /// metri attorno al suo punto di interazione) e ha priorità sull'NPC finché
    /// è guardato. `None`: solo prossimità (NPC).
    pub aim: Option<f32>,
    /// Per gli oggetti montati a parete: direzione (locale al genitore) verso il lato da cui si
    /// usano. Serve il giocatore da quel lato e linea di vista libera verso il punto davanti.
    pub use_from: Option<Vec3>,
}

/// Stato dell'NPC rispetto al dialogo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NpcMode {
    /// Al suo posto: si può parlare.
    Ready,
    /// Impegnato nella routine (cammina, accende la stufa…): non interagibile.
    Busy,
    /// Dorme: "[E]" fa solo uno "Zzz…".
    Asleep,
}

/// NPC: entità stazionaria con dialogo.
#[derive(Component)]
pub struct Npc {
    pub name: &'static str,
    /// Stato: pronto a parlare, occupato (routine) o addormentato.
    pub mode: NpcMode,
    /// Righe del dialogo, mostrate in sequenza.
    pub lines: &'static [&'static str],
    /// Chiave dell'assortimento se è un venditore (vedi `shop.rs`).
    pub shop: Option<&'static str>,
}

/// Nemico: patriglia tra waypoint.
#[derive(Component)]
#[require(EnemyMind)]
pub struct Enemy;

/// Stato di allerta: se vede il giocatore smette di pattugliare e lo attacca.
#[derive(Component, Default)]
pub struct EnemyMind {
    /// Sta inseguendo il giocatore.
    pub chase: bool,
    /// Secondi prima della prossima freccia.
    pub shot_cd: f32,
    /// Frecce tirate: una su due va al compagno che ti segue, se è in vista (ADR 0049).
    pub shots: u32,
}

/// Quanto piega di lato un nemico che aggira un ostacolo (radianti).
const DETOUR_ANGLE: f32 = 1.2;
/// Secondi quasi fermi prima di provare ad aggirare, e durata dell'aggiramento.
const STUCK_AFTER: f32 = 1.0;
const DETOUR_SECS: f32 = 1.3;
/// Aggiramenti falliti prima di passare oltre (se non visto).
const DETOURS_BEFORE_HOP: u32 = 3;
/// Secondi di cammino libero, in linea retta, perché gli aggiramenti tornino a zero: camminare
/// bene di lato durante un aggiramento non vuol dire essersi sbloccati.
const FREE_RESET: f32 = 4.0;

/// Un nemico bloccato contro un ostacolo (ADR 0059).
#[derive(Component, Default, Debug)]
pub struct Stuck {
    /// Secondi passati quasi fermi.
    still: f32,
    /// Secondi rimasti dell'aggiramento in corso.
    detour: f32,
    /// Lato dell'aggiramento: +1 sinistra, -1 destra.
    side: f32,
    /// Aggiramenti già provati senza sbloccarsi.
    tries: u32,
    /// Secondi di cammino libero dopo l'ultimo aggiramento.
    free: f32,
}

/// Cosa fare per sbloccarsi.
#[derive(Debug, PartialEq)]
pub enum Unstick {
    None,
    Detour,
    Hop,
}

impl Stuck {
    /// Un passo: `moved` metri fatti a fronte di `wanted`. Rende cosa fare.
    pub fn step(&mut self, moved: f32, wanted: f32, dt: f32) -> Unstick {
        if wanted <= 1e-4 {
            return Unstick::None;
        }
        if moved < wanted * 0.25 {
            self.still += dt;
            self.free = 0.0;
        } else {
            self.still = (self.still - 2.0 * dt).max(0.0);
            if self.detour <= 0.0 {
                self.free += dt;
                if self.free >= FREE_RESET {
                    self.tries = 0;
                }
            }
        }
        if self.still < STUCK_AFTER || self.detour > 0.0 {
            return Unstick::None;
        }
        self.still = 0.0;
        if self.tries >= DETOURS_BEFORE_HOP {
            return Unstick::Hop;
        }
        self.tries += 1;
        self.side = if self.tries % 2 == 1 { 1.0 } else { -1.0 };
        self.detour = DETOUR_SECS;
        Unstick::Detour
    }
}

/// Il primo punto libero oltre l'ostacolo, lungo la direzione voluta (2,5–5 m più avanti).
pub fn hop_spot(from: Vec3, dir: Vec3, free: impl Fn(Vec3) -> Option<Vec3>) -> Option<Vec3> {
    [2.5f32, 3.5, 4.5, 5.5]
        .into_iter()
        .find_map(|d| free(from + dir * d))
}

/// Velocità del pattugliamento (m/s): a passo, non di corsa.
pub const PATROL_SPEED: f32 = 1.5;
/// Velocità dell'inseguimento (m/s).
pub const CHASE_SPEED: f32 = 4.3;
/// Distanza (m) a cui si fermano per colpire in mischia.
pub const MELEE_STOP: f32 = 1.3;

/// Stato del patrol del nemico.
#[derive(Component)]
pub struct PatrolState {
    /// Punti di patrol (posizioni assolute nel mondo).
    pub waypoints: Vec<Vec3>,
    /// Indice del waypoint corrente.
    pub current: usize,
    /// Velocità di patrol (m/s).
    pub speed: f32,
    /// Dove si torna al posto del primo punto, se quello non si raggiunge (ADR 0059): il primo punto
    /// resta com'è perché dice da quale campo viene il nemico.
    pub home: Option<Vec3>,
}

impl PatrolState {
    /// Il punto verso cui si cammina ora.
    pub fn target(&self) -> Vec3 {
        match (self.current, self.home) {
            (0, Some(home)) => home,
            (i, _) => self.waypoints[i],
        }
    }
}

/// Resource: prompt dell'interagibile piu' vicino al player (per la UI).
/// Aggiornato da [`interact`]; `None` se nessuno nel range.
#[derive(Resource, Default)]
pub struct NearestInteract {
    pub prompt: Option<String>,
}

/// Resource: dialogo correntemente aperto (None = nessun dialogo).
#[derive(Resource, Default)]
pub struct DialogState {
    pub open: bool,
    pub speaker: String,
    pub lines: Vec<String>,
    pub index: usize,
    /// Scelte mostrate dopo l'ultima riga (vuoto = nessuna scelta).
    pub choices: Vec<String>,
    /// Scelta evidenziata (indice in `choices`).
    pub selected: usize,
    /// `true` quando si mostra la domanda con le scelte (dopo l'ultima riga).
    pub choosing: bool,
    /// Clip vocali di ogni riga (vuoto = nessuna voce), in parallelo a `lines`.
    pub voices: Vec<Vec<String>>,
    /// Scelta confermata alla chiusura (`None` = nessuna scelta, es. Esc).
    pub result: Option<usize>,
    /// La E che chiude il dialogo non deve riaprirlo nello stesso frame.
    pub block_interact: bool,
    /// NPC con cui si sta parlando (per il congedo se ci si allontana).
    pub speaker_entity: Option<Entity>,
    /// Il dialogo è stato letto/confermato fino in fondo (non chiuso con Esc
    /// né per allontanamento): solo allora la quest avanza.
    pub finished: bool,
    /// Le scelte mostrate sono l'offerta della IA ("Parliamo d'altro…"), non una scelta di quest.
    pub ai_offer: bool,
    /// Azioni dell'offerta finale (stesso ordine di `choices`).
    pub offer_actions: Vec<Offer>,
    /// Assortimento del venditore con cui si parla (se c'è).
    pub shop: Option<&'static str>,
    /// L'abitante non vuole parlarti (fama pessima, ADR 0045): niente offerte a fine dialogo.
    pub cold: bool,
}

/// Azione dell'offerta mostrata a fine dialogo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Offer {
    Shop,
    Chat,
    /// Passaggio in barca verso l'altra regione (Gaspare).
    Passage,
    /// Un compagno ti segue, o torna a casa (ADR 0049).
    Follow,
    Stay,
    Bye,
}

/// Chi porta in barca fra l'Isola e il Continente (ADR 0033).
pub const FERRYMAN: &str = "Gaspare";

/// Dove porta il traghettatore partendo dalla regione corrente, e come lo si chiede.
pub fn passage() -> (crate::region::Region, &'static str) {
    match crate::region::current() {
        crate::region::Region::Isola => (
            crate::region::Region::Nord,
            "Portami al Continente del Nord",
        ),
        crate::region::Region::Nord => (crate::region::Region::Isola, "Riportami a Fontevivo"),
    }
}

/// Distanza (m) oltre cui il dialogo si chiude da solo (range interazione: 5 m).
pub const LEAVE_DISTANCE: f32 = 8.0;

/// Chiude il dialogo registrando l'eventuale scelta confermata.
fn close_dialog(dialog: &mut DialogState, result: Option<usize>, finished: bool) {
    dialog.finished = finished;
    dialog.open = false;
    dialog.index = 0;
    dialog.choosing = false;
    dialog.result = result;
    dialog.block_interact = true;
    dialog.ai_offer = false;
}

/// Spawn dell'NPC (Viandante) come figlio di `parent` (la casetta), alla
/// posizione locale `local`. Il fronte (-Z) segue quello del genitore. Non è
/// `SceneNode`: il despawn ricorsivo del genitore lo elimina.
pub fn spawn_npc(
    commands: &mut Commands,
    asset_server: &AssetServer,
    parent: Entity,
    local: Vec3,
) -> Entity {
    let npc = commands
        .spawn((
            Npc {
                name: "Viandante",
                mode: NpcMode::Ready,
                shop: Some("viandante"),
                lines: &[
                    "Salve, {nome}! Benvenuto su Planet One.",
                    "Le colline qui intorno sono piene di sorprese... e di nemici.",
                    "Prova a saltare con Space mentre corri: il coyote time ti aiuta!",
                    "Se premi Esc trovi il menu. Buona fortuna!",
                ],
            },
            Interactable {
                prompt: "[E] Parla".to_string(),
                // Solo in prossimità del Viandante (porta/stufa si usano col mirino).
                range: 3.0,
                // Si parla solo guardandolo col mirino.
                aim: Some(0.5),
                use_from: None,
            },
            crate::hud::NameAnchor(1.3),
            crate::hut::Keeper::new(),
            // Collider figlio: si somma al corpo statico della casetta.
            Collider::capsule(0.35, 1.0),
            Transform::from_translation(local),
            Visibility::default(),
        ))
        .with_children(|c| crate::figure::spawn_character(c, asset_server, "viandante"))
        .id();
    commands.entity(parent).add_child(npc);
    npc
}

/// Spawn del nemico con patrol tra due waypoint.
pub fn spawn_enemy(
    commands: &mut Commands,
    asset_server: &AssetServer,
    start: Vec3,
    end: Vec3,
) -> Entity {
    let (enemy_model, enemy_id) = crate::figure::resolve_enemy_model(start);
    commands
        .spawn((
            SceneNode,
            Enemy,
            EnemyHealth::default(),
            PatrolState {
                waypoints: vec![start, end],
                current: 0,
                speed: PATROL_SPEED,
                home: None,
            },
            RigidBody::Kinematic,
            Collider::capsule(0.4, 0.8),
            LockedAxes::ROTATION_LOCKED,
            LinearVelocity::ZERO,
            CustomPositionIntegration,
            crate::figure::ModelName(enemy_model),
            crate::hud::NameAnchor(1.1),
            Transform::from_translation(start),
            Visibility::default(),
        ))
        .with_children(|c| {
            crate::figure::spawn_character_with_id(c, asset_server, enemy_model, Some(&enemy_id))
        })
        .id()
}

/// Interagibile più vicino: (distanza, entità, componente, NPC, proprietà).
type BestInteract<'a> = (
    f32,
    Entity,
    &'a Interactable,
    Option<&'a Npc>,
    Option<&'a crate::hut::PropKind>,
);

/// Gradino più alto che un nemico sale camminando (m): i gradoni di pietra e le scale.
pub const ENEMY_STEP: f32 = 0.55;

/// Distanza dal centro al suolo d'appoggio più alto sotto il corpo (centro e quattro raggi attorno,
/// come `player::update_grounded`, più uno spostato di `ahead`), entro `reach`.
pub(crate) fn ground_distance(
    spatial: &SpatialQuery,
    filter: &SpatialQueryFilter,
    footing: &dyn Fn(Entity) -> bool,
    center: Vec3,
    reach: f32,
    ahead: Vec2,
) -> Option<f32> {
    std::iter::once(Vec2::ZERO)
        .chain(crate::player::RAY_OFFSETS)
        .chain((ahead != Vec2::ZERO).then_some(ahead))
        .filter_map(|o| {
            spatial
                .cast_ray_predicate(
                    center + Vec3::new(o.x, 0.0, o.y),
                    Dir3::NEG_Y,
                    reach,
                    true,
                    filter,
                    &|e| footing(e),
                )
                .filter(|h| h.normal.y >= crate::player::MIN_GROUND_NORMAL_Y)
                .map(|h| h.distance)
        })
        .reduce(f32::min)
}

/// Un passo di cammino di un corpo cinematico (nemici): appoggiato a terra scende fino al suolo
/// nello stesso passo, come il giocatore (`FEET_BELOW_CENTER`, `SNAP_SLACK`), altrimenti cade; se
/// un ostacolo basso lo ferma, riprova sollevato di [`ENEMY_STEP`] e si appoggia sul gradino.
/// `footing` dice su cosa ci si può appoggiare. Restituisce posizione e velocità nuove.
#[allow(clippy::too_many_arguments)]
pub fn walk_step(
    ms: &MoveAndSlide,
    spatial: &SpatialQuery,
    entity: Entity,
    collider: &Collider,
    pos: Vec3,
    rot: Quat,
    velocity: Vec3,
    dt: std::time::Duration,
    footing: &dyn Fn(Entity) -> bool,
) -> (Vec3, Vec3) {
    use crate::player::{GROUND_SNAP_DISTANCE, MAX_SNAP_SPEED, SNAP_SLACK};
    let secs = dt.as_secs_f32().max(1e-4);
    // Dal centro ai piedi: dipende dalla capsula (0,85 come il giocatore, 0,8 i ladri).
    let aabb = collider.aabb(Vec3::ZERO, Quat::IDENTITY, 0.0);
    let (feet, radius) = (-aabb.min.y, aabb.max.x);
    let filter = SpatialQueryFilter::from_excluded_entities([entity]);
    let gap = ground_distance(
        spatial,
        &filter,
        footing,
        pos,
        GROUND_SNAP_DISTANCE + 0.55,
        Vec2::ZERO,
    )
    .filter(|d| *d <= GROUND_SNAP_DISTANCE.max(feet + 0.1));
    let mut v = velocity;
    match gap {
        Some(d) if v.y <= 0.0 => {
            let below = d - feet;
            v.y = if below > SNAP_SLACK {
                -(below / secs).min(MAX_SNAP_SPEED)
            } else {
                0.0
            };
        }
        _ => v.y -= crate::player::GRAVITY * secs,
    }
    let slide = |from: Vec3, vel: Vec3| {
        ms.move_and_slide(
            collider,
            from,
            rot,
            vel,
            dt,
            &MoveAndSlideConfig::default(),
            &filter,
            |_| MoveAndSlideHitResponse::Accept,
        )
    };
    let out = slide(pos, v);
    let want = Vec2::new(v.x, v.z).length() * secs;
    let got = (out.position - pos).xz().length();
    if gap.is_some() && want > 1e-4 && got < want * 0.5 {
        let lifted = pos + Vec3::Y * ENEMY_STEP;
        if spatial
            .shape_intersections(collider, lifted, rot, &filter)
            .is_empty()
        {
            let high = slide(lifted, Vec3::new(v.x, 0.0, v.z));
            let ahead = (high.position - pos).xz().length();
            if ahead > got + want * 0.3
                && let Some(d) = ground_distance(
                    spatial,
                    &filter,
                    footing,
                    high.position,
                    ENEMY_STEP + feet + 0.05,
                    // Il gradino comincia appena oltre il bordo della capsula, che lo tocca.
                    Vec2::new(v.x, v.z).normalize_or_zero() * (radius + 0.08),
                )
            {
                let mut p = high.position;
                p.y -= d - feet;
                let mut nv = high.projected_velocity;
                nv.y = 0.0;
                return (p, nv);
            }
        }
    }
    (out.position, out.projected_velocity)
}

/// Distanza orizzontale sotto cui un oggetto davanti al giocatore si usa anche senza mirarlo.
pub const CLOSE_REACH: f32 = 1.2;

/// Oggetto (o NPC) a meno di [`CLOSE_REACH`] dal giocatore, davanti a lui nella direzione della
/// camera (entro 60°) e non più in alto o in basso di un piano: lo scarto da usare al posto di
/// quello del mirino, minore quanto più l'oggetto è dritto davanti (sempre entro `radius`).
pub fn close_offset(player: Vec3, pos: Vec3, cam_forward: Vec3, radius: f32) -> Option<f32> {
    let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z);
    let to = flat(pos - player);
    if to.length() > CLOSE_REACH || (pos.y - player.y).abs() > 1.6 {
        return None;
    }
    let ahead = to
        .normalize_or_zero()
        .dot(flat(cam_forward).normalize_or_zero());
    // Proprio sotto i piedi la direzione non conta.
    let ahead = if to.length() < 0.15 { 1.0 } else { ahead };
    (ahead > 0.5).then_some((1.0 - ahead) * radius)
}

/// Sistema di interazione: trova l'`Interactable` più vicino al player entro
/// range e, se il tasto E è premuto, apre il dialogo.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn interact(
    keys: Res<ButtonInput<KeyCode>>,
    players: Query<&GlobalTransform, With<Player>>,
    interactables: Query<
        (
            Entity,
            &GlobalTransform,
            &Interactable,
            Option<&Npc>,
            Option<&crate::hut::PropKind>,
        ),
        Without<Player>,
    >,
    mut toggles: MessageWriter<crate::hut::PropToggle>,
    mut barks: ResMut<crate::quests::Barks>,
    mut dialog: ResMut<DialogState>,
    mut nearest: ResMut<NearestInteract>,
    (quest, karma): (
        Res<crate::quests::denaro_rubato::QuestState>,
        Res<crate::karma::Karma>,
    ),
    texts: Res<crate::quests::QuestTexts>,
    mut missions: ResMut<crate::quests::missions::Missions>,
    clock: Res<crate::daynight::GameClock>,
    character: Res<crate::character::Character>,
    inventory: Res<crate::inventory::Inventory>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    spatial: SpatialQuery,
    blockers: Query<(), With<crate::camera::BlocksCamera>>,
) {
    // Se un dialogo è già aperto non riaprire.
    if dialog.open {
        nearest.prompt = None;
        return;
    }
    // La E che ha appena chiuso il dialogo non deve riaprirlo.
    if dialog.block_interact {
        dialog.block_interact = false;
        return;
    }

    let Ok(player) = players.single() else {
        return;
    };
    let p = player.translation();

    // Linea di vista libera da muri (`BlocksCamera`) tra due punti.
    let clear = |from: Vec3, to: Vec3| -> bool {
        let v = to - from;
        let dist = v.length();
        let Ok(d) = Dir3::new(v) else {
            return true;
        };
        spatial
            .cast_ray_predicate(
                from,
                d,
                dist,
                true,
                &SpatialQueryFilter::default(),
                &|ent| blockers.contains(ent),
            )
            .is_none_or(|hit| hit.distance >= dist - 0.08)
    };
    // Occhi: 0,72 m sopra il centro della capsula (come la prima persona).
    let eye = p + Vec3::Y * 0.72;

    // 1) Oggetti (porta, stufa, interruttore…): solo se GUARDATI col mirino
    //    (centro schermo), entro 3 m dal giocatore e non dietro un muro.
    //    Hanno priorità su tutto finché sono guardati.
    let mut best: Option<BestInteract> = None;
    if let Ok(cam) = cameras.single() {
        let origin = cam.translation();
        let dir = cam.forward();
        // (0 = nel mirino, 1 = solo davanti da vicino; scarto): vince sempre ciò che è nel
        // mirino. Prima uno scarto «da vicino» più piccolo faceva aprire la cassa del banco
        // invece di parlare con Mirta, guardata in faccia (copione `viaggio-nord`).
        let mut best_rank = (2u8, f32::MAX);
        for (e, t, inter, npc, prop) in &interactables {
            let Some(radius) = inter.aim else {
                continue;
            };
            // L'NPC impegnato nella routine non è interagibile.
            if npc.is_some_and(|n| n.mode == NpcMode::Busy) {
                continue;
            }
            let pos = t.translation();
            if pos.distance(p) > inter.range {
                continue;
            }
            let to = pos - origin;
            let along = to.dot(*dir);
            let aimed = (along > 0.0).then(|| (pos - (origin + *dir * along)).length());
            // Da vicino il mirino passa sopra l'oggetto (baule ai piedi, NPC addosso): conta
            // anche essergli davanti (segnalazione 2026-11-27_12-33-44).
            let close = close_offset(p, pos, *dir, radius);
            let rank = match (aimed.filter(|o| *o <= radius), close) {
                (Some(a), _) => (0u8, a),
                (None, Some(c)) => (1u8, c),
                (None, None) => continue,
            };
            let off = rank.1;
            if rank >= best_rank {
                continue;
            }
            // Visibilità: niente uso attraverso i muri.
            let visible = if let Some(local_n) = inter.use_from {
                // Oggetto a parete: giocatore dal lato giusto e linea libera verso il punto
                // davanti al collider (i muri spessi 20 cm inglobano il pulsante).
                let n = (t.compute_transform().rotation * local_n).normalize_or_zero();
                (eye - pos).dot(n) > 0.0 && clear(eye, pos + n * 0.3)
            } else if npc.is_some() {
                // NPC: basta vederne testa, petto o piedi (anche da una finestra).
                [0.4, 1.0, 1.5]
                    .iter()
                    .any(|h| clear(eye, pos + Vec3::Y * (*h - 0.85)))
            } else {
                clear(origin, pos) && clear(eye, pos)
            };
            if !visible {
                continue;
            }
            best_rank = rank;
            best = Some((off, e, inter, npc, prop));
        }
    }

    // Aggiorna il prompt mostrato dalla UI per l'interagibile piu' vicino.
    // Clonato solo quando cambia (prima a ogni frame, ADR 0056).
    let prompt = best.as_ref().map(|b| b.2.prompt.as_str());
    if nearest.prompt.as_deref() != prompt {
        nearest.prompt = prompt.map(str::to_string);
    }
    // (log debug rimosso)

    // Porta e stufa: E commuta lo stato (gestito da `hut::handle_prop_toggle`).
    if let Some((_, entity, _, None, Some(_))) = best
        && keys.just_pressed(KeyCode::KeyE)
    {
        toggles.write(crate::hut::PropToggle(entity));
        return;
    }
    // L'NPC addormentato non parla: solo un "Zzz…" sopra la testa.
    if let Some((_, entity, _, Some(npc), _)) = best
        && npc.mode == NpcMode::Asleep
        && keys.just_pressed(KeyCode::KeyE)
    {
        barks.say(entity, npc.name, "Zzz…".to_string());
        return;
    }
    // Detto il nome sulla spiaggia, Gaspare risponde da sé (ADR 0059): il dialogo si apre senza E.
    // Il saluto vale solo mentre la tappa del nome di «Il Nome sulla Sabbia» è quella in corso.
    if crate::awakening::greeting_pending() && missions.step_of("mp01") != Some(3) {
        crate::awakening::greeting_done();
    }
    let greeted = crate::awakening::greeting_pending()
        .then(|| {
            interactables.iter().find(|(_, t, _, n, _)| {
                n.is_some_and(|n| n.name == "Gaspare") && t.translation().distance(p) < 10.0
            })
        })
        .flatten()
        .map(|(e, _, i, n, prop)| (0.0, e, i, n, prop));
    let talk = greeted.or(best.filter(|_| keys.just_pressed(KeyCode::KeyE)));
    if let Some((_, entity, _, Some(npc), _)) = talk {
        dialog.open = true;
        dialog.speaker = npc.name.to_string();
        // Battute e scelte dalla quest (file dialoghi.txt), altrimenti default dell'NPC.
        // Solo il Viandante parla di quest; gli altri abitanti usano il loro saluto.
        // Una tappa di missione che chiede di parlare con lui ha la precedenza (il Viandante
        // solo quando «Denaro Rubato» non ha niente in sospeso da dirgli).
        let mut facts = crate::quests::missions::Facts {
            cast: None,
            pos: p,
            hour: clock.hour,
            quest_accepted: quest.accepted,
            quest_done: quest.stage == crate::quests::denaro_rubato::QuestStage::Completed,
            items: inventory.slots.iter().map(|s| (s.kind, s.qty)).collect(),
            enemies: Vec::new(),
            weather: None,
            sides_done: 0,
            counters: Vec::new(),
            unlocked: crate::karma::story_flags(&karma, &quest),
            stats: Some(character.stats),
            age: Some(character.age.key()),
            day: clock.date.day_key(),
        };
        let busy_keeper = npc.name == "Viandante" && quest.accepted && !facts.quest_done;
        let mission = if busy_keeper {
            None
        } else {
            missions.dialog_for(npc.name, &mut facts, &character.name)
        };
        if greeted.is_some() {
            // Il saluto aspetta che la tappa del nome sia pronta (i contatori arrivano al frame
            // dopo): niente battute di repertorio al posto della risposta di Gaspare.
            if mission.is_none() {
                dialog.open = false;
                return;
            }
            crate::awakening::greeting_done();
        }
        let (lines, choices, voices) = if let Some((lines, choices)) = mission {
            (lines, choices, missions.voices(npc.name))
        } else if npc.name == "Viandante" {
            crate::quests::npc_dialog(&quest, &texts, &character.name)
        } else {
            (Vec::new(), Vec::new(), Vec::new())
        };
        if lines.is_empty() {
            // Il saluto chiama il protagonista per nome (ADR 0059).
            let who = character.address();
            dialog.lines = npc
                .lines
                .iter()
                .map(|s| s.replace("{nome}", &who))
                .collect();
            dialog.voices = if npc.name == "Viandante" {
                vec![Vec::new(); dialog.lines.len()]
            } else {
                // Prima la voce della battuta (`battute.txt`), poi i saluti generati per l'abitante.
                let greetings = crate::voice::greeting_clips(npc.name, dialog.lines.len());
                crate::voice::dialog_clips(npc.name, &dialog.lines)
                    .into_iter()
                    .zip(greetings)
                    .map(|(own, greeting)| if own.is_empty() { greeting } else { own })
                    .collect()
            };
        } else {
            dialog.lines = lines;
            dialog.voices = voices;
        }
        dialog.index = 0;
        dialog.choices = choices;
        dialog.selected = 0;
        dialog.choosing = false;
        dialog.result = None;
        dialog.finished = false;
        dialog.ai_offer = false;
        dialog.shop = npc.shop.filter(|k| crate::shop::open_for(k));
        dialog.speaker_entity = Some(entity);
        info!("dialogo aperto con {}", npc.name);
    }
}

/// Avanza il dialogo con E o Invio; chiude con Esc.
///
/// Se il dialogo ha delle scelte, dopo l'ultima riga si entra in modalità
/// `choosing`: Su/Giù (o W/S) cambiano la scelta evidenziata, E/Invio la
/// confermano. Esc chiude senza scelta (equivale a rifiutare).
#[allow(clippy::too_many_arguments)]
pub fn advance_dialog(
    keys: Res<ButtonInput<KeyCode>>,
    mut travel: ResMut<crate::save::TravelRequest>,
    missions: Res<crate::quests::missions::Missions>,
    character: Res<crate::character::Character>,
    mut dialog: ResMut<DialogState>,
    ai: Res<crate::ai::AiState>,
    settings: Res<crate::audio::AudioSettings>,
    mut chat: ResMut<crate::ai::AiChat>,
    mut shop: ResMut<crate::shop::ShopState>,
    mut next: ResMut<NextState<crate::AppState>>,
    mut voice: ResMut<crate::voice::VoiceQueue>,
    time: Res<Time>,
    karma: Res<crate::karma::Karma>,
    mut companion: ResMut<crate::companions::CompanionState>,
    following: Query<(), With<crate::companions::Companion>>,
) {
    if !dialog.open {
        return;
    }

    if keys.just_pressed(KeyCode::Escape) {
        close_dialog(&mut dialog, None, false);
        return;
    }

    let confirm = keys.just_pressed(KeyCode::KeyE) || keys.just_pressed(KeyCode::Enter);

    if dialog.choosing {
        let n = dialog.choices.len();
        if n > 0 {
            if keys.just_pressed(KeyCode::ArrowUp) || keys.just_pressed(KeyCode::KeyW) {
                dialog.selected = (dialog.selected + n - 1) % n;
            }
            if keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::KeyS) {
                dialog.selected = (dialog.selected + 1) % n;
            }
        }
        if confirm {
            let choice = dialog.selected;
            if dialog.ai_offer {
                // Offerta finale (non una scelta di quest): il dialogo scritto si chiude
                // normalmente (la quest avanza), poi eventualmente si apre negozio o chat.
                let name = dialog.speaker.clone();
                let speaker = dialog.speaker_entity;
                let action = dialog.offer_actions.get(choice).copied();
                let key = dialog.shop;
                close_dialog(&mut dialog, None, true);
                if action == Some(Offer::Bye) {
                    let salt = (time.elapsed_secs() * 1000.0) as u32;
                    voice.play_from(
                        vec![crate::voice::farewell_clip(&name, salt)],
                        crate::voice::VoiceKind::Bark,
                        speaker,
                    );
                }
                match (action, key) {
                    (Some(Offer::Shop), Some(k)) => {
                        shop.begin(&name, k);
                        next.set(crate::AppState::Shop);
                    }
                    (Some(Offer::Chat), _) => {
                        chat.begin(&name);
                        next.set(crate::AppState::Chat);
                    }
                    (Some(Offer::Passage), _) => {
                        info!("[VIAGGIO] passaggio in barca con {name}");
                        travel.0 = Some(passage().0);
                    }
                    (Some(Offer::Follow), _) => {
                        companion.request = speaker.map(|e| (e, true));
                    }
                    (Some(Offer::Stay), _) => {
                        companion.request = speaker.map(|e| (e, false));
                    }
                    _ => {}
                }
                return;
            }
            info!("[DIALOG] scelta confermata: {}", choice);
            close_dialog(&mut dialog, Some(choice), true);
        }
        return;
    }

    if confirm {
        dialog.index += 1;
        if dialog.index >= dialog.lines.len() {
            // Durante il risveglio un dialogo di missione finisce e basta: niente «Arrivederci»
            // prima della casella del nome (ADR 0059).
            let awakening = missions.in_dialog() && character.awakening < crate::character::AWAKE;
            if dialog.choices.is_empty() && (dialog.cold || awakening) {
                close_dialog(&mut dialog, None, true);
            } else if dialog.choices.is_empty() {
                // Dialogo scritto finito, nessuna scelta di quest in sospeso: si offre di comprare
                // (se è un venditore) e/o di chiacchierare (se la IA locale è attiva e pronta).
                let mut actions = Vec::new();
                if dialog.shop.is_some() {
                    actions.push(Offer::Shop);
                }
                // Il passaggio c'è quando la via del nord è aperta (ultima missione del
                // Prologo); dal continente si torna sempre. Nelle prove le missioni sono ferme.
                if dialog.speaker == FERRYMAN
                    && (!missions.enabled
                        || missions.unlocked("continente")
                        || crate::region::current() != crate::region::Region::Isola)
                {
                    actions.push(Offer::Passage);
                }
                // Un amico può venire con te (ADR 0049).
                let follows = dialog.speaker_entity.is_some_and(|e| following.contains(e));
                if follows {
                    actions.push(Offer::Stay);
                } else if crate::companions::eligible(
                    &dialog.speaker,
                    &missions,
                    &karma,
                    &companion,
                ) {
                    actions.push(Offer::Follow);
                }
                if settings.ai_enabled && ai.status == crate::ai::AiStatus::Ready {
                    actions.push(Offer::Chat);
                }
                if actions.is_empty() {
                    close_dialog(&mut dialog, None, true);
                } else {
                    actions.push(Offer::Bye);
                    dialog.index = dialog.lines.len().saturating_sub(1);
                    dialog.choices = actions
                        .iter()
                        .map(|a| {
                            match a {
                                Offer::Shop => "Vorrei comprare qualcosa",
                                Offer::Chat => "Parliamo d'altro…",
                                Offer::Passage => passage().1,
                                Offer::Follow => "Vieni con me",
                                Offer::Stay => "Torna pure a casa",
                                Offer::Bye => "Arrivederci",
                            }
                            .to_string()
                        })
                        .collect();
                    dialog.offer_actions = actions;
                    dialog.ai_offer = true;
                    dialog.choosing = true;
                    dialog.selected = 0;
                }
            } else {
                // Resta sull'ultima riga e mostra le scelte.
                dialog.index = dialog.lines.len().saturating_sub(1);
                dialog.choosing = true;
                dialog.selected = 0;
            }
        }
    }
}

/// Se ci si allontana oltre [`LEAVE_DISTANCE`] dall'NPC durante il dialogo, lo
/// chiude come uscendo (nessuna scelta, quest invariata) e l'NPC saluta.
pub fn dialog_walk_away(
    mut dialog: ResMut<DialogState>,
    mut barks: ResMut<crate::quests::Barks>,
    mut voice: ResMut<crate::voice::VoiceQueue>,
    texts: Res<crate::quests::QuestTexts>,
    players: Query<&GlobalTransform, With<Player>>,
    npcs: Query<(&GlobalTransform, &Npc)>,
) {
    if !dialog.open {
        return;
    }
    let (Ok(player), Some(entity)) = (players.single(), dialog.speaker_entity) else {
        return;
    };
    let Ok((npc_t, npc)) = npcs.get(entity) else {
        return;
    };
    if player.translation().distance(npc_t.translation()) > LEAVE_DISTANCE {
        close_dialog(&mut dialog, None, false);
        dialog.block_interact = false;
        barks.say(entity, npc.name, texts.denaro_rubato.text("saluto", &[]));
        if let Some(c) = texts.denaro_rubato.voice("saluto.1") {
            voice.play_from(
                vec![c.to_string()],
                crate::voice::VoiceKind::Bark,
                Some(entity),
            );
        }
        info!("[DIALOG] giocatore allontanato: dialogo chiuso");
    }
}

/// Patrol del nemico: si muove verso il waypoint corrente con MoveAndSlide.
/// I nemici si muovono in FixedUpdate come il giocatore: la loro posizione disegnata è interpolata
/// fra un passo di fisica e l'altro, per qualunque nemico compaia (ladro, banditi, predoni).
pub fn smooth_enemies(mut commands: Commands, added: Query<Entity, Added<Enemy>>) {
    for e in &added {
        commands.entity(e).insert(TransformInterpolation);
    }
}

/// Gira in FixedUpdate come il player.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn enemy_patrol(
    mut commands: Commands,
    move_and_slide: MoveAndSlide,
    spatial: SpatialQuery,
    time: Res<Time>,
    field: Option<Res<crate::terrain::TerrainField>>,
    players: Query<&GlobalTransform, (With<Player>, Without<Enemy>)>,
    cameras: Query<&GlobalTransform, (With<Camera3d>, Without<Enemy>)>,
    mut enemies: Query<
        (
            Entity,
            &mut Transform,
            &mut LinearVelocity,
            &Collider,
            &mut PatrolState,
            &EnemyMind,
            Option<&mut Stuck>,
        ),
        With<Enemy>,
    >,
    bodies: Query<&RigidBody>,
) {
    let me = players.single().ok().map(|p| p.translation());
    let eye = cameras
        .single()
        .ok()
        .map(|c| (c.translation(), *c.forward()));
    let dt = time.delta_secs();
    for (entity, mut transform, mut velocity, collider, mut patrol, mind, stuck) in &mut enemies {
        let Some(mut stuck) = stuck else {
            commands.entity(entity).insert(Stuck::default());
            continue;
        };
        let (target, speed) = match (mind.chase, me) {
            (true, Some(p)) => {
                let flat = Vec3::new(
                    p.x - transform.translation.x,
                    0.0,
                    p.z - transform.translation.z,
                );
                if flat.length() < MELEE_STOP {
                    // Davanti al giocatore: resta fermo a colpire, guardandolo.
                    velocity.x = 0.0;
                    velocity.z = 0.0;
                    if let Ok(d) = Dir3::new(flat) {
                        transform.rotation = transform.rotation.slerp(
                            Quat::from_rotation_y((-d.x).atan2(-d.z)),
                            (10.0 * time.delta_secs()).clamp(0.0, 1.0),
                        );
                    }
                    continue;
                }
                (Vec3::new(p.x, transform.translation.y, p.z), CHASE_SPEED)
            }
            _ => (patrol.target(), patrol.speed),
        };
        let to_target = target - transform.translation;
        let horizontal = Vec3::new(to_target.x, 0.0, to_target.z);

        // Se siamo vicini al waypoint, passa al successivo.
        if !mind.chase && horizontal.length() < 0.5 {
            patrol.current = (patrol.current + 1) % patrol.waypoints.len();
            velocity.0 = Vec3::ZERO;
            continue;
        }

        // Velocità verso il waypoint + gravità per restare sul terreno. Durante un aggiramento la
        // direzione piega di lato (ADR 0059).
        let straight = horizontal.normalize();
        let dir = if stuck.detour > 0.0 {
            stuck.detour -= dt;
            Quat::from_rotation_y(stuck.side * DETOUR_ANGLE) * straight
        } else {
            straight
        };
        velocity.x = dir.x * speed;
        velocity.z = dir.z * speed;
        let before = transform.translation;
        // Snap a terra come il giocatore e gradini fino a `ENEMY_STEP` (segnalazione
        // 2026-11-27_12-40-17: i banditi restavano sotto i gradoni).
        let footing = |e: Entity| bodies.get(e).ok().is_none_or(|b| b.is_static());
        let (pos, vel) = walk_step(
            &move_and_slide,
            &spatial,
            entity,
            collider,
            transform.translation,
            transform.rotation,
            velocity.0,
            time.delta(),
            &footing,
        );
        transform.translation = pos;
        velocity.0 = vel;

        // Fermo contro un ostacolo: prima prova ad aggirarlo, un lato e poi l'altro; se non basta,
        // e il giocatore non lo vede, passa oltre (appoggiato a terra).
        let moved = (transform.translation - before).xz().length();
        match stuck.step(moved, speed * dt, dt) {
            Unstick::Detour => {
                info!(
                    "[NEMICO] bloccato: aggira l'ostacolo ({:.1} {:.1})",
                    transform.translation.x, transform.translation.z
                );
            }
            Unstick::Hop if !mind.chase => {
                // Di pattuglia il percorso passa per un ostacolo: si accorcia fin qui e si torna
                // indietro, invece di saltarlo avanti e indietro. Il primo punto resta (dice da
                // quale campo viene il nemico, `places::is_camp_patrol`): al suo posto vale `home`.
                let here = transform.translation;
                if patrol.current == 0 {
                    patrol.home = Some(here);
                } else {
                    let i = patrol.current;
                    patrol.waypoints[i] = here;
                }
                info!(
                    "[NEMICO] percorso bloccato: si accorcia a ({:.1} {:.1})",
                    here.x, here.z
                );
                patrol.current = (patrol.current + 1) % patrol.waypoints.len();
                *stuck = Stuck::default();
            }
            Unstick::Hop => {
                let unseen = eye.is_none_or(|(at, fwd)| {
                    let to = transform.translation - at;
                    let ahead = to.normalize_or_zero().dot(fwd) > 0.45 && to.length() < 60.0;
                    let in_sight = ahead
                        && Dir3::new(to).is_ok_and(|d| {
                            spatial
                                .cast_ray(
                                    at,
                                    d,
                                    to.length() - 0.6,
                                    true,
                                    &SpatialQueryFilter::from_excluded_entities([entity]),
                                )
                                .is_none()
                        });
                    !in_sight
                });
                if unseen
                    && let Some(field) = field.as_ref()
                    && let Some(spot) = hop_spot(transform.translation, straight, |p| {
                        let ground = field.height_at(p.x, p.z);
                        let lifted = Vec3::new(
                            p.x,
                            ground + (before.y - field.height_at(before.x, before.z)).max(0.9),
                            p.z,
                        );
                        spatial
                            .shape_intersections(
                                collider,
                                lifted,
                                transform.rotation,
                                &SpatialQueryFilter::from_excluded_entities([entity]),
                            )
                            .is_empty()
                            .then_some(lifted)
                    })
                {
                    info!(
                        "[NEMICO] bloccato e non visto: passa oltre ({:.1} {:.1})",
                        spot.x, spot.z
                    );
                    transform.translation = spot;
                    velocity.0 = Vec3::ZERO;
                    *stuck = Stuck::default();
                }
            }
            Unstick::None => {}
        }

        // Il fronte (-Z) guarda nella direzione di marcia.
        let target = Quat::from_rotation_y((-dir.x).atan2(-dir.z));
        let alpha = (10.0 * time.delta_secs()).clamp(0.0, 1.0);
        transform.rotation = transform.rotation.slerp(target, alpha);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Il baule a 0,7 m in cima alla torre (segnalazione 2026-11-27_12-33-44): la camera guarda
    /// in avanti e un poco in basso, il mirino gli passa sopra, ma il baule davanti vale.
    #[test]
    fn a_chest_right_in_front_is_usable_without_aiming() {
        let player = Vec3::new(0.0, 0.9, 0.0);
        let chest = Vec3::new(0.0, 0.4, -0.7);
        let forward = Vec3::new(0.0, -0.2, -1.0).normalize();
        let off = close_offset(player, chest, forward, 0.45).expect("davanti");
        assert!(off < 0.05, "{off}");
        // Di lato a 45° vale ancora, alle spalle no, oltre 1,2 m no, un piano sotto no.
        let side = Vec3::new(0.5, 0.4, -0.5);
        assert!(close_offset(player, side, forward, 0.45).is_some_and(|o| o < 0.45));
        assert!(close_offset(player, Vec3::new(0.0, 0.4, 0.7), forward, 0.45).is_none());
        assert!(close_offset(player, Vec3::new(0.0, 0.4, -1.5), forward, 0.45).is_none());
        assert!(close_offset(player, Vec3::new(0.0, -2.5, -0.5), forward, 0.45).is_none());
    }

    #[test]
    fn a_stuck_enemy_detours_both_ways_then_hops() {
        let mut s = Stuck::default();
        let dt = 0.1;
        // Cammina bene: niente da fare.
        for _ in 0..30 {
            assert_eq!(s.step(0.4, 0.43, dt), Unstick::None);
        }
        // Fermo contro un muro: dopo un secondo aggira, prima a sinistra poi a destra.
        let mut seen = Vec::new();
        for _ in 0..200 {
            match s.step(0.0, 0.43, dt) {
                Unstick::None => {}
                u => seen.push((u, s.side)),
            }
            s.detour = (s.detour - dt).max(0.0);
            if seen.len() == 4 {
                break;
            }
        }
        assert_eq!(seen[0], (Unstick::Detour, 1.0));
        assert_eq!(seen[1], (Unstick::Detour, -1.0));
        assert_eq!(seen[2], (Unstick::Detour, 1.0));
        assert_eq!(seen[3].0, Unstick::Hop);
    }

    #[test]
    fn walking_well_sideways_does_not_reset_the_tries() {
        let mut s = Stuck::default();
        let dt = 0.1;
        let mut hops = 0;
        for _ in 0..400 {
            // Durante l'aggiramento cammina bene; in linea retta resta fermo contro il muro.
            let moved = if s.detour > 0.0 { 0.43 } else { 0.0 };
            if s.step(moved, 0.43, dt) == Unstick::Hop {
                hops += 1;
                break;
            }
            s.detour = (s.detour - dt).max(0.0);
        }
        assert_eq!(hops, 1, "deve arrivare a passare oltre");
        // Dopo qualche secondo di cammino libero si ricomincia da capo.
        let mut s = Stuck {
            tries: DETOURS_BEFORE_HOP,
            ..Default::default()
        };
        for _ in 0..50 {
            s.step(0.43, 0.43, dt);
        }
        assert_eq!(s.tries, 0);
    }

    #[test]
    fn the_hop_lands_on_the_first_free_spot() {
        let wall = |p: Vec3| (p.z < -3.0).then_some(p);
        let at = hop_spot(Vec3::ZERO, Vec3::NEG_Z, wall).unwrap();
        assert!((at.z + 3.5).abs() < 1e-5);
        assert!(hop_spot(Vec3::ZERO, Vec3::NEG_Z, |_| None).is_none());
    }
}
