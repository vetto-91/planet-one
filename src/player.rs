//! Player cinematico (Fase 2.3): character controller Avian + ground detection robusta.
//!
//! Perché questa versione?
//! Su pendenze ripide un singolo raycast centrale perde il contatto per qualche
//! frame durante la corsa: il salto veniva ignorato. Ora il ground-check usa
//! 5 raycast (centro + 4 offset) e il contatto fisico di `MoveAndSlide` viene
//! tracciato come "hit recente": il salto resta valido per 0.25 s (coyote)
//! dopo l'ultimo contatto, anche se il ray non colpisce più.
//!
//! Flusso (tutto in FixedUpdate):
//! - `update_grounded`: 5 raycast verso il basso, aggiorna GroundedState.
//! - `movement`: input orizzontale, gravità, salto con coyote/hit-recente.
//! - `run_move_and_slide`: sweep fisico + registrazione hit col terreno.
//! - `facing`: rotazione mesh.

use crate::combat::CombatState;
use crate::scene::{Ground, SceneNode};
use crate::skills::{self, Skill};
use one_engine::physics::prelude::*;
use one_engine::prelude::*;

/// Marker del corpo del giocatore.
#[derive(Component)]
pub struct Player;

/// Superficie su cui non ci si appoggia: si urta ma si scivola giù (tende delle bancarelle).
#[derive(Component)]
pub struct Slippery;

/// Marker del gruppo visivo (figlio): ruota verso la direzione di moto.
#[derive(Component)]
pub struct PlayerVisual;

/// Vita del player (usata da HUD e combattimento).
#[derive(Component)]
pub struct PlayerHealth {
    pub current: f32,
    pub max: f32,
}

impl Default for PlayerHealth {
    fn default() -> Self {
        Self {
            current: 100.0,
            max: 100.0,
        }
    }
}

/// Buffer del tasto salto: il salto si attiva anche se Space viene premuto
/// pochi frame prima di essere grounded (utile in atterraggio/corsa su pendii).
#[derive(Component, Default)]
pub struct JumpBuffer {
    pub time_left: f32,
}

/// Stato del ground con coyote time e cronologia degli hit fisici.
///
/// - `grounded_now`: almeno un raycast ha colpito il terreno in questo step.
/// - `ground_dist`: distanza del hit più vicino (f32::INFINITY se nessuno).
/// - `coyote_left`: tempo residuo in cui il salto è permesso dopo l'ultimo
///   contatto (coyote time).
/// - `last_ground_hit`: tempo residuo in cui l'ultimo hit di MoveAndSlide
///   col terreno (normale verso l'alto) resta "recente" e abilita il salto.
#[derive(Component)]
pub struct GroundedState {
    pub grounded_now: bool,
    pub ground_dist: f32,
    pub coyote_left: f32,
    pub last_ground_hit: f32,
    /// In acqua profonda: si nuota (posa distesa in `facing`).
    pub swimming: bool,
    /// Verso orizzontale in cui un telo scivoloso ([`Slippery`]) spinge giù (zero se non lo si tocca).
    pub slide: Vec3,
    /// Salto in corso, finché si sale: solo allora la velocità verso l'alto resta. Senza salto,
    /// quella che viene dallo scivolare su un pendio, un sasso o un gradino si annulla.
    pub jumping: bool,
    /// Al passo prima il corpo era appoggiato (si segue un gradino in discesa).
    pub snapped_last: bool,
    /// Quanto può scendere il corpo prima di poggiare (forma intera, vedi [`support_drop`]).
    pub support: Option<f32>,
}

impl Default for GroundedState {
    fn default() -> Self {
        Self {
            grounded_now: false,
            ground_dist: f32::INFINITY,
            coyote_left: 0.0,
            last_ground_hit: 0.0,
            swimming: false,
            slide: Vec3::ZERO,
            jumping: false,
            snapped_last: false,
            support: None,
        }
    }
}

/// Spazio premuto e non ancora usato da un passo fisico. `just_pressed` vale un solo fotogramma:
/// letto in `FixedUpdate`, che sopra i 64 FPS in molti fotogrammi non gira, la pressione andava
/// persa e il salto «spesso non funzionava» (segnalazione 2026-11-28_19-31-48).
#[derive(Resource, Default)]
pub struct JumpRequest(pub bool);

/// Sistema (PreUpdate, dopo l'input): prenota il salto per il prossimo passo fisico.
pub fn record_jump(keys: Res<ButtonInput<KeyCode>>, mut request: ResMut<JumpRequest>) {
    if keys.just_pressed(KeyCode::Space) {
        request.0 = true;
    }
}

static SWIMMING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Il giocatore nuota (acqua profonda): niente armi, incantesimi, scatto né posizioni.
pub fn swimming() -> bool {
    SWIMMING.load(std::sync::atomic::Ordering::Relaxed)
}

/// Distanza (m) dei piedi dal suolo entro cui si salta sempre, anche mentre una salita spinge in su.
const JUMP_GROUND_GAP: f32 = 0.25;

/// Velocità di camminata (m/s).
const WALK_SPEED: f32 = 5.0;
/// Moltiplicatore di velocità in corsa (Shift).
const SPRINT_FACTOR: f32 = 1.55;
/// Impulso verticale del salto (m/s).
const JUMP_SPEED: f32 = 7.5;
/// Scatto: quanto più veloce della camminata, per quanto, e quanto vigore costa.
const DASH_FACTOR: f32 = 4.2;
const DASH_SECS: f32 = 0.28;
const DASH_VIGOR: f32 = 20.0;

/// Scatto in corso (secondi rimasti).
#[derive(Resource, Default)]
pub struct Dash {
    pub left: f32,
}

/// Tasto dello scatto: Alt sinistro (X ora fa sdraiare, ADR 0066).
pub const DASH_KEY: KeyCode = KeyCode::AltLeft;

