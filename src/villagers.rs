//! Abitanti e guardie di Fontevivo: personaggi con dialogo scritto breve + chat con la IA locale.
//!
//! I dati stanno in `assets/world/abitanti.txt` (posto, orari, aspetto); carattere, voce e
//! saluto in `assets/ai/<nome>.txt`. Routine semplice: di giorno al loro posto, la sera in piazza
//! (cammina sulle strade), di notte spariscono in casa; le guardie restano ai cancelli sempre,
//! con la lanterna accesa di notte.

use crate::daynight::GameClock;
use crate::entities::{DialogState, Interactable, Npc, NpcMode};
use crate::scene::SceneNode;
use crate::terrain::TerrainField;
use crate::village::{Road, VillageInfo};
use one_engine::physics::prelude::*;
use one_engine::prelude::*;
use std::collections::VecDeque;

#[cfg(test)]
const SPEC: &str = include_str!("../assets/world/abitanti.txt");
/// Velocità di camminata (m/s) e altezza del centro del corpo sul terreno.
const WALK_SPEED: f32 = 1.3;
/// Passo di ronda sulle mura (m/s).
const PATROL_SPEED: f32 = 1.3;
/// Entro questa distanza dal giocatore una guardia di ronda si ferma (per parlarle).
const PATROL_STOP: f32 = 2.8;
/// Distanza (m) dal centro del mirino entro cui un passante si sente chiamato.
const HAIL_AIM: f32 = 0.6;
/// Secondi che un passante aspetta, guardato, che gli si parli.
const HAIL_WAIT: f32 = 5.0;
const CENTER_Y: f32 = 0.85;

/// Dati di un abitante letti da `abitanti.txt`.
#[derive(Clone, Debug, Default)]
pub struct VillagerDef {
    pub name: String,
    pub role: String,
    /// Aspetto: file in `assets/models/characters/`.
    pub model: String,
    pub guard: bool,
    /// Assortimento del negozio (chiave di `shop.rs`), se è un venditore.
    pub shop: Option<String>,
    /// Cancello (nome) e turno (1..=3) delle guardie di turno.
    pub gate: Option<String>,
    pub shift: Option<u8>,
    /// Camminamento (etichetta) delle guardie di ronda sulle mura.
    pub wall: Option<String>,
    /// Posto di lavoro e direzione dello sguardo (dx, dz).
    pub work: (Vec2, Vec2),
    /// Posto serale (se diverso) e sguardo.
    pub evening: Option<(Vec2, Vec2)>,
    /// Inizio lavoro, fine lavoro (va in piazza), fine serata (torna a casa).
    pub hours: (f32, f32, f32),
    /// Casa: tipo di edificio, quale tra quelli di quel tipo, posto letto.
    pub home: Option<(String, usize, usize)>,
    /// Chiavi in più (edifici dove lavora): nomi come `chiesa 0`.
    pub extra_keys: Vec<String>,
    /// La passeggiata segreta della sera (`pedina:`): dalle, alle, posto e sguardo. Chi la segue
    /// senza farsi vedere ne scopre il segreto (`tailing.rs`).
    pub secret_walk: Option<(f32, f32, Vec2, Vec2)>,
    /// C'è solo in certi punti della storia (`presenza: <missione> <da> [<a>]`): dalla tappa `da`
    /// (contata da 0) fino alla tappa `a` compresa, o per sempre. Senza righe c'è sempre.
    pub presence: Vec<(String, usize, Option<usize>)>,
    /// Se n'è andato quando questo è sbloccato (`assenza: sbloccato bivacco-sconfitto`).
    pub absence: Vec<String>,
    /// Dove lo chiama la storia durante una tappa (`chiamata: <missione> <tappa> x z dx dz`).
    pub calls: Vec<(String, usize, (Vec2, Vec2))>,
    /// Con `presenza:`, c'è solo in queste ore (`presenza-ore: 19.5 4.5`, anche a cavallo della
    /// mezzanotte) e con questo meteo (`presenza-meteo: pioggia`): chi passa per un evento (ADR 0079).
    pub presence_hours: Option<(f32, f32)>,
    pub presence_weather: Option<crate::weather::Kind>,
}

impl VillagerDef {
    /// C'è adesso, secondo la storia? `step` dà la tappa raggiunta di una missione (quella dopo
    /// l'ultima, a missione finita), `unlocked` dice se qualcosa è sbloccato.
    pub fn present(
        &self,
        step: impl Fn(&str) -> Option<usize>,
        unlocked: impl Fn(&str) -> bool,
    ) -> bool {
        let shown = self.presence.is_empty()
            || self.presence.iter().any(|(id, from, to)| {
                step(id).is_some_and(|s| s >= *from && to.is_none_or(|t| s <= t))
            });
        shown && !self.absence.iter().any(|u| unlocked(u))
    }
}

pub(crate) fn parse(text: &str) -> Vec<VillagerDef> {
    let mut v: Vec<VillagerDef> = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            v.push(VillagerDef {
                name: name.trim().to_string(),
                hours: (6.0, 18.0, 22.0),
                ..Default::default()
            });
            continue;
        }
        let (Some(d), Some((k, val))) = (v.last_mut(), line.split_once(':')) else {
            continue;
        };
        let nums: Vec<f32> = val
            .split_whitespace()
            .filter_map(|t| t.parse().ok())
            .collect();
        let pos =
            |n: &[f32]| (n.len() >= 4).then(|| (Vec2::new(n[0], n[1]), Vec2::new(n[2], n[3])));
        match k.trim() {
            "ruolo" => d.role = val.trim().to_string(),
            "modello" => d.model = val.trim().to_string(),
            "guardia" => d.guard = val.trim() == "si",
            "negozio" => d.shop = Some(val.trim().to_string()),
            "cancello" => d.gate = Some(val.trim().to_string()),
            "turno" => d.shift = val.trim().parse().ok().filter(|t| (1..=3).contains(t)),
            "muro" => d.wall = Some(val.trim().to_lowercase()),
            "lavoro" => {
                if let Some(p) = pos(&nums) {
                    d.work = p;
                }
            }
            "sera" => d.evening = pos(&nums),
            "pedina" if nums.len() >= 6 => {
                d.secret_walk = Some((
                    nums[0],
                    nums[1],
                    Vec2::new(nums[2], nums[3]),
                    Vec2::new(nums[4], nums[5]),
                ));
            }
            "orari" if nums.len() >= 3 => d.hours = (nums[0], nums[1], nums[2]),
            "presenza-ore" if nums.len() >= 2 => d.presence_hours = Some((nums[0], nums[1])),
            "presenza-meteo" => d.presence_weather = crate::weather::Kind::parse(val.trim()),
            "presenza" => {
                let mut t = val.split_whitespace();
                if let (Some(id), Some(Ok(from))) = (t.next(), t.next().map(str::parse)) {
                    let to = t.next().and_then(|n| n.parse().ok());
                    d.presence.push((id.to_string(), from, to));
                }
            }
            "chiamata" if nums.len() >= 5 => {
                let mut t = val.split_whitespace();
                if let (Some(id), Some(Ok(step))) = (t.next(), t.next().map(str::parse)) {
                    let n = &nums[nums.len() - 4..];
                    d.calls.push((
                        id.to_string(),
                        step,
                        (Vec2::new(n[0], n[1]), Vec2::new(n[2], n[3])),
                    ));
                }
            }
            "assenza" => {
                if let Some(what) = val.trim().strip_prefix("sbloccato ") {
                    d.absence.push(what.trim().to_string());
                }
            }
            "chiave" => {
                let key = val.split_whitespace().collect::<Vec<_>>().join(" ");
                if !key.is_empty() {
                    d.extra_keys.push(key);
                }
            }
            "casa" => {
                let mut t = val.split_whitespace();
                if let (Some(kind), Some(n), Some(bed)) = (t.next(), t.next(), t.next())
                    && let (Ok(n), Ok(bed)) = (n.parse(), bed.parse())
                {
                    d.home = Some((kind.to_string(), n, bed));
                }
            }
            _ => {}
        }
    }
    v
}

/// Legge l'`abitanti.txt` della regione corrente (disco, poi copia incorporata).
pub fn load_defs() -> Vec<VillagerDef> {
    parse(&crate::region::world_text("abitanti.txt"))
}

/// Fase della giornata di un abitante.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Work,
    Evening,
    Night,
    /// Guardia fuori turno: va alla casa delle guardie.
    Rest,
    /// La passeggiata segreta della sera (`pedina:`).
    Secret,
    /// Chiamato dalla storia in un posto (`Villager::call_to`): la Sera delle Lanterne, Ettore al molo.
    Called,
}

/// Sosta a una finestra per aprire o chiudere gli scuri.
struct Chore {
    stand: Vec3,
    face: Vec2,
    state: Entity,
    /// Scuri da aprire (mattina) o da chiudere (sera).
    open: bool,
    timer: f32,
    /// Il gesto è a metà: `villager_chores` cambia lo stato degli scuri.
    fire: bool,
    done: bool,
}

/// Dopo quanti secondi bloccato un abitante può passare attraverso l'ostacolo (se non visto).
const STUCK_PASS: f32 = 2.0;
/// Anche se visto, dopo tanto tempo bloccato passa comunque.
const STUCK_GIVE_UP: f32 = 12.0;
/// Quanto dura il passaggio attraverso un muro (s): il tempo di arrivare dall'altra parte.
const GHOST_TIME: f32 = 1.2;
/// Oltre questa distanza dalla camera chi passa attraverso un muro non si nota.
const UNSEEN_FAR: f32 = 25.0;
/// Capsula con cui si controlla il passo: un poco più stretta del corpo, per le porte.
const WALK_RADIUS: f32 = 0.3;
const WALK_LENGTH: f32 = 0.9;

/// Ciò che serve per camminare senza attraversare le cose (segnalazioni 2026-11-19_20-43-51,
/// 22-21-49: gli abitanti passavano attraverso muri, portoni e porte).
/// Muri e porte: ciò che ferma gli abitanti.
type WallFilter = Or<(With<crate::scene::Wall>, With<crate::hut::DoorCollider>)>;

struct Walk<'a, 'w, 's> {
    spatial: &'a SpatialQuery<'w, 's>,
    /// Muri e porte: solo loro fermano gli abitanti (mobili e bancarelle stanno sulle loro strade).
    walls: &'a Query<'w, 's, (), WallFilter>,
    /// Pavimenti, moli, camminamenti (`Ground`): ci si appoggia sopra.
    floors: &'a Query<'w, 's, (), With<crate::scene::Ground>>,
    /// Camera: posizione e direzione dello sguardo.
    eye: Option<(Vec3, Vec3)>,
}