/// Sistema: Alt fa scattare in avanti chi ha il talento, se ha vigore (in piedi e fuori dall'acqua).
pub fn trigger_dash(
    keys: Res<ButtonInput<KeyCode>>,
    dialog: Res<crate::entities::DialogState>,
    vitals: Res<crate::vitals::Vitals>,
    debug: Res<crate::debug_place::DebugPlace>,
    mut dash: ResMut<Dash>,
) {
    if !keys.just_pressed(DASH_KEY)
        || dialog.open
        || debug.on
        || swimming()
        || crate::stance::current() != crate::stance::Stance::Standing
        || dash.left > 0.0
        || !crate::skills::active_talent(crate::skills::Skill::Athletics)
        || vitals.vigor < DASH_VIGOR
    {
        return;
    }
    dash.left = DASH_SECS;
    crate::vitals::spend(DASH_VIGOR);
    info!("[GIOCATORE] scatto");
}
/// Accelerazione di gravità (m/s²), manuale perché il corpo è kinematico.
pub(crate) const GRAVITY: f32 = 20.0;
/// Quanto si va più veloci in noclip.
const NOCLIP_FACTOR: f32 = 2.0;

// --- Ground detection ---
/// Distanza massima del raycast di rilevamento (m): permette di rilevare il
/// terreno anche quando il pg "galleggia" di poco su pendenze ripide.
const GROUND_DETECT_DISTANCE: f32 = 1.50;
/// Distanza entro cui il terreno viene "snapputo" (gravità azzerata): più
/// corta del detect, così in caduta libera a >0.95 m non si ferma in aria.
pub(crate) const GROUND_SNAP_DISTANCE: f32 = 0.95;
/// Dal centro del corpo ai piedi (metà capsula 0,5 + raggio 0,35).
pub(crate) const FEET_BELOW_CENTER: f32 = 0.85;
/// Spazio sotto i piedi tollerato senza tirare giù il corpo (m).
pub(crate) const SNAP_SLACK: f32 = 0.02;
/// Velocità massima con cui lo snap porta il corpo a terra (m/s): oltre è una caduta.
pub(crate) const MAX_SNAP_SPEED: f32 = 8.0;
/// Normale minima (y) per considerare una superficie "suolo".
pub(crate) const MIN_GROUND_NORMAL_Y: f32 = 0.5;
/// Offset laterali dei 4 raycast aggiuntivi (m), entro il raggio capsula (0.35).
pub(crate) const RAY_OFFSETS: [Vec2; 4] = [
    Vec2::new(0.25, 0.0),
    Vec2::new(-0.25, 0.0),
    Vec2::new(0.0, 0.25),
    Vec2::new(0.0, -0.25),
];
/// Velocità (m/s) con cui un telo scivoloso spinge verso il bordo.
const SLIDE_SPEED: f32 = 3.0;
/// Coyote time (s): il salto resta valido questo tempo dopo l'ultimo contatto.
const COYOTE_TIME: f32 = 0.25;
/// Durata (s) per cui un hit fisico di MoveAndSlide resta "recente".
const GROUND_HIT_RECENT: f32 = 0.20;
/// Soglia di velocità verticale sopra cui il salto è bloccato (anti double-jump).
const MAX_RISE_FOR_JUMP: f32 = 1.0;
/// Durata del buffer di salto (s): se premi Space entro questo tempo prima
/// di essere grounded, il salto parte appena tocchi terra.
const JUMP_BUFFER_TIME: f32 = 0.15;

/// Spawn del giocatore: corpo kinematico + mesh visivo figlio.
pub fn spawn(commands: &mut Commands, asset_server: &AssetServer) {
    // Il corpo nuovo è in piedi, con la capsula intera.
    crate::stance::reset();
    commands
        .spawn((
            SceneNode,
            Player,
            RigidBody::Kinematic,
            Collider::capsule(0.35, 1.0),
            LockedAxes::ROTATION_LOCKED,
            LinearVelocity::ZERO,
            CustomPositionIntegration,
            // Il corpo si muove a passo fisso (FixedUpdate, 64 Hz): fra un passo e l'altro la
            // posizione disegnata è interpolata, altrimenti a schermo avanza a scatti (0, 1 o 2
            // passi per fotogramma) e la camera che lo segue trema.
            TransformInterpolation,
            GroundedState::default(),
            JumpBuffer::default(),
            PlayerHealth::default(),
            CombatState::default(),
            Visibility::default(),
            Transform::from_xyz(0.0, 1.0, 0.0),
        ))
        .with_children(|body| {
            // Anche la rotazione del corpo visivo (`facing`, in FixedUpdate) va interpolata.
            let default_model = crate::character::Sex::default().model();
            body.spawn((
                PlayerVisual,
                crate::figure::ModelName(default_model),
                Transform::default(),
                Visibility::default(),
                TransformInterpolation,
            ))
            .with_children(|visual| {
                crate::figure::spawn_character(visual, asset_server, default_model);
            });
        });
}

/// Ground-check multi-ray: 5 raycast verso il basso (centro + 4 offset XZ).
///
/// `grounded_now` è true se almeno un ray colpisce una superficie d'appoggio ([`is_footing`]) con
/// normale verticale >= MIN_GROUND_NORMAL_Y entro GROUND_DETECT_DISTANCE.
/// `ground_dist` è la distanza del hit più vicino. Gira in FixedUpdate.
#[allow(clippy::too_many_arguments)]
pub fn update_grounded(
    spatial_query: SpatialQuery,
    grounds: Query<Entity, With<Ground>>,
    bodies: Query<&RigidBody>,
    slippery: Query<(), With<Slippery>>,
    mut players: Query<(Entity, &Transform, &Collider, &mut GroundedState), With<Player>>,
    time: Res<Time>,
    field: Option<Res<crate::terrain::TerrainField>>,
    terrains: Query<Entity, With<crate::terrain::TerrainMesh>>,
) {
    for (entity, transform, collider, mut state) in &mut players {
        let center = transform.translation;
        let filter = solid_filter(entity, center, field.as_deref(), &terrains);
        state.support = support_drop(
            &spatial_query,
            collider,
            center,
            &filter,
            &|e| !slippery.contains(e) && is_footing(e, &grounds, &bodies),
            STEP_DOWN_SNAP - FEET_BELOW_CENTER,
        );

        // Raccoglie il hit più vicino tra centro e 4 offset laterali.
        let mut best: Option<RayHitData> = None;
        // Centro e quattro offset, senza allocare a ogni tick (ADR 0056).
        let origins = std::iter::once(center).chain(
            RAY_OFFSETS
                .iter()
                .map(|off| center + Vec3::new(off.x, 0.0, off.y)),
        );

        for origin in origins {
            if let Some(hit) = spatial_query.cast_ray_predicate(
                origin,
                Dir3::NEG_Y,
                GROUND_DETECT_DISTANCE,
                true,
                &filter,
                &|hit_entity| {
                    !slippery.contains(hit_entity) && is_footing(hit_entity, &grounds, &bodies)
                },
            ) && hit.normal.y >= MIN_GROUND_NORMAL_Y
                && best.as_ref().is_none_or(|b| hit.distance < b.distance)
            {
                best = Some(hit);
            }
        }

        if let Some(hit) = best {
            state.grounded_now = true;
            state.ground_dist = hit.distance;
            state.coyote_left = COYOTE_TIME;
        } else {
            state.grounded_now = false;
            state.ground_dist = f32::INFINITY;
            state.coyote_left = (state.coyote_left - time.delta_secs()).max(0.0);
        }
    }
}

/// Calcola la velocità desiderata (input + gravità + salto) in FixedUpdate.
///
/// - Orizzontale: dall'input WASD relativo alla camera.
/// - Verticale: gravità; azzerata solo se il terreno è entro GROUND_SNAP_DISTANCE
///   (così in caduta libera non si ferma a mezz'aria).
/// - Salto: valido se grounded_now OPPURE coyote_left > 0 OPPURE un hit fisico
///   recente (last_ground_hit > 0), e non in forte ascesa (anti double-jump).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn movement(
    keys: Res<ButtonInput<KeyCode>>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    mut players: Query<
        (
            &mut LinearVelocity,
            &mut GroundedState,
            &mut JumpBuffer,
            &Transform,
        ),
        With<Player>,
    >,
    time: Res<Time>,
    cheats: Res<crate::shell::Cheats>,
    load: Res<crate::character::Load>,
    field: Option<Res<crate::terrain::TerrainField>>,
    (vitals, mut dash, mut request): (
        Option<Res<crate::vitals::Vitals>>,
        Option<ResMut<Dash>>,
        Option<ResMut<JumpRequest>>,
    ),
) {
    let Ok(camera) = cameras.single() else {
        return;
    };

    let mut input = Vec2::ZERO;
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
        input.y += 1.0;
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
        input.y -= 1.0;
    }
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
        input.x -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
        input.x += 1.0;
    }
    let input = input.clamp_length_max(1.0);

    // Accovacciati o sdraiati si va piano, non si corre e non si salta (ADR 0066).
    let stance = crate::stance::current();
    let standing = stance == crate::stance::Stance::Standing;
    // Senza fiato non si corre (ADR 0039).
    let sprinting = standing
        && (keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight))
        && vitals.as_ref().is_none_or(|v| v.can_sprint());
    let overloaded = load.overloaded && !cheats.noclip;
    let pace = if overloaded {
        crate::character::OVERLOAD_SPEED
    } else if sprinting {
        SPRINT_FACTOR * (1.0 + 0.05 * skills::rank(Skill::Athletics))
    } else {
        1.0
    };
    // Scatto di Ermes (talento attivo dell'Atletica, ADR 0049): un balzo breve e veloce.
    let dashing = dash.as_mut().is_some_and(|d| {
        d.left = (d.left - time.delta_secs()).max(0.0);
        d.left > 0.0
    });
    let pace = if dashing { DASH_FACTOR } else { pace };
    let speed = WALK_SPEED * pace * load.speed_factor * stance.speed();

    let cam_forward = camera.forward().normalize_or_zero();
    let forward = Vec3::new(cam_forward.x, 0.0, cam_forward.z).normalize_or_zero();
    let right = Vec3::new(-cam_forward.z, 0.0, cam_forward.x).normalize_or_zero();
    let forward = if forward.length_squared() < 0.5 {
        -Vec3::Z
    } else {
        forward
    };
    let right = if right.length_squared() < 0.5 {
        Vec3::X
    } else {
        right
    };

    // Noclip: si vola dove si guarda, senza gravità (Spazio sale, Ctrl scende).
    if cheats.noclip {
        let lift = f32::from(u8::from(keys.pressed(KeyCode::Space)))
            - f32::from(u8::from(keys.pressed(KeyCode::ControlLeft)));
        let fly = cam_forward * input.y + right * input.x + Vec3::Y * lift;
        for (mut velocity, ..) in &mut players {
            velocity.0 = fly.clamp_length_max(1.0) * speed * NOCLIP_FACTOR;
        }
        return;
    }

    let direction = (forward * input.y + right * input.x).normalize_or_zero();

    // Buffer del salto: se Space viene premuto, resta "prenotato" per
    // JUMP_BUFFER_TIME secondi e viene consumato appena si puo' saltare.
    let jump_pressed = request
        .as_mut()
        .map_or(keys.just_pressed(KeyCode::Space), |r| {
            std::mem::take(&mut r.0)
        })
        && standing;
    // In acqua C o Ctrl portano giù, Spazio su (ADR 0067).
    let dive_key = keys.pressed(KeyCode::KeyC)
        || keys.pressed(KeyCode::ControlLeft)
        || keys.pressed(KeyCode::ControlRight);
    let rise_key = keys.pressed(KeyCode::Space);

    for (mut velocity, mut state, mut buffer, transform) in &mut players {
        if crate::stance::seat_yaw().is_some() {
            velocity.0 = Vec3::ZERO;
            continue;
        }
        // In acqua si va più piano; dove è profonda si nuota (galleggia, Spazio per salire).
        let water = field
            .as_ref()
            .and_then(|f| water_depth(f, transform.translation));
        let (drag, surface) =
            water.map_or((1.0, None), |(depth, level)| swim_factors(depth, level));
        let moving = direction.length() > 0.1;
        // La testa sta circa 0,7 m sopra il centro del corpo.
        let under = water.is_some_and(|(_, level)| transform.translation.y + 0.7 < level - 0.1);
        crate::diving::set_under(under);
        // Sott'acqua (ADR 0067): tutti possono immergersi con C o Ctrl; finché la testa è sotto si
        // nuota dove si guarda. Senza fiato si risale per forza.
        let diving = surface.is_some() && (dive_key || under) && crate::diving::can_dive();
        let swim_target = surface.map(|level| {
            // A galla e fermi l'acqua arriva sopra le spalle e sotto il mento; nuotando il corpo
            // è disteso a pelo d'acqua (segnalazione 2026-11-28_19-35-02).
            level
                - if moving {
                    SWIM_STROKE_DEPTH
                } else {
                    TREAD_DEPTH
                }
        });
        let drag = if swim_target.is_some() {
            drag * crate::diving::swim_speed_factor()
        } else {
            drag
        };
        velocity.x = direction.x * speed * drag;
        velocity.z = direction.z * speed * drag;
        state.swimming = swim_target.is_some();
        SWIMMING.store(state.swimming, std::sync::atomic::Ordering::Relaxed);
        // Fai e diventa (ADR 0038): la strada fatta allena corsa, nuoto e tempra.
        let walked = direction.length() * speed * drag * time.delta_secs();
        if swim_target.is_some() {
            skills::train(Skill::Swimming, walked * 0.3);
        } else if sprinting && !overloaded {
            skills::train(Skill::Athletics, walked * 0.1);
            if walked > 0.0 {
                crate::vitals::spend(crate::vitals::SPRINT_DRAIN * time.delta_secs());
            }
        }
        if load.weight >= load.capacity * 0.5 {
            skills::train(Skill::Carrying, walked * 0.05);
        }
        if let Some(target) = swim_target {
            let swim_speed = speed * drag;
            velocity.y = if diving {
                // Avanti si va dove guarda la camera; C/Ctrl giù, Spazio su, altrimenti si risale
                // piano. Il fondale (collisione) ferma la discesa.
                let lift = if rise_key {
                    1.8
                } else if dive_key {
                    -1.8
                } else {
                    0.3
                };
                let along = cam_forward.y * input.y * swim_speed;
                (along + lift).clamp(-2.6, 2.6)
            } else {
                // A galla: si va verso la quota giusta, senza oscillare (si avvicina e rallenta).
                let stroke = if rise_key { 0.3 } else { 0.0 };
                ((target + stroke - transform.translation.y) * 3.0).clamp(-2.0, 2.0)
            };
            if under {
                skills::train(Skill::Swimming, time.delta_secs() * 0.2);
            }
            state.coyote_left = 0.0;
            state.jumping = false;
            state.snapped_last = false;
            continue;
        }

        // Il salto finisce quando si smette di salire.
        if state.jumping && velocity.y <= 0.0 {
            state.jumping = false;
        }
        // Snap al terreno solo se molto vicino (non in caduta libera). Chi era appoggiato al passo
        // prima segue anche un gradino in discesa: prima, scendendo le scale di corsa, a ogni
        // gradino si cadeva e si «volava» per mezzo secondo.
        let reach = if state.snapped_last && !state.jumping {
            STEP_DOWN_SNAP
        } else {
            GROUND_SNAP_DISTANCE
        };
        let snapped = state.grounded_now && state.ground_dist <= reach;
        state.snapped_last = snapped;
        // Senza salto la spinta verso l'alto di un pendio, un sasso o un gradino non si conserva
        // da un passo all'altro: prima, in cima a un sasso o a una rampa, il corpo continuava a
        // salire e saltellava anche camminando (segnalazioni 2026-11-28_19-50-24, 20-41-51).
        if snapped && !state.jumping && velocity.y > 0.0 {
            velocity.y = 0.0;
        }
        if snapped && velocity.y <= 0.0 {
            // Appoggiato: si scende fino al suolo in questo stesso passo (lo sweep di
            // MoveAndSlide si ferma al contatto). Prima la velocità verticale era solo azzerata:
            // in discesa il corpo restava sospeso finché lo spazio superava lo snap, poi cadeva
            // e si riappoggiava, a gradini (il «saltellare» della camminata).
            // Il corpo scende quanto la sua forma permette: appoggiato sullo spigolo di un
            // gradino resta lì anche se sotto il centro il suolo è più basso.
            let gap = state
                .support
                .unwrap_or(state.ground_dist - FEET_BELOW_CENTER)
                .min(state.ground_dist - FEET_BELOW_CENTER);
            velocity.y = if gap > SNAP_SLACK {
                -(gap / time.delta_secs()).min(step_down_speed(gap))
            } else {
                0.0
            };
        } else {
            velocity.y -= GRAVITY * time.delta_secs();
        }

        // Aggiorna il buffer di salto col delta del fixed step.
        if jump_pressed {
            buffer.time_left = JUMP_BUFFER_TIME;
        } else {
            buffer.time_left = (buffer.time_left - time.delta_secs()).max(0.0);
        }

        // Salto: buffer attivo + (coyote OR hit recente OR grounded) +
        // non in forte ascesa (anti double-jump).
        // A un palmo da terra si salta sempre, anche se una salita spinge in su; altrimenti
        // valgono coyote e contatto recente, se non si sta già salendo.
        let close = state.grounded_now && state.ground_dist - FEET_BELOW_CENTER <= JUMP_GROUND_GAP;
        let can_jump = buffer.time_left > 0.0
            && !state.jumping
            && (close
                || ((state.grounded_now
                    || state.coyote_left > 0.0
                    || state.last_ground_hit > 0.0)
                    && velocity.y <= MAX_RISE_FOR_JUMP));
        if can_jump {
            state.jumping = true;
            velocity.y = JUMP_SPEED * (1.0 + 0.04 * skills::rank(Skill::Acrobatics));
            skills::train(Skill::Acrobatics, 1.0);
            crate::vitals::spend(crate::vitals::JUMP_COST);
            buffer.time_left = 0.0;
            state.coyote_left = 0.0;
            state.last_ground_hit = 0.0;
        }
    }
}