impl Walk<'_, '_, '_> {
    /// C'è un muro o una porta entro `dist` nella direzione `dir`?
    fn blocked(&self, me: Entity, at: Vec3, dir: Vec2, dist: f32) -> bool {
        let Ok(d) = Dir3::new(Vec3::new(dir.x, 0.0, dir.y)) else {
            return false;
        };
        self.spatial
            .cast_shape_predicate(
                &Collider::capsule(WALK_RADIUS, WALK_LENGTH),
                at + Vec3::Y * 0.15,
                Quat::IDENTITY,
                d,
                &ShapeCastConfig::from_max_distance(dist + 0.05),
                &SpatialQueryFilter::from_excluded_entities([me]),
                &|e| self.walls.contains(e),
            )
            .is_some()
    }

    /// Quota dei piedi: il pavimento sotto l'abitante se sta più in alto del terreno `base`
    /// (case con il pavimento rialzato, al nord gli abitanti affondavano fino alle ginocchia:
    /// segnalazione 2026-11-19_22-40-16), altrimenti `base`.
    fn floor(&self, me: Entity, at: Vec3, base: f32) -> f32 {
        // Dall'altezza della vita in giù: un soffitto sopra la testa non conta.
        let from = Vec3::new(at.x, at.y.max(base + CENTER_Y) + 0.3, at.z);
        self.spatial
            .cast_ray_predicate(
                from,
                Dir3::NEG_Y,
                CENTER_Y + 1.5,
                true,
                &SpatialQueryFilter::from_excluded_entities([me]),
                &|e| self.floors.contains(e),
            )
            .map(|hit| from.y - hit.distance)
            .filter(|y| *y > base)
            .unwrap_or(base)
    }

    /// Lo vede qualcuno? Vicino alla camera e davanti a lei.
    fn seen(&self, at: Vec3) -> bool {
        self.eye.is_some_and(|(eye, fwd)| {
            let to = at - eye;
            to.length() < UNSEEN_FAR && to.normalize_or_zero().dot(fwd) > 0.3
        })
    }

    /// Un passo verso `dir`: dritto se libero, altrimenti di lato (45° e 90°, a destra e a
    /// sinistra). Restituisce la direzione presa (nessuna se fermo) e se è passato oltre
    /// l'ostacolo perché bloccato da troppo tempo e non visto.
    #[allow(clippy::too_many_arguments)]
    fn step(
        &self,
        me: Entity,
        at: Vec3,
        dir: Vec2,
        dist: f32,
        stuck: &mut f32,
        ghost: &mut f32,
        dt: f32,
    ) -> (Option<Vec2>, bool) {
        if *ghost > 0.0 {
            *ghost -= dt;
            return (Some(dir), false);
        }
        if !self.blocked(me, at, dir, dist) {
            *stuck = 0.0;
            return (Some(dir), false);
        }
        // Di lato si prova, ma il tempo conta lo stesso: un passo di lato e uno indietro verso la
        // meta facevano oscillare sul posto per sempre (Rosa davanti a casa, `zz-secondarie`).
        *stuck += dt;
        let side = [45.0f32, -45.0, 90.0, -90.0]
            .iter()
            .map(|deg| Vec2::from_angle(deg.to_radians()).rotate(dir))
            .find(|d| !self.blocked(me, at, *d, dist));
        // Bloccato e non visto: passa oltre. Visto, aspetta; ma non per sempre, o la sua giornata
        // (e le storie che lo aspettano) si fermerebbe lì.
        if (*stuck > STUCK_PASS && !self.seen(at)) || *stuck > STUCK_GIVE_UP {
            *stuck = 0.0;
            *ghost = GHOST_TIME;
            return (Some(dir), true);
        }
        (side, false)
    }
}

/// Un compagno segue il giocatore a qualche passo, raggiungendolo se resta indietro.
#[allow(clippy::too_many_arguments)]
fn follow(
    tf: &mut Transform,
    v: &mut Villager,
    vis: &mut Visibility,
    npc: &mut Npc,
    field: &TerrainField,
    piers: &[(Vec2, f32)],
    target: Vec3,
    dt: f32,
) {
    v.following = true;
    v.hidden = false;
    *vis = Visibility::Visible;
    npc.mode = NpcMode::Ready;
    let here = Vec2::new(tf.translation.x, tf.translation.z);
    let goal = target.xz();
    let to = goal - here;
    let dist = to.length();
    let next = if dist > crate::companions::CATCH_UP {
        goal - to.normalize_or_zero() * crate::companions::KEEP
    } else if dist > crate::companions::KEEP {
        here + to.normalize_or_zero()
            * (crate::companions::RUN_SPEED * dt).min(dist - crate::companions::KEEP)
    } else {
        here
    };
    tf.translation = Vec3::new(
        next.x,
        ground_y(field, piers, next.x, next.y) + CENTER_Y,
        next.y,
    );
    if dist > 0.3 {
        let want = Quat::from_rotation_y(yaw_towards(to));
        tf.rotation = tf.rotation.slerp(want, (6.0 * dt).clamp(0.0, 1.0));
    }
}

/// Una guardia corre verso `target` e si ferma a un passo, per colpire.
#[allow(clippy::too_many_arguments)]
fn charge(
    tf: &mut Transform,
    vis: &mut Visibility,
    npc: &mut Npc,
    field: &TerrainField,
    piers: &[(Vec2, f32)],
    target: Vec3,
    dt: f32,
) {
    *vis = Visibility::Visible;
    npc.mode = NpcMode::Ready;
    let here = Vec2::new(tf.translation.x, tf.translation.z);
    let to = target.xz() - here;
    let dist = to.length();
    let next = if dist > crate::guards::STRIKE_KEEP {
        here + to.normalize_or_zero()
            * (crate::guards::RUN * dt).min(dist - crate::guards::STRIKE_KEEP)
    } else {
        here
    };
    tf.translation = Vec3::new(
        next.x,
        ground_y(field, piers, next.x, next.y) + CENTER_Y,
        next.y,
    );
    if dist > 0.3 {
        let want = Quat::from_rotation_y(yaw_towards(to));
        tf.rotation = tf.rotation.slerp(want, (8.0 * dt).clamp(0.0, 1.0));
    }
}

/// Componente di un abitante (routine).
#[derive(Component)]
pub struct Villager {
    def: VillagerDef,
    phase: Phase,
    path: VecDeque<Vec2>,
    placed: bool,
    /// Nascosto (in casa o alla caserma).
    hidden: bool,
    /// Distanza percorsa sull'anello delle mura (guardie di ronda).
    patrol: f32,
    /// Percorso dentro casa (mondo, piedi): ha la precedenza sulla strada.
    indoor: VecDeque<Vec3>,
    /// È già entrato: quando `indoor` finisce si mette a letto.
    entered: bool,
    /// Sta seguendo il giocatore come compagno.
    following: bool,
    /// Appena letto da un salvataggio: la routine riprende da dove era.
    resume: bool,
    /// Sosta alla finestra in corso (apre o chiude gli scuri).
    chore: Option<Chore>,
    /// Posto a cui lo chiama la storia (punto e sguardo): la Sera delle Lanterne (`lanterns.rs`),
    /// Ettore che scende al molo (`awakening.rs`). Finché c'è, vale più della routine.
    called: Option<(Vec2, Vec2)>,
    /// Il posto della storia è appena cambiato: chi è per strada cambia subito direzione.
    recall: bool,
    /// Da quanto (s) non riesce ad avanzare: oltre [`STUCK_PASS`] passa oltre, se nessuno lo vede.
    stuck: f32,
    /// Sta passando attraverso un muro (s rimasti): niente controlli finché non è dall'altra parte.
    ghost: f32,
    /// Secondi che aspetta fermo, guardato dal giocatore (`HAIL_WAIT` al massimo).
    hail: f32,
    /// Guardia in azione: il punto verso cui corre (un bandito, o il giocatore che l'ha
    /// aggredita). Lo decide `guards::guards_act`; finché c'è, vale più della routine.
    defend: Option<Vec3>,
    /// Ha appena smesso di difendere: la routine riparte da dove si trova.
    defended: bool,
    /// Non c'è, in questo punto della storia (`presenza:`/`assenza:`; lo decide `story_presence`).
    away: bool,
}

impl Villager {
    /// È una guardia (non il guardiano del faro, che ha solo la lanterna).
    pub fn is_guard(&self) -> bool {
        self.def.guard && self.def.name != "Ettore"
    }

    /// Una guardia a piedi e sveglia, che può correre in aiuto (non quelle di ronda sulle mura,
    /// né chi riposa alla caserma, né il guardiano del faro).
    pub fn guard_on_foot(&self) -> bool {
        self.is_guard()
            && self.def.wall.is_none()
            && !self.hidden
            && self.phase != Phase::Rest
            && !self.following
    }

    /// Corre verso `at` (o torna alla sua giornata con `None`).
    pub fn set_defend(&mut self, at: Option<Vec3>) {
        if self.defend.is_some() && at.is_none() {
            self.defended = true;
        }
        self.defend = at;
    }
}

/// Stato di un abitante nel salvataggio.
#[derive(Clone, Debug, PartialEq)]
pub struct VillagerSave {
    pub name: String,
    pub phase: String,
    pub hidden: bool,
    pub pos: Vec3,
    pub rot: Quat,
    pub patrol: f32,
}

impl Villager {
    /// Dati della routine per lo stato del pilota automatico: nascosto, tratti di strada e di casa.
    pub fn debug_route(&self) -> (bool, usize, usize) {
        (self.hidden, self.path.len(), self.indoor.len())
    }

    /// Fase della routine (per lo stato del pilota automatico).
    pub fn phase_name(&self) -> String {
        format!("{:?}", self.phase)
    }

    /// È nella passeggiata segreta della sera, e dove va.
    pub fn secret_walk(&self) -> Option<Vec2> {
        (self.phase == Phase::Secret && !self.hidden)
            .then_some(self.def.secret_walk.map(|(.., p, _)| p))
            .flatten()
    }

    /// Sta camminando lungo la strada (non è ancora arrivato).
    pub fn en_route(&self) -> bool {
        !self.path.is_empty()
    }

    /// Sta facendo il gesto alla finestra (animazione `Interact`).
    pub fn interacting(&self) -> bool {
        self.chore.as_ref().is_some_and(|c| c.timer > 0.0)
    }

    pub fn name(&self) -> &str {
        &self.def.name
    }

    /// Va alla Sera delle Lanterne? Le guardie restano al loro turno.
    pub fn joins_festival(&self) -> bool {
        !self.def.guard
    }

    /// È arrivato al posto a cui l'ha chiamato la storia?
    pub fn at_call(&self) -> bool {
        self.phase == Phase::Called
            && !self.hidden
            && self.path.is_empty()
            && self.indoor.is_empty()
    }

    /// Guardia di ronda sulle mura (la sua routine non segue i posti della storia).
    pub fn on_wall_patrol(&self) -> bool {
        self.def.wall.is_some()
    }

    /// I dati letti da `abitanti.txt`.
    pub fn def(&self) -> &VillagerDef {
        &self.def
    }

    /// Non c'è, in questo punto della storia.
    pub fn away(&self) -> bool {
        self.away
    }

    /// Lo toglie dal mondo (o ce lo rimette): al ritorno riparte dal posto giusto per l'ora.
    pub fn set_away(&mut self, away: bool) {
        if self.away != away {
            self.away = away;
            self.placed = false;
            self.path.clear();
            self.indoor.clear();
        }
    }

    /// Il posto a cui lo chiama la storia, se c'è.
    pub fn called(&self) -> Option<(Vec2, Vec2)> {
        self.called
    }

    /// Assegna (o toglie) il posto a cui lo chiama la storia.
    pub fn call_to(&mut self, spot: Option<(Vec2, Vec2)>) {
        if self.called != spot {
            self.recall = true;
        }
        self.called = spot;
    }

    /// Fotografia: chi è a metà di una scala viene considerato già arrivato in fondo al percorso.
    pub fn snapshot(&self, tf: &Transform) -> VillagerSave {
        let pos = self
            .indoor
            .back()
            .map_or(tf.translation, |p| *p + Vec3::Y * CENTER_Y);
        VillagerSave {
            name: self.def.name.clone(),
            phase: format!("{:?}", self.phase),
            hidden: self.hidden,
            pos,
            rot: tf.rotation,
            patrol: self.patrol,
        }
    }

    /// Riprende da un salvataggio; la routine ricalcola il percorso al frame dopo.
    pub fn restore(&mut self, saved: &VillagerSave, tf: &mut Transform) {
        self.phase = match saved.phase.as_str() {
            "Evening" => Phase::Evening,
            "Night" => Phase::Night,
            "Rest" => Phase::Rest,
            "Secret" => Phase::Secret,
            "Called" => Phase::Called,
            _ => Phase::Work,
        };
        self.hidden = saved.hidden;
        self.patrol = saved.patrol;
        self.placed = true;
        self.resume = true;
        self.entered = false;
        self.path.clear();
        self.indoor.clear();
        tf.translation = saved.pos;
        tf.rotation = saved.rot;
    }
}

/// Inventario di un abitante: le chiavi che porta con sé.
#[derive(Component, Default, Debug)]
pub struct NpcInventory {
    pub keys: Vec<String>,
}

impl NpcInventory {
    #[cfg(test)]
    pub fn has(&self, key: &str) -> bool {
        self.keys.iter().any(|k| k == key)
    }