/// Filtro delle collisioni del giocatore: esclude lui stesso e, dentro un buco del terreno
/// (imbocco delle gallerie), anche il terreno.
/// Ci si può appoggiare sopra: il terreno e i pavimenti (`Ground`), ma anche ogni altra cosa
/// ferma (casse, pietre, mobili, tetti: i loro collider sono figli di un corpo statico e non hanno
/// un `RigidBody` proprio). Prima contava solo `Ground`: sopra casse e pietre si galleggiava, si
/// scivolava via dai bordi e non si poteva risaltare (segnalazioni 2026-11-19_21-55-43, 21-57-32).
/// Non sono appoggi abitanti, nemici e animali (cinematici) né le frecce (dinamiche).
fn is_footing(
    entity: Entity,
    grounds: &Query<Entity, With<Ground>>,
    bodies: &Query<&RigidBody>,
) -> bool {
    grounds.contains(entity) || bodies.get(entity).ok().is_none_or(|b| b.is_static())
}

fn solid_filter(
    player: Entity,
    at: Vec3,
    field: Option<&crate::terrain::TerrainField>,
    terrains: &Query<Entity, With<crate::terrain::TerrainMesh>>,
) -> SpatialQueryFilter {
    let filter = SpatialQueryFilter::from_excluded_entities([player]);
    if field.is_some_and(|f| f.in_hole(at.x, at.z)) {
        filter.with_excluded_entities(terrains.iter().chain([player]))
    } else {
        filter
    }
}

/// Esegue `MoveAndSlide` in FixedUpdate e registra gli hit col terreno.
///
/// Se durante lo sweep c'è un contatto con normale verso l'alto (>= 0.5),
/// `last_ground_hit` viene ricaricato a GROUND_HIT_RECENT: questo rende il
/// salto affidabile anche quando i raycast non vedono il terreno (pendenze).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn run_move_and_slide(
    move_and_slide: MoveAndSlide,
    spatial: SpatialQuery,
    time: Res<Time>,
    cheats: Res<crate::shell::Cheats>,
    field: Option<Res<crate::terrain::TerrainField>>,
    terrains: Query<Entity, With<crate::terrain::TerrainMesh>>,
    slippery: Query<(), With<Slippery>>,
    (grounds, bodies): (Query<Entity, With<Ground>>, Query<&RigidBody>),
    mut players: Query<
        (
            Entity,
            &mut Transform,
            &mut LinearVelocity,
            &Collider,
            &mut GroundedState,
        ),
        (With<Player>, Without<PlayerVisual>),
    >,
    mut visuals: Query<&mut Transform, (With<PlayerVisual>, Without<Player>)>,
) {
    let dt = time.delta_secs();
    for (entity, mut transform, mut velocity, collider, mut state) in &mut players {
        if cheats.noclip {
            transform.translation += velocity.0 * dt;
            continue;
        }
        // Seduti il corpo sta sulla panchina (dentro la sua collisione): non si muove né viene spinto.
        if crate::stance::seat_yaw().is_some() {
            velocity.0 = Vec3::ZERO;
            continue;
        }
        let mut hit_ground = false;
        let mut slide = Vec3::ZERO;
        // Sul telo scivoloso si viene spinti verso il bordo in discesa, fino a cadere giù.
        let push = state.slide * SLIDE_SPEED;
        let filter = solid_filter(entity, transform.translation, field.as_deref(), &terrains);
        let start = transform.translation;
        let mut output = move_and_slide.move_and_slide(
            collider,
            transform.translation,
            transform.rotation,
            velocity.0 + push,
            time.delta(),
            &MoveAndSlideConfig::default(),
            &filter,
            |hit| {
                // Sui teli scivolosi non ci si appoggia: niente salto, si scivola giù.
                if hit.intersects()
                    && hit.normal.y >= MIN_GROUND_NORMAL_Y
                    && !slippery.contains(hit.entity)
                {
                    hit_ground = true;
                }
                if slippery.contains(hit.entity) {
                    let n = **hit.normal;
                    slide = Vec3::new(n.x, 0.0, n.z).normalize_or_zero();
                }
                MoveAndSlideHitResponse::Accept
            },
        );

        // Gradino: un ostacolo basso ferma il corpo appoggiato a terra. Si riprova sollevati di
        // `PLAYER_STEP`, si avanza e ci si riappoggia sopra. Prima le scale erano rampe (e si
        // saltellava salendo), i sassi spingevano su il corpo come trampolini.
        let footing = |e: Entity| !slippery.contains(e) && is_footing(e, &grounds, &bodies);
        let on_ground = state.grounded_now && !state.jumping && !state.swimming;
        if on_ground
            && let Some((p, v)) = step_up(
                &move_and_slide,
                &spatial,
                &filter,
                &footing,
                collider,
                start,
                transform.rotation,
                velocity.0,
                output.position,
                time.delta(),
            )
        {
            output.position = p;
            output.projected_velocity = v;
            hit_ground = true;
            // Il corpo sale subito, la figura lo raggiunge piano: niente scatti a ogni gradino.
            for mut visual in &mut visuals {
                visual.translation.y -= p.y - start.y;
            }
        }

        // Anche giù per un gradino il corpo scende in un passo e la figura lo segue piano.
        let drop = start.y - output.position.y;
        if state.snapped_last && !state.jumping && drop > 0.08 {
            for mut visual in &mut visuals {
                visual.translation.y += drop;
            }
        }
        transform.translation = output.position;
        velocity.0 = output.projected_velocity - push;
        state.slide = slide;

        if hit_ground {
            state.last_ground_hit = GROUND_HIT_RECENT;
        } else {
            state.last_ground_hit = (state.last_ground_hit - dt).max(0.0);
        }
    }
}

/// Gradino più alto che il giocatore sale camminando (m): scale, sassi, soglie.
pub(crate) const PLAYER_STEP: f32 = 0.36;
/// Fin dove (dal centro) il suolo si segue in discesa, se al passo prima si era appoggiati: un
/// gradino in giù.
pub(crate) const STEP_DOWN_SNAP: f32 = FEET_BELOW_CENTER + PLAYER_STEP + 0.05;

/// Quanto può scendere il corpo (m) prima di poggiare su qualcosa, entro `max`: la forma intera del
/// corpo, così conta anche lo spigolo di un gradino che i raggi sotto il centro non vedono (dopo la
/// salita di un gradino il corpo sta sullo spigolo, con il centro ancora sopra quello di sotto).
/// Le pareti toccate di fianco non reggono: serve un contatto che spinga almeno un po' in su.
pub(crate) fn support_drop(
    spatial: &SpatialQuery,
    collider: &Collider,
    pos: Vec3,
    filter: &SpatialQueryFilter,
    footing: &dyn Fn(Entity) -> bool,
    max: f32,
) -> Option<f32> {
    const LIFT: f32 = 0.02;
    let config = ShapeCastConfig {
        max_distance: max + LIFT,
        ..ShapeCastConfig::DEFAULT
    };
    spatial
        .cast_shape_predicate(
            collider,
            pos + Vec3::Y * LIFT,
            Quat::IDENTITY,
            Dir3::NEG_Y,
            &config,
            filter,
            &|e| footing(e),
        )
        .filter(|h| h.normal1.y.abs().max(h.normal2.y.abs()) > 0.2)
        .map(|h| (h.distance - LIFT).max(0.0))
}