    /// Ha la chiave di questa casa? Come `has(&home.key())`, senza allocare.
    pub fn opens(&self, home: &crate::world_props::HomeEntry) -> bool {
        self.keys.iter().any(|k| home.key_is(k))
    }

    fn of(def: &VillagerDef) -> Self {
        let mut keys: Vec<String> = def
            .home
            .iter()
            .map(|(kind, n, _)| format!("{kind} {n}"))
            .collect();
        keys.extend(def.extra_keys.iter().cloned());
        Self { keys }
    }
}

/// Lanterna di una guardia (accesa di notte).
#[derive(Component)]
pub struct GuardLantern;

/// Lancia e lanterna: si posano quando la guardia va a letto.
#[derive(Component)]
pub struct GuardGear;

/// Lancia impugnata: sta dritta davanti alla mano, come un bastone da passeggio.
#[derive(Component)]
pub struct HandSpear;

/// Lancia a tracolla sulla schiena: la guardia la porta così mentre parla, al posto di quella in
/// mano che gesticolando finiva puntata in faccia al giocatore (segnalazione 2026-11-19_20-49-02).
#[derive(Component)]
pub struct BackSpear;

type GearItem = (
    Entity,
    &'static mut Visibility,
    Has<HandSpear>,
    Has<BackSpear>,
);
type GearOnly = (With<GuardGear>, Without<Villager>);

/// Turni delle guardie (ore di gioco, fine esclusa; il terzo attraversa la mezzanotte).
const SHIFTS: [(f32, f32); 3] = [(6.0, 14.0), (14.0, 22.0), (22.0, 30.0)];
/// Anticipo (h) con cui il cambio turno raggiunge il posto: la caserma sta fuori dal cancello nord: la camminata fino a Porta Sud dura ~45 min.
const SHIFT_EARLY: f32 = 1.0;

/// La guardia del turno `shift` (1..=3) è in servizio a quest'ora?
pub fn on_duty(shift: u8, hour: f32) -> bool {
    let (a, b) = SHIFTS[(shift as usize).clamp(1, 3) - 1];
    let a = a - SHIFT_EARLY;
    (a..b).contains(&hour) || (a..b).contains(&(hour + 24.0))
}

fn desired_phase(def: &VillagerDef, hour: f32, shelter: bool) -> Phase {
    if def.guard {
        return match def.shift {
            Some(t) if !on_duty(t, hour) => Phase::Rest,
            Some(_) => Phase::Work,
            // Guardia senza turno (il guardiano del faro): segue i suoi orari e non si ripara.
            None => phase_by_hours(def.hours, hour),
        };
    }
    // Con pioggia o neve forti gli abitanti si riparano in casa.
    if shelter {
        return Phase::Night;
    }
    match (phase_by_hours(def.hours, hour), def.secret_walk) {
        (Phase::Evening, Some((from, to, ..))) if (from..to).contains(&hour) => Phase::Secret,
        (phase, _) => phase,
    }
}

/// Fase secondo gli orari `(inizio, fine, notte)`; fine e notte possono superare le 24
/// (lavoro di notte: `17 31 31` = dalle 17 alle 7 del mattino dopo).
fn phase_by_hours((start, end, night): (f32, f32, f32), hour: f32) -> Phase {
    // Ora riportata nella giornata che comincia all'inizio del lavoro.
    let h = if hour >= start { hour } else { hour + 24.0 };
    if h < end {
        Phase::Work
    } else if h < night {
        Phase::Evening
    } else {
        Phase::Night
    }
}

/// Posto di una guardia di cancello: subito oltre la punta dell'anta aperta (che si apre verso
/// l'interno lungo il lato del vano), ai bordi della strada; un posto diverso per ogni turno.
pub fn gate_post(gate: &crate::village::Gate, shift: u8) -> (Vec2, Vec2) {
    let (lateral, dist) = match shift {
        1 => (-1.5, 3.2),
        2 => (1.5, 3.2),
        _ => (-1.5, 4.6),
    };
    (
        gate.pos + gate.inward * dist + gate.tangent * lateral,
        -gate.inward,
    )
}

/// Distanza lungo l'anello (nei due versi) fra le ascisse `a` e `b` di un giro lungo `length`.
fn loop_gap(a: f32, b: f32, length: f32) -> f32 {
    let d = (a - b).rem_euclid(length);
    d.min(length - d)
}

/// Posizione iniziale sull'anello di una guardia di ronda (frazione del giro).
fn patrol_start(wall: &str) -> f32 {
    match wall {
        "nord" => 0.0,
        "est" => 0.25,
        "sud" => 0.5,
        _ => 0.75,
    }
}

fn spot(
    def: &VillagerDef,
    called: Option<(Vec2, Vec2)>,
    phase: Phase,
    info: &VillageInfo,
) -> (Vec2, Vec2) {
    match phase {
        Phase::Called => called.or(def.evening).unwrap_or((info.spec.plaza, Vec2::Y)),
        Phase::Evening => def.evening.unwrap_or(def.work),
        Phase::Secret => def
            .secret_walk
            .map_or(def.evening.unwrap_or(def.work), |(.., p, look)| (p, look)),
        Phase::Rest => info.barracks.map_or(def.work, |(door, out)| (door, -out)),
        _ => {
            if let (Some(name), Some(shift)) = (&def.gate, def.shift)
                && let Some(g) = info
                    .gates
                    .iter()
                    .find(|g| g.name.eq_ignore_ascii_case(name))
            {
                return gate_post(g, shift);
            }
            def.work
        }
    }
}

/// Direzione (yaw) perché il davanti (-Z locale) guardi verso `d`.
/// Chi guarda verso `ahead` vede arrivare chi sta a `to` da lui (davanti o di lato, non alle spalle).
fn sees_coming(ahead: Vec2, to: Vec2) -> bool {
    ahead.normalize_or_zero().dot(to.normalize_or_zero()) > 0.2
}

fn yaw_towards(d: Vec2) -> f32 {
    (-d.x).atan2(-d.y)
}

/// Crea gli abitanti (chiamata da `scene::spawn_world`, rifatta a ogni reset).
pub fn spawn_villagers(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    asset_server: &AssetServer,
) {
    for def in load_defs() {
        spawn_villager(commands, meshes, materials, asset_server, def);
    }
}

/// La scheda di un abitante dell'isola che viaggia con te (un compagno sul continente): stesso aspetto
/// e stessa voce, ma il suo posto è `post` (l'approdo), a ogni ora; niente casa, turni o negozio.
pub fn traveler_def(name: &str, post: (Vec2, Vec2)) -> Option<VillagerDef> {
    let mut def = parse(include_str!("../assets/world/abitanti.txt"))
        .into_iter()
        .find(|d| d.name == name)?;
    def.work = post;
    def.evening = None;
    def.home = None;
    def.secret_walk = None;
    def.gate = None;
    def.shift = None;
    def.wall = None;
    def.shop = None;
    def.extra_keys.clear();
    def.hours = (0.0, 24.0, 24.0);
    Some(def)
}

/// Crea un abitante dalla sua scheda (anche fuori dalla sua regione: un compagno in viaggio).
pub fn spawn_villager(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    asset_server: &AssetServer,
    def: VillagerDef,
) -> Entity {
    let steel = materials.add(StandardMaterial {
        base_color: Color::srgb(0.55, 0.56, 0.6),
        metallic: 0.5,
        perceptual_roughness: 0.5,
        ..default()
    });
    let wood = materials.add(StandardMaterial {
        base_color: Color::srgb(0.4, 0.27, 0.15),
        perceptual_roughness: 0.85,
        ..default()
    });
    let persona = crate::ai::persona::load(&def.name);
    let lines: Vec<&'static str> = persona
        .greeting
        .iter()
        .map(|l| &*Box::leak(l.clone().into_boxed_str()))
        .collect();
    let lines: &'static [&'static str] = Box::leak(lines.into_boxed_slice());
    let name: &'static str = Box::leak(def.name.clone().into_boxed_str());
    let model = def.model.clone();
    let (pos, look) = def.work;
    let guard = def.guard;
    let shop_key: Option<&'static str> = def.shop.clone().map(|k| &*Box::leak(k.into_boxed_str()));
    let lantern_mesh = meshes.add(Cuboid::new(0.14, 0.2, 0.14));
    let lantern_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.8, 0.45),
        emissive: LinearRgba::rgb(0.2, 0.12, 0.03),
        ..default()
    });
    let spear = meshes.add(Cylinder::new(0.03, 2.5));
    let spear_tip = meshes.add(Cone::new(0.07, 0.25));
    commands
        .spawn((
            SceneNode,
            Npc {
                name,
                mode: NpcMode::Ready,
                lines,
                shop: shop_key,
            },
            Interactable {
                prompt: "[E] Parla".to_string(),
                range: 3.0,
                aim: Some(0.5),
                use_from: None,
            },
            crate::hud::NameAnchor(1.3),
            NpcInventory::of(&def),
            Villager {
                def,
                phase: Phase::Work,
                path: VecDeque::new(),
                placed: false,
                hidden: false,
                patrol: 0.0,
                indoor: VecDeque::new(),
                entered: false,
                following: false,
                resume: false,
                chore: None,
                called: None,
                recall: false,
                stuck: 0.0,
                ghost: 0.0,
                hail: 0.0,
                defend: None,
                defended: false,
                away: false,
            },
            RigidBody::Kinematic,
            Collider::capsule(0.35, 1.0),
            Transform::from_xyz(pos.x, CENTER_Y, pos.y)
                .with_rotation(Quat::from_rotation_y(yaw_towards(look))),
            Visibility::default(),
        ))
        .with_children(|c| {
            crate::figure::spawn_character_with_id(c, asset_server, &model, Some(name));
            if guard {
                // Lancia nella destra: l'asse dell'osso `hand_r` punta verso le dita (in basso a riposo).
                // Nella destra: la posa la sistema `upright_spears` a ogni fotogramma.
                c.spawn((
                    GuardGear,
                    HandSpear,
                    crate::figure::AttachToHand { right: true },
                    Transform::default(),
                    Visibility::default(),
                ))
                .with_children(|s| {
                    s.spawn((Mesh3d(spear.clone()), MeshMaterial3d(wood.clone())));
                    s.spawn((
                        Mesh3d(spear_tip.clone()),
                        MeshMaterial3d(steel.clone()),
                        Transform::from_xyz(0.0, 1.38, 0.0),
                    ));
                });
                // A tracolla, in diagonale dietro la schiena con la punta in alto a destra.
                c.spawn((
                    GuardGear,
                    BackSpear,
                    crate::figure::AttachToBack,
                    Transform::from_xyz(0.0, 0.45, 0.2).with_rotation(Quat::from_rotation_z(-0.5)),
                    Visibility::Hidden,
                ))
                .with_children(|s| {
                    s.spawn((Mesh3d(spear.clone()), MeshMaterial3d(wood.clone())));
                    s.spawn((
                        Mesh3d(spear_tip.clone()),
                        MeshMaterial3d(steel.clone()),
                        Transform::from_xyz(0.0, 1.38, 0.0),
                    ));
                });
                c.spawn((
                    GuardLantern,
                    GuardGear,
                    crate::figure::AttachToHand { right: false },
                    Mesh3d(lantern_mesh.clone()),
                    MeshMaterial3d(lantern_mat.clone()),
                    PointLight {
                        color: Color::srgb(1.0, 0.8, 0.5),
                        intensity: 0.0,
                        range: 9.0,
                        shadow_maps_enabled: false,
                        ..default()
                    },
                    crate::graphics::ShadowWanted::default(),
                    Transform::from_xyz(0.0, 0.26, 0.0),
                ));
            }
        })
        .id()
}

/// Grafo delle strade per camminare lungo di esse.
pub struct RoadGraph {
    nodes: Vec<Vec2>,
    edges: Vec<Vec<usize>>,
}