/// Velocità massima con cui l'appoggio porta giù il corpo: oltre `GROUND_SNAP_DISTANCE` dal centro
/// è un gradino in discesa e si scende subito, anche di corsa.
pub(crate) fn step_down_speed(gap: f32) -> f32 {
    if gap + FEET_BELOW_CENTER > GROUND_SNAP_DISTANCE {
        16.0
    } else {
        MAX_SNAP_SPEED
    }
}

/// Prova a salire un gradino: se lo scorrimento normale ha fatto meno di metà della strada voluta,
/// riprova da `PLAYER_STEP` più in alto e, se così si va avanti e sotto c'è un appoggio, restituisce
/// la posizione riappoggiata sul gradino e la velocità senza componente verticale.
#[allow(clippy::too_many_arguments)]
pub(crate) fn step_up(
    ms: &MoveAndSlide,
    spatial: &SpatialQuery,
    filter: &SpatialQueryFilter,
    footing: &dyn Fn(Entity) -> bool,
    collider: &Collider,
    start: Vec3,
    rot: Quat,
    velocity: Vec3,
    reached: Vec3,
    dt: std::time::Duration,
) -> Option<(Vec3, Vec3)> {
    let secs = dt.as_secs_f32().max(1e-4);
    let flat = Vec3::new(velocity.x, 0.0, velocity.z);
    let want = flat.length() * secs;
    let got = (reached - start).xz().length();
    if want < 1e-4 || got >= want * 0.5 {
        return None;
    }
    // Quanto è alto il gradino: un raggio verso il basso appena oltre il bordo della capsula. Ci si
    // alza solo di tanto (più un filo): alzandosi sempre del massimo, all'inizio di una scala sotto
    // il solaio la testa lo toccava e non si saliva.
    let dir = flat.normalize_or_zero();
    let feet = start.y - FEET_BELOW_CENTER;
    let probe = Vec3::new(start.x, feet + PLAYER_STEP + 0.05, start.z) + dir * 0.43;
    let rise = spatial
        .cast_ray_predicate(probe, Dir3::NEG_Y, PLAYER_STEP + 0.1, true, filter, &|e| {
            footing(e)
        })
        .filter(|h| h.normal.y >= MIN_GROUND_NORMAL_Y)
        .map(|h| probe.y - h.distance - feet)?;
    if !(0.02..=PLAYER_STEP).contains(&rise) {
        return None;
    }
    let lifted = start + Vec3::Y * (rise + 0.03);
    if !spatial
        .shape_intersections(collider, lifted, rot, filter)
        .is_empty()
    {
        return None; // Soffitto o trave: non c'è posto per salire.
    }
    let high = ms.move_and_slide(
        collider,
        lifted,
        rot,
        flat,
        dt,
        &MoveAndSlideConfig::default(),
        filter,
        |_| MoveAndSlideHitResponse::Accept,
    );
    let ahead = (high.position - start).xz().length();
    if ahead <= got + want * 0.3 {
        return None;
    }
    let d = crate::entities::ground_distance(
        spatial,
        filter,
        footing,
        high.position,
        PLAYER_STEP + FEET_BELOW_CENTER + 0.05,
        flat.normalize_or_zero().xz() * 0.43,
    )?;
    let mut p = high.position;
    p.y -= d - FEET_BELOW_CENTER;
    // Solo gradini veri: non si «sale» su qualcosa più basso di dove si era.
    if p.y < start.y + 0.02 {
        return None;
    }
    let mut v = high.projected_velocity;
    v.y = 0.0;
    Some((p, v))
}

/// Inclinazione del corpo che nuota in avanti (rad): quasi disteso sull'acqua.
const SWIM_TILT: f32 = 1.35;
/// Sdraiati: la figura è distesa e il suo centro scende a 18 cm da terra.
const PRONE_LIFT: f32 = -(FEET_BELOW_CENTER - 0.18);

/// Inclinazione in avanti (rad) e abbassamento (m) della figura: distesa nuotando (verso l'alto o
/// verso il basso sott'acqua, secondo dove va), quasi dritta a galla da ferma, stesa sdraiati.
pub fn body_tilt(
    swimming: bool,
    under: bool,
    stance: crate::stance::Stance,
    horizontal: f32,
    vertical: f32,
) -> (f32, f32) {
    if swimming {
        if horizontal < 0.5 && vertical.abs() < 0.5 {
            return (0.12, 0.0);
        }
        if under {
            // Sott'acqua il corpo punta dove va: in giù a testa bassa, in su verso la superficie.
            let pitch = horizontal.atan2(vertical).clamp(0.25, 2.7);
            return (pitch, 0.0);
        }
        return (SWIM_TILT, 0.0);
    }
    match stance {
        crate::stance::Stance::Prone => (std::f32::consts::FRAC_PI_2, PRONE_LIFT),
        _ => (0.0, 0.0),
    }
}

/// Inclinazione laterale (rad) del busto verso l'interno della curva durante la corsa: proporzionale
/// alla velocità angolare `yaw_rate` (rad/s) e alla velocità a terra `speed` (m/s), nulla da fermi.
pub fn turn_lean_target(yaw_rate: f32, speed: f32, grounded_upright: bool) -> f32 {
    if !grounded_upright || speed < 1.6 {
        return 0.0;
    }
    let speed_k = ((speed - 1.6) / 5.0).clamp(0.0, 1.0);
    (yaw_rate.clamp(-6.0, 6.0) * 0.028 * speed_k).clamp(-0.115, 0.115)
}

/// Ruota il mesh visivo del player (e lo distende quando nuota), aggiungendo una leggera piega
/// fisica in curva durante la corsa e un piccolo ammortizzamento sulle gambe all'atterraggio.
///
/// - In 3a persona: ruota sull'asse Y verso la direzione di movimento
///   (comportamento standard RPG), oppure verso la direzione della camera
///   quando il player è fermo, così il "naso" punta verso il crosshair.
/// - In 1a persona: il corpo (senza testa) ruota con lo yaw della camera, sempre dritto.
#[allow(clippy::type_complexity)]
pub fn facing(
    mut visuals: Query<&mut Transform, (With<PlayerVisual>, Without<Player>)>,
    players: Query<
        (&Transform, &LinearVelocity, &GroundedState),
        (With<Player>, Without<PlayerVisual>),
    >,
    orbit: Res<crate::camera::OrbitCamera>,
    time: Res<Time>,
    mut atmo: Option<ResMut<AtmosphereRenderSettings>>,
    // (yaw precedente, piega laterale filtrata, era a terra, max caduta verticale, flessione atterraggio)
    mut kin: Local<(Option<f32>, f32, bool, f32, f32)>,
) {
    let dt = time.delta_secs().max(1e-4);
    let mode = orbit.mode;
    if let Ok((p_tf, ..)) = players.single()
        && let Some(ref mut atmo) = atmo
    {
        atmo.player_world_pos = p_tf.translation;
    }

    // In 1a persona il corpo gira con lo sguardo ma resta dritto: guardando in basso non si piega
    // in avanti (si vedrebbe la schiena; ADR 0059).
    if mode == crate::camera::CameraMode::FirstPerson {
        let target = Quat::from_rotation_y(orbit.yaw);
        kin.1 = 0.0;
        kin.4 = 0.0;
        for mut transform in &mut visuals {
            let alpha = (12.0 * dt).clamp(0.0, 1.0);
            transform.rotation = transform.rotation.slerp(target, alpha);
        }
        return;
    }

    // 3a persona: se ci si muove, ruota verso la direzione del movimento;
    // se fermi, ruota verso la direzione della camera (verso il crosshair).
    let Ok((_, velocity, state)) = players.single() else {
        return;
    };
    let horizontal = Vec2::new(velocity.x, velocity.z);
    let speed = horizontal.length();
    let seated = crate::stance::seat_yaw();
    let target_yaw = if let Some(yaw) = seated {
        yaw // seduti si guarda davanti alla panchina
    } else if speed > 0.1 {
        (-velocity.x).atan2(-velocity.z)
    } else {
        orbit.yaw // fermo: guarda dove guarda la camera (crosshair)
    };
    let (tilt, lift) = body_tilt(
        state.swimming,
        crate::diving::under(),
        crate::stance::current(),
        speed,
        velocity.y,
    );

    // Velocità di sterzata (rad/s) con avvolgimento sull'arco più breve: una rotazione sull'asse Z
    // locale inclina il corridore verso il centro della curva lasciando invariato l'avanti (-Z).
    let yaw_rate = if let Some(prev) = kin.0 {
        let diff = (target_yaw - prev + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        if diff.abs() > 1.2 { 0.0 } else { diff / dt }
    } else {
        0.0
    };
    kin.0 = Some(target_yaw);
    let upright = state.grounded_now && !state.swimming && seated.is_none() && tilt.abs() < 0.05;
    let want_lean = turn_lean_target(yaw_rate, speed, upright);
    kin.1 += (want_lean - kin.1) * (8.5 * dt).clamp(0.0, 1.0);

    // Ammortizzamento elastico all'atterraggio dopo un salto o una caduta.
    if !state.grounded_now && !state.swimming {
        kin.3 = kin.3.max(-velocity.y);
    } else if state.grounded_now && !kin.2 {
        if kin.3 > 2.2 && !state.swimming {
            kin.4 = (kin.3 * 0.010).clamp(0.018, 0.068);
        }
        kin.3 = 0.0;
    } else {
        kin.3 = 0.0;
    }
    kin.2 = state.grounded_now;
    kin.4 *= (-11.0 * dt).exp();

    let target = Quat::from_rotation_y(target_yaw)
        * Quat::from_rotation_x(-tilt)
        * Quat::from_rotation_z(kin.1);
    let target_y = lift - kin.4;

    for mut transform in &mut visuals {
        let alpha = (10.0 * dt).clamp(0.0, 1.0);
        transform.rotation = transform.rotation.slerp(target, alpha);
        transform.translation.y += (target_y - transform.translation.y) * alpha;
    }
}

/// Dislivello (m) che si regge senza farsi male e danno per ogni metro oltre.
const SAFE_FALL: f32 = 3.5;
const FALL_DAMAGE_PER_M: f32 = 9.0;

/// Danno da caduta dal dislivello fra il punto più alto del volo e l'atterraggio.
pub fn fall_damage(drop: f32) -> f32 {
    ((drop - SAFE_FALL) * FALL_DAMAGE_PER_M).max(0.0)
}

/// Sotto questa quota si è comunque caduti dal mondo.
/// Sotto il fondale più profondo del mare (-31 m, ADR 0067).
const WORLD_FLOOR: f32 = -45.0;
/// Quanto sotto il terreno (m) si può stare senza un pavimento sotto i piedi.
const BELOW_TERRAIN: f32 = 3.0;
/// Fin dove si cerca un pavimento sotto i piedi (m).
const FLOOR_SEARCH: f32 = 30.0;

/// Va riportato sopra il terreno? Le gallerie della grotta sono sotto la superficie ma hanno
/// un pavimento: si interviene solo se sotto i piedi non c'è nulla.
pub fn needs_rescue(y: f32, terrain: f32, floor_below: bool, noclip: bool) -> bool {
    !noclip && (y < WORLD_FLOOR || (y < terrain - BELOW_TERRAIN && !floor_below))
}

/// Sistema: danno da caduta all'atterraggio e rete di sicurezza sotto il mondo.
#[allow(clippy::type_complexity)]
pub fn apply_fall_damage(
    cheats: Res<crate::shell::Cheats>,
    field: Option<Res<crate::terrain::TerrainField>>,
    spatial: SpatialQuery,
    mut player: Query<
        (
            Entity,
            &GroundedState,
            &mut PlayerHealth,
            &mut Transform,
            &mut LinearVelocity,
        ),
        With<Player>,
    >,
    mut peak: Local<Option<f32>>,
) {
    let Ok((entity, state, mut hp, mut tf, mut velocity)) = player.single_mut() else {
        return;
    };
    let y = tf.translation.y;
    if cheats.noclip {
        *peak = None;
        return;
    }
    if let Some(field) = field {
        let terrain = field.height_at(tf.translation.x, tf.translation.z);
        // Il raggio serve solo quando si è già sotto il terreno.
        let floor_below = y >= terrain - BELOW_TERRAIN
            || spatial
                .cast_ray(
                    tf.translation,
                    Dir3::NEG_Y,
                    FLOOR_SEARCH,
                    true,
                    &SpatialQueryFilter::from_excluded_entities([entity]),
                )
                .is_some();
        if needs_rescue(y, terrain, floor_below, cheats.noclip) {
            let top = terrain.max(crate::terrain::SEA_LEVEL) + 1.2;
            warn!(
                "[RETE] giocatore sotto il mondo in {:.1} {y:.1} {:.1}: riportato a quota {top:.1}",
                tf.translation.x, tf.translation.z
            );
            tf.translation.y = top;
            velocity.0 = Vec3::ZERO;
            *peak = None;
            return;
        }
    }
    if state.grounded_now {
        if let Some(top) = peak.take() {
            let damage = fall_damage(top - y - 0.5 * skills::rank(Skill::Acrobatics));
            if damage > 0.0 && !cheats.god {
                hp.current -= damage;
                info!(
                    "[CADUTA] {:.1} m, danno {damage:.0}, vita {:.0}",
                    top - y,
                    hp.current
                );
            }
        }
    } else {
        *peak = Some(peak.map_or(y, |p| p.max(y)));
    }
}

#[cfg(test)]
mod fall_tests {
    use super::*;

    #[test]
    fn the_net_spares_the_cave_but_catches_falls() {
        // Sopra il terreno: niente.
        assert!(!needs_rescue(10.0, 8.0, false, false));
        // In galleria: sotto il terreno, ma con il pavimento sotto i piedi.
        assert!(!needs_rescue(0.9, 8.0, true, false));
        // Sotto il terreno senza pavimento: va riportato sopra.
        assert!(needs_rescue(0.9, 8.0, false, false));
        // Sotto il fondo del mondo: sempre.
        assert!(needs_rescue(-50.0, 8.0, true, false));
        // In noclip si vola dove si vuole.
        assert!(!needs_rescue(-50.0, 8.0, false, true));
    }

    #[test]
    fn short_drops_are_free_and_long_ones_hurt() {
        assert_eq!(fall_damage(2.0), 0.0);
        assert_eq!(fall_damage(SAFE_FALL), 0.0);
        assert!(fall_damage(8.0) > 30.0);
    }

    #[test]
    fn turn_lean_banks_into_turn_only_when_running() {
        assert_eq!(turn_lean_target(3.0, 0.5, true), 0.0);
        assert_eq!(turn_lean_target(3.0, 6.0, false), 0.0);
        let left = turn_lean_target(3.0, 6.0, true);
        let right = turn_lean_target(-3.0, 6.0, true);
        assert!(left > 0.0 && (left + right).abs() < 1e-6);
        // La rotazione attorno a Z locale non altera il vettore avanti (-Z).
        let fwd = Quat::from_rotation_z(left) * (-Vec3::Z);
        assert!((fwd - (-Vec3::Z)).length() < 1e-6);
    }
}

/// Profondità (m) e quota (m) dell'acqua sotto i piedi: mare, laghetto o ruscello. `None` all'asciutto.
fn water_depth(field: &crate::terrain::TerrainField, pos: Vec3) -> Option<(f32, f32)> {
    let ground = field.height_at(pos.x, pos.z);
    let level = if let Some((c, r, lake_level)) = field.lake()
        && c.distance(pos.xz()) < r
    {
        lake_level
    } else if field.in_fresh_water(pos.x, pos.z) {
        ground + 0.35
    } else if ground < crate::terrain::SEA_LEVEL && field.in_sea(pos.x, pos.z) {
        // Solo il mare aperto: una conca d'erba più bassa del mare, vicino alle mura, rallentava
        // come un guado (segnalazione 2026-11-19_21-33-28).
        crate::terrain::SEA_LEVEL
    } else {
        return None;
    };
    // Sopra l'acqua (ponti, moli, passerelle) i piedi sono asciutti: prima sul ponte del nord si
    // andava a metà passo come in un guado (segnalazione 2026-11-19_22-29-52). Il centro della
    // capsula sta 0,85 m sopra i piedi.
    if pos.y - 0.85 > level + 0.15 {
        return None;
    }
    let depth = level - ground;
    (depth > 0.05).then_some((depth, level))
}

/// Di quanto il centro del corpo sta sotto il pelo dell'acqua, a galla fermi (l'acqua sopra le
/// spalle e sotto il mento) e nuotando (disteso a pelo d'acqua).
pub(crate) const TREAD_DEPTH: f32 = 0.6;
pub(crate) const SWIM_STROKE_DEPTH: f32 = 0.35;

/// Resistenza dell'acqua sulla velocità e, se è profonda abbastanza per nuotare, la sua quota.
fn swim_factors(depth: f32, level: f32) -> (f32, Option<f32>) {
    let drag = match depth {
        d if d < 0.3 => 0.85,
        d if d < 0.8 => 0.65,
        _ => 0.5,
    };
    let swim = (depth > 1.25).then_some(level);
    (drag, swim)
}

#[cfg(test)]
mod water_tests {
    use super::*;

    #[test]
    fn deeper_water_slows_and_eventually_floats() {
        assert!(swim_factors(0.2, 0.0).0 > swim_factors(0.6, 0.0).0);
        assert_eq!(swim_factors(0.6, 0.0).1, None);
        let (_, level) = swim_factors(2.0, 0.0);
        assert_eq!(level, Some(0.0));
        // A galla la testa (0,7 m sopra il centro) resta fuori, le spalle (0,55) sott'acqua.
        const { assert!(0.7 - TREAD_DEPTH > 0.0 && 0.55 - TREAD_DEPTH < 0.0) };
    }
}