/// Ingombro che le strade aggirano: (centro, raggio) dei pozzi (segnalazione 2026-11-27_12-58-46,
/// gli abitanti passavano attraverso il pozzo della piazza).
pub fn road_obstacles(items: &[crate::debug_place::Placement]) -> Vec<(Vec2, f32)> {
    items
        .iter()
        .filter(|p| p.kind == "pozzo")
        .flat_map(|p| p.points.iter().map(|q| (*q, WELL_RADIUS)))
        .collect()
}

/// Raggio del pozzo (2,4 × 2,4 m, mezza diagonale) più il margine di una spalla.
const WELL_RADIUS: f32 = 1.75 + 0.35;

impl RoadGraph {
    #[cfg(test)]
    fn build(roads: &[Road]) -> Self {
        Self::build_around(roads, &[])
    }

    /// Come `build`, con i percorsi che girano attorno agli `obstacles` (centro, raggio).
    fn build_around(roads: &[Road], obstacles: &[(Vec2, f32)]) -> Self {
        let mut nodes: Vec<Vec2> = Vec::new();
        let mut road_nodes: Vec<Vec<usize>> = Vec::new();
        // Le piazze (strade larghissime): un nodo al centro, collegato a ogni strada che ci arriva.
        let plazas: Vec<(usize, f32)> = roads
            .iter()
            .filter(|r| r.width >= 8.0 && !r.pts.is_empty())
            .map(|r| {
                nodes.push(r.pts[0]);
                (nodes.len() - 1, r.width / 2.0 + 1.0)
            })
            .collect();
        for r in roads.iter().filter(|r| r.width < 8.0) {
            let ids: Vec<usize> = r
                .pts
                .iter()
                .map(|p| {
                    nodes.push(*p);
                    nodes.len() - 1
                })
                .collect();
            road_nodes.push(ids);
        }
        let mut edges = vec![Vec::new(); nodes.len()];
        let link = |a: usize, b: usize, edges: &mut Vec<Vec<usize>>| {
            edges[a].push(b);
            edges[b].push(a);
        };
        for ids in &road_nodes {
            for w in ids.windows(2) {
                link(w[0], w[1], &mut edges);
            }
        }
        // Strade diverse che si toccano (entro 2,5 m): collegate.
        for i in 0..nodes.len() {
            for j in (i + 1)..nodes.len() {
                if nodes[i].distance(nodes[j]) < 2.5 && !edges[i].contains(&j) {
                    link(i, j, &mut edges);
                }
            }
        }
        // Incroci a T: una strada che finisce a metà di un'altra si collega ai due capi del tratto.
        // Senza, interi pezzi di strada restavano isolati e chi partiva da lì andava dritto alla
        // meta, attraverso le mura (la sera di Agnese, copione `vita-paese`).
        let ends: Vec<usize> = road_nodes
            .iter()
            .flat_map(|ids| [ids[0], ids[ids.len() - 1]])
            .collect();
        for &e in &ends {
            for (k, ids) in road_nodes.iter().enumerate() {
                if road_nodes[k].contains(&e) {
                    continue;
                }
                for w in ids.windows(2) {
                    let (a, b) = (nodes[w[0]], nodes[w[1]]);
                    let ab = b - a;
                    let t =
                        ((nodes[e] - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                    if nodes[e].distance(a + ab * t) < 2.5 {
                        for n in [w[0], w[1]] {
                            if !edges[e].contains(&n) {
                                link(e, n, &mut edges);
                            }
                        }
                    }
                }
            }
        }
        for &(c, reach) in &plazas {
            for i in 0..nodes.len() {
                if i != c && nodes[i].distance(nodes[c]) <= reach && !edges[c].contains(&i) {
                    link(c, i, &mut edges);
                }
            }
        }
        let mut g = Self { nodes, edges };
        for &(c, r) in obstacles {
            g.detour(c, r);
        }
        g
    }

    /// Toglie i nodi dentro il cerchio (c, r) e i tratti che lo attraversano; al loro posto un anello
    /// di nodi poco fuori, collegato ai vicini rimasti: chi passa di lì gira attorno.
    fn detour(&mut self, c: Vec2, r: f32) {
        const SIDES: usize = 8;
        // Gli spigoli dell'ottagono restano fuori dal cerchio.
        let ring_r = r / (std::f32::consts::PI / SIDES as f32).cos() + 0.05;
        let crosses = |a: Vec2, b: Vec2| {
            let ab = b - a;
            let t = ((c - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
            c.distance(a + ab * t) < r
        };
        let inside: Vec<bool> = self.nodes.iter().map(|n| n.distance(c) < r).collect();
        if !inside.iter().any(|i| *i)
            && !(0..self.nodes.len()).any(|u| {
                self.edges[u]
                    .iter()
                    .any(|&v| crosses(self.nodes[u], self.nodes[v]))
            })
        {
            return;
        }
        let first = self.nodes.len();
        for k in 0..SIDES {
            let a = k as f32 / SIDES as f32 * std::f32::consts::TAU;
            self.nodes.push(c + Vec2::new(a.cos(), a.sin()) * ring_r);
            self.edges.push(Vec::new());
        }
        let ring: Vec<usize> = (first..first + SIDES).collect();
        for k in 0..SIDES {
            let (a, b) = (ring[k], ring[(k + 1) % SIDES]);
            self.edges[a].push(b);
            self.edges[b].push(a);
        }
        // Nodi da agganciare all'anello: chi era collegato a un nodo dentro o lungo un tratto che
        // attraversava il cerchio.
        let mut hook: Vec<usize> = Vec::new();
        for u in 0..first {
            let mut keep = Vec::new();
            for &v in &self.edges[u] {
                if inside[u] || inside[v] || crosses(self.nodes[u], self.nodes[v]) {
                    if !inside[u] {
                        hook.push(u);
                    }
                } else {
                    keep.push(v);
                }
            }
            self.edges[u] = keep;
        }
        hook.sort_unstable();
        hook.dedup();
        for u in hook {
            let p = self.nodes[u];
            // I nodi dell'anello raggiungibili in linea retta senza tagliare il cerchio.
            let mut near: Vec<usize> = ring
                .iter()
                .copied()
                .filter(|&k| !crosses(p, self.nodes[k] + (p - self.nodes[k]) * 0.02))
                .collect();
            near.sort_by(|a, b| {
                p.distance(self.nodes[*a])
                    .total_cmp(&p.distance(self.nodes[*b]))
            });
            for k in near.into_iter().take(2) {
                self.edges[u].push(k);
                self.edges[k].push(u);
            }
        }
        // Via i nodi dentro il cerchio, rinumerando gli altri.
        let mut map = vec![usize::MAX; self.nodes.len()];
        let mut nodes = Vec::new();
        for (i, n) in self.nodes.iter().enumerate() {
            if i >= first || !inside[i] {
                map[i] = nodes.len();
                nodes.push(*n);
            }
        }
        let edges = (0..self.nodes.len())
            .filter(|i| map[*i] != usize::MAX)
            .map(|i| {
                self.edges[i]
                    .iter()
                    .filter(|v| map[**v] != usize::MAX)
                    .map(|v| map[*v])
                    .collect()
            })
            .collect();
        self.nodes = nodes;
        self.edges = edges;
    }

    /// Per ogni nodo, il numero del gruppo di nodi collegati fra loro a cui appartiene (per i test).
    #[cfg(test)]
    fn groups(&self) -> Vec<usize> {
        let mut group = vec![usize::MAX; self.nodes.len()];
        for start in 0..self.nodes.len() {
            if group[start] != usize::MAX {
                continue;
            }
            let mut stack = vec![start];
            while let Some(u) = stack.pop() {
                if group[u] != usize::MAX {
                    continue;
                }
                group[u] = start;
                stack.extend(self.edges[u].iter().copied());
            }
        }
        group
    }

    fn nearest(&self, p: Vec2) -> Option<usize> {
        (0..self.nodes.len()).min_by(|a, b| {
            self.nodes[*a]
                .distance(p)
                .total_cmp(&self.nodes[*b].distance(p))
        })
    }

    /// Percorso da `a` a `b` lungo le strade (Dijkstra); il punto iniziale non è incluso.
    fn route(&self, a: Vec2, b: Vec2) -> VecDeque<Vec2> {
        let (Some(s), Some(g)) = (self.nearest(a), self.nearest(b)) else {
            return VecDeque::from([b]);
        };
        let n = self.nodes.len();
        let mut dist = vec![f32::MAX; n];
        let mut prev = vec![usize::MAX; n];
        let mut done = vec![false; n];
        dist[s] = 0.0;
        for _ in 0..n {
            let Some(u) = (0..n)
                .filter(|i| !done[*i] && dist[*i] < f32::MAX)
                .min_by(|x, y| dist[*x].total_cmp(&dist[*y]))
            else {
                break;
            };
            done[u] = true;
            if u == g {
                break;
            }
            for &v in &self.edges[u] {
                let nd = dist[u] + self.nodes[u].distance(self.nodes[v]);
                if nd < dist[v] {
                    dist[v] = nd;
                    prev[v] = u;
                }
            }
        }
        let mut path = VecDeque::from([b]);
        let mut cur = g;
        while cur != usize::MAX && cur != s {
            path.push_front(self.nodes[cur]);
            cur = prev[cur];
        }
        path.push_front(self.nodes[s]);
        path
    }
}

/// Percorso sulle strade del paese da `a` a `b`, per il pilota automatico (`vai`): una tappa per
/// incrocio e `b` in fondo. Se uno dei due punti è lontano dalle strade (oltre 15 m) o sono vicini
/// fra loro (meno di 10 m), si va dritti: solo `b`.
pub fn road_route(
    info: &crate::village::VillageInfo,
    items: &[crate::debug_place::Placement],
    a: Vec2,
    b: Vec2,
) -> VecDeque<Vec2> {
    if info.spec.roads.is_empty() || a.distance(b) < 10.0 {
        return VecDeque::from([b]);
    }
    let graph = RoadGraph::build_around(&info.spec.roads, &road_obstacles(items));
    let near = |p: Vec2| {
        graph
            .nearest(p)
            .is_some_and(|i| graph.nodes[i].distance(p) < 15.0)
    };
    if !near(a) || !near(b) {
        return VecDeque::from([b]);
    }
    graph.route(a, b)
}

/// Quota del piano di un molo se (x, z) ne cade nell'impronta (ponte: x ±1,2, z da -2 a 12).
#[cfg(test)]
fn pier_deck_at(items: &[crate::debug_place::Placement], x: f32, z: f32) -> Option<f32> {
    deck_on(&pier_points(items), x, z)
}

/// Punti e rotazioni dei moli (piazzamenti `molo`), nell'ordine dei piazzamenti.
fn pier_points(items: &[crate::debug_place::Placement]) -> Vec<(Vec2, f32)> {
    items
        .iter()
        .filter(|p| p.kind == "molo")
        .flat_map(|pl| pl.points.iter().enumerate().map(|(j, &p)| (p, pl.yaw(j))))
        .collect()
}

/// Piano del molo sotto (x, z), dai punti già raccolti da `pier_points`.
fn deck_on(piers: &[(Vec2, f32)], x: f32, z: f32) -> Option<f32> {
    for &(p, yaw) in piers {
        let d = Vec3::new(x - p.x, 0.0, z - p.y);
        let l = Quat::from_rotation_y(-yaw) * d;
        if l.x.abs() <= 1.2 && (-2.0..=12.0).contains(&l.z) {
            return Some(crate::terrain::SEA_LEVEL + crate::buildings::PIER_DECK_TOP);
        }
    }
    None
}

/// Quota del suolo: terreno, o piano del molo se più alto.
fn ground_y(field: &TerrainField, piers: &[(Vec2, f32)], x: f32, z: f32) -> f32 {
    let g = field.height_at(x, z);
    deck_on(piers, x, z).map_or(g, |d| d.max(g))
}

/// Spegne il collider dell'abitante, se non lo è già (`off` segue lo stato dentro il frame).
fn disable_collider(commands: &mut Commands, entity: Entity, off: &mut bool) {
    if !*off {
        commands.entity(entity).insert(ColliderDisabled);
        *off = true;
    }
}

/// Riaccende il collider dell'abitante, se era spento.
fn enable_collider(commands: &mut Commands, entity: Entity, off: &mut bool) {
    if *off {
        commands.entity(entity).remove::<ColliderDisabled>();
        *off = false;
    }
}

/// Letto di un abitante: serve la chiave di casa, altrimenti non può entrare.
struct HomeRef<'a> {
    door: Vec2,
    bed: &'a crate::world_props::HomeBed,
    windows: &'a [crate::world_props::HomeWindow],
}

/// Sosta alla finestra più vicina al letto, se ce n'è una sullo stesso piano.
fn window_chore(h: &HomeRef, open: bool) -> Option<Chore> {
    let w = &h.windows[crate::world_props::HomeWindow::pick(h.windows, h.bed)?];
    Some(Chore {
        stand: w.stand,
        face: w.face,
        state: w.state?,
        open,
        timer: 0.0,
        fire: false,
        done: false,
    })
}

fn home_of<'a>(
    def: &VillagerDef,
    keys: &NpcInventory,
    homes: &'a crate::world_props::Homes,
) -> Option<HomeRef<'a>> {
    let (kind, n, bed) = def.home.as_ref()?;
    let home = homes.find(kind, *n)?;
    keys.opens(home).then_some(())?;
    Some(HomeRef {
        door: home.door,
        bed: home.beds.get(*bed)?,
        windows: &home.windows,
    })
}

/// Mette l'abitante a letto, supino con la testa verso la testata.
fn lie_in_bed(tf: &mut Transform, pos: Vec3, head: Vec3) {
    tf.translation = pos + Vec3::Y * 0.18;
    tf.rotation = Quat::from_rotation_y(head.x.atan2(head.z))
        * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
}

/// Sistema: le lanterne delle guardie vogliono l'ombra, così la luce non attraversa i muri; quali la
/// fanno davvero (le più vicine) lo decide `graphics::budget_point_shadows`.
pub fn lantern_shadows(
    mut lanterns: Query<&mut crate::graphics::ShadowWanted, With<GuardLantern>>,
    settings: Res<crate::audio::AudioSettings>,
) {
    for mut want in &mut lanterns {
        want.set(settings.gfx.small_shadows);
    }
}

/// Sistema: routine degli abitanti (posto di giorno, piazza la sera, a letto di notte) e lanterne delle guardie.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn villager_routine(
    mut commands: Commands,
    time: Res<Time>,
    (clock, weather): (Res<GameClock>, Res<crate::weather::WeatherState>),
    field: Option<Res<TerrainField>>,
    dbg: Res<crate::debug_place::DebugPlace>,
    info: Res<VillageInfo>,
    dialog: Res<DialogState>,
    chat: Res<crate::ai::AiChat>,
    app_state: Res<State<crate::AppState>>,
    homes: Res<crate::world_props::Homes>,
    parents: Query<&ChildOf>,
    (mut graph, mut pier_cache): (Local<Option<RoadGraph>>, Local<Option<Vec<(Vec2, f32)>>>),
    mut q: Query<(
        Entity,
        &mut Transform,
        &mut Npc,
        &NpcInventory,
        &mut Villager,
        &mut Visibility,
        Has<crate::companions::Companion>,
        Has<ColliderDisabled>,
    )>,
    mut lanterns: Query<(Entity, &mut PointLight), With<GuardLantern>>,
    mut gear: Query<GearItem, GearOnly>,
    (players, spatial, walls, floors, cameras): (
        Query<&GlobalTransform, With<crate::player::Player>>,
        SpatialQuery,
        Query<(), WallFilter>,
        Query<(), With<crate::scene::Ground>>,
        Query<&GlobalTransform, With<Camera3d>>,
    ),
) {
    let Some(field) = field else {
        return;
    };
    let eye = cameras
        .iter()
        .next()
        .map(|c| (c.translation(), *c.forward()));
    let walk = Walk {
        spatial: &spatial,
        walls: &walls,
        floors: &floors,
        eye,
    };
    // Il grafo è quello del paese della regione corrente: cambiando regione (o piazzamenti) si
    // rifà. Prima restava quello dell'isola, e a Fontebruma ogni percorso partiva verso le strade di
    // Fontevivo, fuori da Porta Sud (Atto I, ADR 0076).
    if info.is_changed() || dbg.is_changed() {
        *graph = None;
    }
    if graph.is_none() && !info.spec.roads.is_empty() {
        *graph = Some(RoadGraph::build_around(
            &info.spec.roads,
            &road_obstacles(&dbg.items),
        ));
    }
    // I moli si raccolgono una volta sola, e di nuovo solo se i piazzamenti cambiano (ADR 0056).
    if pier_cache.is_none() || dbg.is_changed() {
        *pier_cache = Some(pier_points(&dbg.items));
    }
    let piers = pier_cache.as_deref().unwrap_or_default();
    let dt = time.delta_secs();
    let hour = clock.hour;
    // Lanterne accese di notte, spente per chi dorme.
    let dark = clock.guard_lanterns_on();
    for (entity, mut l) in &mut lanterns {
        let asleep = parents
            .iter_ancestors(entity)
            .any(|a| q.get(a).is_ok_and(|(.., v, _, _, _)| v.hidden));
        let target = if dark && !asleep { 60_000.0 } else { 0.0 };
        l.intensity += (target - l.intensity) * (dt * 2.0).min(1.0);
    }
    for (entity, mut vis, in_hand, on_back) in &mut gear {
        let asleep = parents
            .iter_ancestors(entity)
            .any(|a| q.get(a).is_ok_and(|(.., v, _, _, _)| v.hidden));
        // Le lanterne si portano soltanto al buio: di giorno restano riposte.
        let stowed = lanterns.contains(entity) && !dark;
        // Parlando la lancia passa sulla schiena.
        let talking = (in_hand || on_back)
            && parents.iter_ancestors(entity).any(|a| {
                (dialog.open && dialog.speaker_entity == Some(a))
                    || (*app_state.get() == crate::AppState::Chat
                        && q.get(a).is_ok_and(|(_, _, n, ..)| chat.npc_name == n.name))
            });
        let swapped = (in_hand && talking) || (on_back && !talking);
        let wanted = if asleep || stowed || swapped {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        if *vis != wanted {
            *vis = wanted;
        }
    }
    let player = players.single().ok().map(|p| p.translation());
    for (entity, mut tf, mut npc, keys, mut v, mut vis, companion, collider_off) in &mut q {
        // `ColliderDisabled` si aggiunge o si toglie solo quando lo stato cambia davvero: prima
        // ogni abitante in cammino lo reinseriva a ogni frame (ADR 0056).
        let mut collider_off = collider_off;
        // Un compagno lascia la sua giornata e segue il giocatore (ADR 0049); quando torna a casa
        // si rimette al posto giusto per l'ora.
        if companion && let Some(target) = player {
            follow(
                &mut tf, &mut v, &mut vis, &mut npc, &field, piers, target, dt,
            );
            // Dietro al giocatore anche dentro le case: sul pavimento, non sul terreno di sotto.
            let base = tf.translation.y - CENTER_Y;
            tf.translation.y = walk.floor(entity, tf.translation, base) + CENTER_Y;
            continue;
        }
        if v.following {
            v.following = false;
            v.placed = false;
        }
        // Chi in questo punto della storia non c'è resta fuori dal mondo, senza collider.
        if v.away {
            v.hidden = true;
            npc.mode = NpcMode::Busy;
            disable_collider(&mut commands, entity, &mut collider_off);
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            continue;
        }
        // Chi passa per un evento col suo meteo (il mercante del sale sotto la pioggia) non cerca
        // riparo: è lì proprio per quel tempo (ADR 0079).
        let shelter = weather.shelter && v.def.presence_weather.is_none();
        let want = if v.called.is_some() && !shelter {
            Phase::Called
        } else {
            desired_phase(&v.def, hour, shelter)
        };
        // Chiamato altrove (o lasciato libero) mentre era per strada: non finisce il percorso vecchio,
        // riparte da qui verso il posto nuovo. La fase finta fa scattare il cambio di fase qui sotto.
        if std::mem::take(&mut v.recall)
            && v.placed
            && !v.hidden
            && v.indoor.is_empty()
            && v.def.wall.is_none()
            && (v.phase == Phase::Called || want == Phase::Called)
        {
            v.path.clear();
            v.phase = if matches!(want, Phase::Night | Phase::Rest) {
                Phase::Work
            } else {
                Phase::Night
            };
        }
        // Una guardia in azione corre verso il bandito (o verso chi l'ha aggredita); quando smette,
        // la sua giornata riparte da dove si trova (stesso trucco del cambio di fase qui sopra).
        if let Some(target) = v.defend {
            charge(&mut tf, &mut vis, &mut npc, &field, piers, target, dt);
            v.path.clear();
            continue;
        }
        if std::mem::take(&mut v.defended) {
            v.path.clear();
            v.phase = if matches!(want, Phase::Night | Phase::Rest) {
                Phase::Work
            } else {
                Phase::Night
            };
        }
        let here = Vec2::new(tf.translation.x, tf.translation.z);
        // Guardie di ronda: percorrono l'anello delle mura senza fermarsi, salvo quando parlano.
        // Hanno un turno: a fine turno entrano nella torre più vicina sul loro cammino e vanno a
        // riposare (a letto alla caserma, se ne hanno uno); a inizio turno escono da una torre.
        if let Some(wall) = v.def.wall.clone() {
            if info.patrol.len() < 2 {
                *vis = Visibility::Hidden;
                continue;
            }
            let length = crate::village::loop_length(&info.patrol);
            let on_duty = want == Phase::Work;
            let home = if homes.built {
                home_of(&v.def, keys, &homes)
            } else {
                None
            };
            let rest = |v: &mut Villager,
                        tf: &mut Transform,
                        vis: &mut Visibility,
                        npc: &mut Npc,
                        commands: &mut Commands,
                        collider_off: &mut bool| {
                v.hidden = true;
                v.phase = Phase::Rest;
                npc.mode = NpcMode::Busy;
                disable_collider(commands, entity, collider_off);
                match &home {
                    Some(h) => {
                        lie_in_bed(tf, h.bed.pos, h.bed.head);
                        *vis = Visibility::Inherited;
                    }
                    None => *vis = Visibility::Hidden,
                }
            };
            if !v.placed {
                v.placed = true;
                v.patrol = patrol_start(&wall) * length;
                *vis = Visibility::Inherited;
                v.phase = Phase::Work;
                if !on_duty {
                    rest(
                        &mut v,
                        &mut tf,
                        &mut vis,
                        &mut npc,
                        &mut commands,
                        &mut collider_off,
                    );
                    continue;
                }
            }
            if v.hidden {
                if !on_duty {
                    continue;
                }
                // Inizio turno: esce dalla torre più vicina al suo tratto di mura.
                let start = patrol_start(&wall) * length;
                v.patrol = info
                    .tower_stops
                    .iter()
                    .copied()
                    .min_by(|a, b| {
                        loop_gap(*a, start, length).total_cmp(&loop_gap(*b, start, length))
                    })
                    .unwrap_or(start);
                v.hidden = false;
                v.phase = Phase::Work;
                *vis = Visibility::Inherited;
                npc.mode = NpcMode::Ready;
                enable_collider(&mut commands, entity, &mut collider_off);
                tf.rotation = Quat::IDENTITY;
                info!("[VILLAGERS] {} inizia il turno sulle mura", v.def.name);
            } else if !on_duty {
                // Fine turno: appena arriva a una torre ci entra.
                let at_tower = info
                    .tower_stops
                    .iter()
                    .any(|s| loop_gap(*s, v.patrol, length) < 0.6);
                if at_tower {
                    info!(
                        "[VILLAGERS] {} finisce il turno ed entra nella torre",
                        v.def.name
                    );
                    rest(
                        &mut v,
                        &mut tf,
                        &mut vis,
                        &mut npc,
                        &mut commands,
                        &mut collider_off,
                    );
                    continue;
                }
            }
            // Si ferma anche mentre si chiacchiera con la IA (stato Chat), non solo nel dialogo scritto.
            let chatting = *app_state.get() == crate::AppState::Chat && chat.npc_name == v.def.name;
            let talking = (dialog.open && dialog.speaker_entity == Some(entity)) || chatting;
            // Chi si avvicina guardandola fa fermare la ronda: la guardia si volta e aspetta che le
            // si parli (prima continuava a camminare e usciva subito dalla portata del dialogo).
            // Basta che ti veda arrivare (le sei davanti) o che tu la guardi: prima si voltava verso
            // chiunque le arrivasse vicino, anche alle spalle, e il taccuino della Guardia Mario
            // (ADR 0055) non si poteva sfilare.
            let aimed = eye.is_some_and(|(o, f)| {
                let to = tf.translation + Vec3::Y * 0.3 - o;
                let along = to.dot(f);
                along > 0.0 && (to - f * along).length() < HAIL_AIM
            });
            let ahead = (tf.rotation * Vec3::NEG_Z).xz();
            let greeted = player
                .filter(|pp| pp.distance(tf.translation) < PATROL_STOP)
                .filter(|pp| aimed || sees_coming(ahead, (*pp - tf.translation).xz()));
            if !talking && greeted.is_none() {
                v.patrol = (v.patrol + PATROL_SPEED * dt).rem_euclid(length);
            }
            let (p, dir) = crate::village::point_on_loop(&info.patrol, v.patrol);
            tf.translation = p + Vec3::Y * CENTER_Y;
            if let Some(pp) = greeted.filter(|_| !talking) {
                let to = (pp - tf.translation).xz();
                let want_rot = Quat::from_rotation_y(yaw_towards(to));
                tf.rotation = tf.rotation.slerp(want_rot, (6.0 * dt).clamp(0.0, 1.0));
            } else if !talking {
                let want_rot = Quat::from_rotation_y(yaw_towards(dir));
                tf.rotation = tf.rotation.slerp(want_rot, (6.0 * dt).clamp(0.0, 1.0));
            }
            continue;
        }
        // Aspetta che gli edifici esistano: i letti servono per piazzarli.
        if !homes.built {
            continue;
        }
        let home = home_of(&v.def, keys, &homes);
        // Primo frame: si mette direttamente nella fase giusta.
        if !v.placed {
            v.placed = true;
            v.phase = want;
            let (p, look) = spot(&v.def, v.called, want, &info);
            tf.translation = Vec3::new(p.x, 0.0, p.y);
            tf.rotation = Quat::from_rotation_y(yaw_towards(look));
            v.hidden = matches!(want, Phase::Night | Phase::Rest);
            if v.hidden {
                npc.mode = NpcMode::Busy;
                disable_collider(&mut commands, entity, &mut collider_off);
                if let Some(h) = &home {
                    lie_in_bed(&mut tf, h.bed.pos, h.bed.head);
                    *vis = Visibility::Inherited;
                } else {
                    *vis = Visibility::Hidden;
                }
            } else {
                *vis = Visibility::Inherited;
            }
        }
        // Appena caricato: chi non è a letto riprende la strada verso il suo posto.
        if v.resume {
            v.resume = false;
            if v.hidden {
                npc.mode = NpcMode::Busy;
                disable_collider(&mut commands, entity, &mut collider_off);
                *vis = if home.is_some() {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            } else {
                *vis = Visibility::Inherited;
                let (to, _) = spot(&v.def, v.called, v.phase, &info);
                let dest = match (&home, v.phase) {
                    (Some(h), Phase::Night | Phase::Rest) => h.door,
                    _ => to,
                };
                if here.distance(dest) > 0.5 {
                    v.path = graph
                        .as_ref()
                        .map_or_else(|| VecDeque::from([dest]), |g| g.route(here, dest));
                }
            }
        }
        // Cambio di fase: si parte (o si compare/scompare).
        if want != v.phase && v.path.is_empty() && v.indoor.is_empty() {
            let (to, _) = spot(&v.def, v.called, want, &info);
            let going_to_bed = matches!(want, Phase::Night | Phase::Rest);
            if want == Phase::Night && home.is_none() {
                *vis = Visibility::Hidden;
                v.hidden = true;
                npc.mode = NpcMode::Busy;
                disable_collider(&mut commands, entity, &mut collider_off);
                v.phase = want;
                continue;
            }
            if v.hidden {
                if going_to_bed {
                    // Da riposo a riposo (riparo dalla pioggia finito di notte): resta dov'è.
                    v.phase = want;
                    continue;
                }
                // Si alza, scende le scale ed esce; senza casa compare al lavoro o alla caserma.
                let from_rest = v.phase == Phase::Rest;
                let appear = match &home {
                    Some(h) => h.door,
                    None if from_rest => spot(&v.def, v.called, Phase::Rest, &info).0,
                    None => to,
                };
                tf.translation = Vec3::new(appear.x, 0.0, appear.y);
                tf.rotation = Quat::from_rotation_y(tf.rotation.to_euler(EulerRot::YXZ).0);
                if let Some(h) = &home {
                    let mut steps: VecDeque<Vec3> = h.bed.path.iter().rev().copied().collect();
                    if let Some(start) = steps.pop_front() {
                        tf.translation = start + Vec3::Y * CENTER_Y;
                    }
                    // Prima di scendere apre gli scuri della sua stanza.
                    v.chore = window_chore(h, true);
                    if let Some(c) = &v.chore {
                        steps.push_front(c.stand);
                    }
                    v.indoor = steps;
                    info!("[VILLAGERS] {} si alza", v.def.name);
                }
                *vis = Visibility::Inherited;
                v.hidden = false;
                if home.is_some() || from_rest {
                    v.path = graph
                        .as_ref()
                        .map_or_else(|| VecDeque::from([to]), |g| g.route(appear, to));
                }
                v.phase = want;
            } else {
                let dest = match &home {
                    Some(h) if going_to_bed => h.door,
                    _ if want == Phase::Rest => spot(&v.def, v.called, Phase::Rest, &info).0,
                    _ => to,
                };
                v.path = graph
                    .as_ref()
                    .map_or_else(|| VecDeque::from([dest]), |g| g.route(here, dest));
                v.phase = want;
            }
        }
        if v.hidden {
            continue;
        }
        let talking = dialog.open && dialog.speaker_entity == Some(entity);
        // Dentro casa si cammina in 3D, sulle rampe e sui pavimenti.
        if let Some(&next) = v.indoor.front() {
            npc.mode = NpcMode::Busy;
            disable_collider(&mut commands, entity, &mut collider_off);
            if !talking {
                let to = next + Vec3::Y * CENTER_Y - tf.translation;
                if to.length() < 0.1 {
                    if let Some(c) = v.chore.as_mut().filter(|c| c.stand.distance(next) < 0.01) {
                        // Sosta alla finestra: si volta, fa il gesto, a metà cambia gli scuri.
                        c.timer += dt;
                        let want_rot = Quat::from_rotation_y(yaw_towards(c.face));
                        tf.rotation = tf.rotation.slerp(want_rot, (8.0 * dt).clamp(0.0, 1.0));
                        if c.timer > 0.6 && !c.done {
                            c.done = true;
                            c.fire = true;
                        }
                        if c.timer > 1.4 {
                            v.chore = None;
                            v.indoor.pop_front();
                        }
                    } else {
                        v.indoor.pop_front();
                    }
                } else {
                    let step = (WALK_SPEED * dt).min(to.length());
                    tf.translation += to.normalize() * step;
                    let flat = Vec2::new(to.x, to.z);
                    if flat.length() > 0.05 {
                        let want_rot = Quat::from_rotation_y(yaw_towards(flat.normalize()));
                        tf.rotation = tf.rotation.slerp(want_rot, (8.0 * dt).clamp(0.0, 1.0));
                    }
                }
            }
            continue;
        }
        let here = Vec2::new(tf.translation.x, tf.translation.z);
        if let Some(&next) = v.path.front() {
            // Per strada si può fermare e parlargli (segnalazione 2026-11-19_22-33-06); il collider
            // resta spento finché cammina, per non spingere il giocatore.
            npc.mode = NpcMode::Ready;
            disable_collider(&mut commands, entity, &mut collider_off);
            // Chi gli si avvicina guardandolo lo fa fermare: si volta e aspetta che gli si parli.
            // Deve averlo nel mirino (entro mezzo metro dal centro dello schermo), non solo davanti
            // alla camera; e se non gli si parla, dopo `HAIL_WAIT` secondi riprende la strada.
            let near = player.filter(|pp| pp.distance(tf.translation) < PATROL_STOP);
            let aimed = eye.is_some_and(|(o, f)| {
                let to = tf.translation + Vec3::Y * 0.3 - o;
                let along = to.dot(f);
                along > 0.0 && (to - f * along).length() < HAIL_AIM
            });
            if near.is_none() {
                v.hail = 0.0;
            }
            let hailed = near.filter(|_| aimed && v.hail < HAIL_WAIT);
            if hailed.is_some() {
                v.hail += dt;
            }
            if let Some(pp) = hailed.filter(|_| !talking) {
                let to = (pp - tf.translation).xz();
                let want_rot = Quat::from_rotation_y(yaw_towards(to));
                tf.rotation = tf.rotation.slerp(want_rot, (6.0 * dt).clamp(0.0, 1.0));
            } else if !talking {
                let to = next - here;
                if to.length() < 0.15 {
                    v.path.pop_front();
                } else {
                    let step = (WALK_SPEED * dt).min(to.length());
                    let dir = to.normalize();
                    // Muri e porte fermano anche gli abitanti: si prova di lato e, se resta
                    // bloccato a lungo senza che nessuno lo veda, passa oltre.
                    let vv = &mut *v;
                    let (moved_dir, pass) = walk.step(
                        entity,
                        tf.translation,
                        dir,
                        step,
                        &mut vv.stuck,
                        &mut vv.ghost,
                        dt,
                    );
                    if let Some(d) = moved_dir {
                        tf.translation.x += d.x * step;
                        tf.translation.z += d.y * step;
                        let want_rot = Quat::from_rotation_y(yaw_towards(d));
                        tf.rotation = tf.rotation.slerp(want_rot, (8.0 * dt).clamp(0.0, 1.0));
                    }
                    if pass {
                        info!(
                            "[VILLAGERS] {} bloccato e non visto: passa oltre ({:.1} {:.1})",
                            v.def.name, tf.translation.x, tf.translation.z
                        );
                    }
                }
            }
        } else if matches!(v.phase, Phase::Night | Phase::Rest) {
            // Arrivato alla porta: entra e sale; in fondo al percorso si sdraia. Senza casa, sparisce.
            if let Some(h) = &home {
                if !v.entered {
                    v.entered = true;
                    let mut path: VecDeque<Vec3> = h.bed.path.iter().copied().collect();
                    // Prima di coricarsi chiude gli scuri della sua stanza.
                    v.chore = window_chore(h, false);
                    if let Some(c) = &v.chore
                        && let Some(last) = path.pop_back()
                    {
                        path.push_back(c.stand);
                        path.push_back(last);
                    }
                    v.indoor = path;
                    info!("[VILLAGERS] {} entra in casa", v.def.name);
                    continue;
                }
                lie_in_bed(&mut tf, h.bed.pos, h.bed.head);
                info!("[VILLAGERS] {} è a letto", v.def.name);
            } else {
                *vis = Visibility::Hidden;
            }
            v.entered = false;
            v.hidden = true;
            npc.mode = NpcMode::Busy;
            disable_collider(&mut commands, entity, &mut collider_off);
            continue;
        } else {
            let (_, look) = spot(&v.def, v.called, v.phase, &info);
            if !talking {
                let want_rot = Quat::from_rotation_y(yaw_towards(look));
                tf.rotation = tf.rotation.slerp(want_rot, (6.0 * dt).clamp(0.0, 1.0));
            }
            npc.mode = NpcMode::Ready;
            enable_collider(&mut commands, entity, &mut collider_off);
        }
        let base = ground_y(&field, piers, tf.translation.x, tf.translation.z);
        tf.translation.y = walk.floor(entity, tf.translation, base) + CENTER_Y;
    }
}

/// Sistema: a metà del gesto alla finestra gli scuri si aprono o si chiudono.
pub fn villager_chores(
    mut villagers: Query<&mut Villager>,
    mut shutters: Query<&mut crate::hut::PropState>,
) {
    for mut v in &mut villagers {
        // Prima si guarda senza toccare: solo chi deve fare il gesto viene scritto (ADR 0056).
        if !v.chore.as_ref().is_some_and(|c| c.fire) {
            continue;
        }
        let v = &mut *v;
        let name = &v.def.name;
        let Some(c) = v.chore.as_mut() else {
            continue;
        };
        c.fire = false;
        if let Ok(mut st) = shutters.get_mut(c.state) {
            st.on = c.open;
            info!(
                "[VILLAGERS] {name} {} gli scuri",
                if c.open { "apre" } else { "chiude" }
            );
        }
    }
}

/// Sistema: la porta si apre davanti a chi ne ha la chiave e si richiude dopo; alla chiusura la bottega si chiude.
pub fn villager_doors(
    time: Res<Time>,
    clock: Res<GameClock>,
    mut homes: ResMut<crate::world_props::Homes>,
    walkers: Query<(&Transform, &Villager, &NpcInventory)>,
    mut doors: Query<(&mut crate::hut::PropState, &crate::hut::Lock)>,
) {
    /// Distanza dalla porta a cui si apre e tempo prima di richiuderla.
    const OPEN_NEAR: f32 = 2.0;
    const CLOSE_AFTER: f32 = 1.5;
    for home in &mut homes.list {
        let Some(Ok((mut state, lock))) = home.state.map(|e| doors.get_mut(e)) else {
            continue;
        };
        let near = walkers.iter().any(|(t, v, keys)| {
            !v.indoor.is_empty()
                && keys.opens(home)
                && (t.translation - home.door_point).length() < OPEN_NEAR
        });
        if near {
            home.idle = 0.0;
            if !state.on {
                state.on = true;
                home.npc_open = true;
            }
        } else if home.npc_open {
            home.idle += time.delta_secs();
            if home.idle > CLOSE_AFTER {
                state.on = false;
                home.npc_open = false;
            }
        }
        let open = lock.open_to_all(clock.hour);
        if home.was_open && !open && !near && state.on {
            state.on = false;
        }
        home.was_open = open;
    }
}

/// Sistema: all'avvio segnala chi lavora davanti a una porta (anche dopo spostamenti con F4).
pub fn warn_blocked_doors(homes: Res<crate::world_props::Homes>, mut done: Local<bool>) {
    /// Distanza minima dal punto davanti alla porta (m).
    const MIN_FROM_DOOR: f32 = 2.5;
    if *done || !homes.built {
        return;
    }
    *done = true;
    for def in load_defs() {
        let spots = std::iter::once(def.work.0).chain(def.evening.map(|e| e.0));
        for spot in spots {
            if def.gate.is_none()
                && def.wall.is_none()
                && let Some(h) = homes
                    .list
                    .iter()
                    .find(|h| h.door.distance(spot) < MIN_FROM_DOOR)
            {
                warn!(
                    "[VILLAGERS] {} sta davanti alla porta di {}",
                    def.name,
                    h.key()
                );
            }
        }
    }
}

/// Sistema: la lancia in mano resta dritta (appena inclinata in avanti) davanti alla mano, qualunque
/// cosa faccia il braccio: agganciata all'osso seguiva il polso e finiva dietro il braccio.
#[allow(clippy::type_complexity)]
pub fn upright_spears(
    mut spears: Query<(&mut Transform, &ChildOf), (With<HandSpear>, Without<Villager>)>,
    globals: Query<&GlobalTransform>,
    bodies: Query<&GlobalTransform, With<Villager>>,
    parents: Query<&ChildOf>,
) {
    for (mut tf, hand) in &mut spears {
        let Ok(bone) = globals.get(hand.parent()) else {
            continue;
        };
        let Some(body) = parents
            .iter_ancestors(hand.parent())
            .find_map(|a| bodies.get(a).ok())
        else {
            continue;
        };
        let yaw = body.compute_transform().rotation;
        let ahead = yaw * Vec3::NEG_Z;
        // Impugnata a un terzo dell'asta (lunga 2,5 m): il centro sta 0,42 m sopra la mano.
        let rot = yaw * Quat::from_rotation_x(-0.12);
        let grip = bone.translation() + ahead * 0.05;
        let center = grip + rot * Vec3::Y * 0.42;
        let world = one_engine::math::Affine3A::from_rotation_translation(rot, center);
        let local = bone.affine().inverse() * world;
        let want = Transform::from_matrix(local.into());
        if tf.translation.distance(want.translation) > 1e-4
            || tf.rotation.angle_between(want.rotation) > 1e-4
        {
            *tf = want;
        }
    }
}

/// Avambraccio destro (`lowerarm_r`) di una guardia: con la lancia in mano resta piegato a 90°.
#[derive(Component)]
pub struct SpearArm {
    forearm: Entity,
    spear: Entity,
}

/// Piega del gomito con la lancia in mano (radianti, attorno all'asse X dell'osso).
const SPEAR_ELBOW: f32 = 1.45;

/// Sistema: trova l'avambraccio destro delle guardie, appena il modello è caricato.
#[allow(clippy::type_complexity)]
pub fn find_spear_arms(
    mut commands: Commands,
    guards: Query<(Entity, &Children), (With<Villager>, Without<SpearArm>)>,
    spears: Query<(), With<HandSpear>>,
    children: Query<&Children>,
    names: Query<&Name>,
) {
    for (body, kids) in &guards {
        let Some(spear) = kids.iter().find(|k| spears.contains(*k)) else {
            continue;
        };
        let forearm = children
            .iter_descendants(body)
            .find(|e| names.get(*e).is_ok_and(|n| n.as_str() == "lowerarm_r"));
        if let Some(forearm) = forearm {
            commands.entity(body).insert(SpearArm { forearm, spear });
        }
    }
}

/// Sistema (dopo le animazioni): con la lancia in mano il gomito si piega a 90° e la mano va in
/// avanti, come chi si appoggia a un bastone; prima il braccio pendeva e l'asta finiva dietro.
pub fn bend_spear_arms(
    arms: Query<&SpearArm>,
    shown: Query<&Visibility>,
    mut bones: Query<&mut Transform>,
) {
    for arm in &arms {
        if shown.get(arm.spear).is_ok_and(|v| *v == Visibility::Hidden) {
            continue;
        }
        if let Ok(mut tf) = bones.get_mut(arm.forearm) {
            tf.rotation *= Quat::from_rotation_x(SPEAR_ELBOW);
        }
    }
}

/// Sistema: chi parla col giocatore (dialogo scritto o chat con la IA) si volta a guardarlo, anche
/// se gli si era arrivati alle spalle o di lato (segnalazione 2026-11-18_23-01-40).
pub fn face_speaker(
    time: Res<Time>,
    dialog: Res<DialogState>,
    chat: Res<crate::ai::AiChat>,
    app_state: Res<State<crate::AppState>>,
    players: Query<&GlobalTransform, With<crate::player::Player>>,
    mut npcs: Query<(Entity, &mut Transform, &Npc), Without<ChildOf>>,
) {
    let chatting = *app_state.get() == crate::AppState::Chat;
    if !dialog.open && !chatting {
        return;
    }
    let Ok(player) = players.single() else {
        return;
    };
    let dt = time.delta_secs();
    for (entity, mut tf, npc) in &mut npcs {
        let speaking = (dialog.open && dialog.speaker_entity == Some(entity))
            || (chatting && chat.npc_name == npc.name);
        if !speaking || npc.mode == NpcMode::Asleep {
            continue;
        }
        let to = (player.translation() - tf.translation).xz();
        if to.length() < 0.2 {
            continue;
        }
        let want = Quat::from_rotation_y(yaw_towards(to));
        tf.rotation = tf.rotation.slerp(want, (5.0 * dt).clamp(0.0, 1.0));
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(
        PostUpdate,
        bend_spear_arms
            .after(one_engine::app::AnimationSystems)
            .before(one_engine::transform::TransformSystems::Propagate),
    );
    app.add_systems(
        Update,
        (
            (
                villager_routine,
                villager_chores,
                villager_doors,
                warn_blocked_doors,
            )
                .chain(),
            upright_spears.after(villager_routine),
            find_spear_arms,
            face_speaker
                .after(villager_routine)
                .after(crate::hut::keeper_routine),
            lantern_shadows,
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::debug_place::{PlaceMode, Placement};

    #[test]
    fn some_people_are_there_only_in_their_part_of_the_story() {
        let d = &parse(
            "[Freydis]\npresenza: mpa103 1 2\n[Valerio]\npresenza: mpa105 1\nassenza: sbloccato bivacco-sconfitto\n[Dalia]\n",
        );
        let at = |step: Option<usize>| move |_: &str| step;
        let none = |_: &str| false;
        assert!(!d[0].present(at(Some(0)), none));
        assert!(d[0].present(at(Some(2)), none));
        assert!(!d[0].present(at(Some(3)), none));
        assert!(d[1].present(at(Some(9)), none));
        assert!(!d[1].present(at(Some(9)), |u| u == "bivacco-sconfitto"));
        assert!(d[2].present(at(None), none));
    }

    #[test]
    fn patrol_sees_who_comes_from_the_front_only() {
        let ahead = Vec2::new(0.0, -1.0);
        assert!(sees_coming(ahead, Vec2::new(0.3, -1.0)));
        assert!(!sees_coming(ahead, Vec2::new(0.0, 1.1)));
        assert!(!sees_coming(ahead, Vec2::new(1.0, 0.0)));
    }

    #[test]
    fn pier_deck_is_found_only_on_the_deck() {
        let pl = Placement {
            id: 1,
            kind: "molo".into(),
            mode: PlaceMode::Single,
            a: Vec2::new(8.5, 96.3),
            b: Vec2::ZERO,
            radius: 0.0,
            poly: Vec::new(),
            seed: 0,
            note: String::new(),
            when: String::new(),
            points: vec![Vec2::new(8.5, 96.3)],
            yaws: vec![0.0],
        };
        let items = [pl];
        assert!(pier_deck_at(&items, 8.5, 103.0).is_some());
        assert!(pier_deck_at(&items, 11.0, 103.0).is_none());
        assert!(pier_deck_at(&items, 8.5, 80.0).is_none());
    }

    #[test]
    fn the_continent_villagers_have_homes_beds_personas_and_voices() {
        use crate::region::{Region, set};
        set(Region::Nord);
        let defs = load_defs();
        let dbg = crate::debug_place::DebugPlace::default();
        set(Region::Isola);
        // I 12 di Fontebruma (con le tre guardie), Olmo, Nereo, le tre famiglie, Barnaba e Gaspare,
        // più i cinque della trama dell'Atto I (Freydis, Vago, Valerio e due soldati) e i sette
        // degli eventi (ADR 0079), senza casa.
        assert_eq!(defs.len(), 35);
        assert_eq!(defs.iter().filter(|d| !d.presence.is_empty()).count(), 12);
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let mut used = std::collections::HashSet::new();
        for d in &defs {
            let slug = d.name.to_lowercase().replace(' ', "-");
            assert!(
                root.join(format!("ai/{slug}.txt")).is_file(),
                "{}: manca la persona",
                d.name
            );
            for clip in 1..=2 {
                assert!(
                    root.join(format!("audio/voci/abitanti/{slug}-{clip}.ogg"))
                        .is_file(),
                    "{}: manca la voce {clip}",
                    d.name
                );
            }
            // Chi c'è solo in un punto della storia sta al suo posto giorno e notte.
            if !d.presence.is_empty() {
                assert!(d.home.is_none() && d.hours.2 >= 48.0, "{}", d.name);
                continue;
            }
            let (kind, n, bed) = d
                .home
                .clone()
                .unwrap_or_else(|| panic!("{} senza casa", d.name));
            let houses = dbg
                .items
                .iter()
                .filter(|p| p.kind == kind)
                .map(|p| p.points.len())
                .sum::<usize>();
            assert!(n < houses, "{}: {kind} {n} non esiste ({houses})", d.name);
            let beds = crate::buildings::model(&kind, 1).interior.beds.len();
            assert!(bed < beds, "{}: letto {bed} su {beds}", d.name);
            assert!(
                used.insert(d.home.clone()),
                "{}: letto già occupato",
                d.name
            );
        }
        assert_eq!(defs.iter().filter(|d| d.guard).count(), 4);
        assert_eq!(defs.iter().filter(|d| d.shop.is_some()).count(), 3);
    }

    #[test]
    fn spec_has_villagers_and_guards() {
        let v = parse(SPEC);
        assert!(v.len() >= 8);
        assert!(v.iter().filter(|d| d.guard).count() >= 4);
        assert!(v.iter().any(|d| d.name == "Don Anselmo"));
    }

    #[test]
    fn phases_follow_hours() {
        let d = VillagerDef {
            hours: (6.0, 18.0, 22.0),
            ..Default::default()
        };
        assert_eq!(desired_phase(&d, 10.0, false), Phase::Work);
        assert_eq!(desired_phase(&d, 19.0, false), Phase::Evening);
        assert_eq!(desired_phase(&d, 23.0, false), Phase::Night);
        assert_eq!(desired_phase(&d, 3.0, false), Phase::Night);
        // Lavoro di notte, a cavallo della mezzanotte.
        let night_shift = VillagerDef {
            hours: (17.0, 31.0, 31.0),
            ..Default::default()
        };
        assert_eq!(desired_phase(&night_shift, 20.0, false), Phase::Work);
        assert_eq!(desired_phase(&night_shift, 3.0, false), Phase::Work);
        assert_eq!(desired_phase(&night_shift, 8.0, false), Phase::Night);
        assert_eq!(desired_phase(&night_shift, 16.9, false), Phase::Night);
    }

    #[test]
    fn the_walls_are_always_patrolled() {
        let defs = load_defs();
        let walls: Vec<&VillagerDef> = defs.iter().filter(|d| d.wall.is_some()).collect();
        assert!(
            walls.iter().all(|d| d.shift.is_some()),
            "guardie delle mura senza turno"
        );
        for step in 0..(24 * 12) {
            let hour = step as f32 / 12.0;
            assert!(
                walls
                    .iter()
                    .any(|d| desired_phase(d, hour, false) == Phase::Work),
                "nessuna ronda sulle mura alle {hour}"
            );
        }
    }

    #[test]
    fn every_road_of_the_village_is_reachable() {
        // Sull'isola ogni strada e sentiero è raggiungibile da ogni altro.
        let spec = crate::village::parse_spec(include_str!("../assets/world/villaggio.txt"));
        let g = RoadGraph::build(&spec.roads);
        let groups = g.groups();
        assert!(
            groups.iter().all(|k| *k == groups[0]),
            "strade isolate sull'isola"
        );
        // Sul continente i sentieri oltre i ponti restano a parte (il ponte rotto resta rotto):
        // basta che Fontebruma, entro 120 m dalla piazza, sia tutta collegata.
        let spec = crate::village::parse_spec(include_str!("../assets/world/nord/villaggio.txt"));
        let g = RoadGraph::build(&spec.roads);
        let groups = g.groups();
        let plaza = Vec2::new(0.0, -250.0);
        let town: Vec<usize> = (0..g.nodes.len())
            .filter(|i| g.nodes[*i].distance(plaza) < 120.0)
            .map(|i| groups[i])
            .collect();
        assert!(
            town.iter().all(|k| *k == town[0]),
            "strade isolate a Fontebruma"
        );
    }

    /// Pozzi del file dei piazzamenti (lettura minima, senza toccare la regione corrente).
    fn wells_in(text: &str) -> Vec<(Vec2, f32)> {
        let mut out = Vec::new();
        let mut well = false;
        for line in text.lines() {
            if line.starts_with('[') {
                well = line.contains("tipo: pozzo ");
            } else if well && let Some(pts) = line.strip_prefix("punti:") {
                for pair in pts.split(") (") {
                    let xy: Vec<f32> = pair
                        .trim_matches(|c: char| c == '(' || c == ')' || c.is_whitespace())
                        .split(',')
                        .filter_map(|v| v.trim().parse().ok())
                        .collect();
                    if let [x, z] = xy[..] {
                        out.push((Vec2::new(x, z), WELL_RADIUS));
                    }
                }
            }
        }
        out
    }

    /// Gli abitanti attraversavano il pozzo della piazza (segnalazione 2026-11-27_12-58-46):
    /// nessun tratto del grafo passa sul pozzo, le strade restano tutte collegate e chi attraversa
    /// la piazza da nord a sud gira attorno al pozzo.
    #[test]
    fn roads_go_around_the_plaza_well() {
        let spec = crate::village::parse_spec(include_str!("../assets/world/villaggio.txt"));
        let wells = wells_in(include_str!("../debug/placements.txt"));
        assert!(!wells.is_empty());
        let g = RoadGraph::build_around(&spec.roads, &wells);
        let groups = g.groups();
        assert!(groups.iter().all(|k| *k == groups[0]), "strade isolate");
        let clear = |a: Vec2, b: Vec2| {
            wells.iter().all(|&(c, r)| {
                let ab = b - a;
                let t = ((c - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                c.distance(a + ab * t) >= r - 1e-3
            })
        };
        for (u, vs) in g.edges.iter().enumerate() {
            for &v in vs {
                assert!(
                    clear(g.nodes[u], g.nodes[v]),
                    "{:?}-{:?}",
                    g.nodes[u],
                    g.nodes[v]
                );
            }
        }
        let route = g.route(Vec2::new(0.1, -3.0), Vec2::new(0.0, 22.0));
        let pts: Vec<Vec2> = route.into_iter().collect();
        assert!(pts.len() >= 3);
        for w in pts.windows(2) {
            assert!(clear(w[0], w[1]), "{w:?}");
        }
    }

    /// Fontebruma: chi va da una casa al suo posto dentro le mura non esce dalle porte (all'alba
    /// Dario, Dalia e Luce uscivano da Porta Sud perché la strada grande cominciava fuori).
    #[test]
    fn fontebruma_routes_stay_inside_the_walls() {
        let spec = crate::village::parse_spec(include_str!("../assets/world/nord/villaggio.txt"));
        let wells = wells_in(include_str!("../debug/placements-nord.txt"));
        let g = RoadGraph::build_around(&spec.roads, &wells);
        let inside = |p: Vec2| p.x.abs() < 50.0 && (-305.0..-195.0).contains(&p.y);
        let spots = [
            Vec2::new(9.5, -208.0),
            Vec2::new(3.6, -203.0),
            Vec2::new(-9.5, -222.0),
            Vec2::new(-4.4, -222.0),
            Vec2::new(3.4, -248.6),
            Vec2::new(-10.5, -280.0),
            Vec2::new(-4.6, -280.0),
            Vec2::new(9.0, -294.0),
        ];
        for a in spots {
            for b in spots {
                for p in g.route(a, b) {
                    assert!(inside(p), "{a:?} → {b:?} passa da {p:?}");
                }
            }
        }
    }

    #[test]
    fn route_walks_along_roads() {
        let roads = vec![Road {
            dirt: false,
            width: 2.0,
            pts: vec![
                Vec2::new(0.0, 0.0),
                Vec2::new(10.0, 0.0),
                Vec2::new(10.0, 10.0),
            ],
        }];
        let g = RoadGraph::build(&roads);
        let r = g.route(Vec2::new(0.5, 1.0), Vec2::new(9.5, 10.0));
        assert!(r.len() >= 3);
        assert_eq!(*r.back().unwrap(), Vec2::new(9.5, 10.0));
    }

    #[test]
    fn villagers_shelter_from_bad_weather_but_guards_stay() {
        let d = VillagerDef {
            hours: (6.0, 18.0, 22.0),
            ..Default::default()
        };
        assert_eq!(desired_phase(&d, 10.0, true), Phase::Night);
        // Le guardie in turno restano fuori anche col maltempo, e così il guardiano del faro.
        let g = VillagerDef {
            guard: true,
            shift: Some(1),
            ..Default::default()
        };
        assert_eq!(desired_phase(&g, 10.0, true), Phase::Work);
        let keeper = VillagerDef {
            guard: true,
            hours: (17.0, 31.0, 31.0),
            ..Default::default()
        };
        assert_eq!(desired_phase(&keeper, 23.0, true), Phase::Work);
    }

    #[test]
    fn every_gate_is_covered_at_every_hour() {
        for step in 0..(24 * 12) {
            let hour = step as f32 / 12.0;
            assert!(
                (1..=3).any(|t| on_duty(t, hour)),
                "nessuna guardia in servizio alle {hour}"
            );
        }
        // Il turno di notte attraversa la mezzanotte.
        assert!(on_duty(3, 23.0) && on_duty(3, 2.0) && !on_duty(3, 12.0));
        assert!(on_duty(1, 6.5) && !on_duty(1, 15.0));
    }

    #[test]
    fn gate_posts_are_past_the_open_leaf_and_distinct_per_shift() {
        let gate = crate::village::Gate {
            name: "Nord".into(),
            pos: Vec2::new(0.0, -8.0),
            tangent: Vec2::X,
            inward: Vec2::Y,
            edge: 0,
            along: 0.0,
        };
        let posts: Vec<Vec2> = (1..=3).map(|s| gate_post(&gate, s).0).collect();
        for p in &posts {
            // L'anta aperta si estende per 2,2 m verso l'interno: il posto sta oltre.
            assert!(p.y - gate.pos.y > 2.6, "{p}");
            assert!((p.x - gate.pos.x).abs() < 2.1, "dentro la strada");
        }
        assert!(posts[0].distance(posts[1]) > 1.0 && posts[0].distance(posts[2]) > 1.0);
    }

    #[test]
    fn spec_has_gate_and_wall_guards() {
        let v = parse(SPEC);
        let gate_guards: Vec<_> = v.iter().filter(|d| d.gate.is_some()).collect();
        assert_eq!(gate_guards.len(), 6);
        for gate in ["Nord", "Sud"] {
            for shift in 1..=3u8 {
                assert!(
                    gate_guards
                        .iter()
                        .any(|d| d.gate.as_deref() == Some(gate) && d.shift == Some(shift)),
                    "manca {gate} turno {shift}"
                );
            }
        }
        assert_eq!(v.iter().filter(|d| d.wall.is_some()).count(), 4);
    }

    #[test]
    fn every_home_has_someone_with_the_key() {
        let v = parse(SPEC);
        for d in v.iter().filter(|d| d.home.is_some()) {
            let (kind, n, _) = d.home.clone().unwrap();
            assert!(
                NpcInventory::of(d).has(&format!("{kind} {n}")),
                "{}: niente chiave",
                d.name
            );
        }
        let anselmo = v.iter().find(|d| d.name == "Don Anselmo").unwrap();
        assert!(NpcInventory::of(anselmo).has("chiesa 0"));
    }

    #[test]
    fn every_civilian_and_gate_guard_has_a_real_bed() {
        let v = parse(SPEC);
        let mut used = std::collections::HashSet::new();
        for d in v
            .iter()
            .filter(|d| d.name != "Ettore" && (d.wall.is_none() || d.home.is_some()))
        {
            let (kind, _, bed) = d
                .home
                .clone()
                .unwrap_or_else(|| panic!("{} senza casa", d.name));
            let beds = crate::buildings::model(&kind, 1).interior.beds.len();
            assert!(bed < beds, "{}: letto {bed} su {beds}", d.name);
            assert!(
                used.insert(d.home.clone()),
                "{}: letto già occupato",
                d.name
            );
        }
    }
}
