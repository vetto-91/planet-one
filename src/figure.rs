//! Personaggi: modelli glTF originali del progetto con scheletro umanoide comune (ADR 0015).
//!
//! I file in `assets/models/characters/` sono generati da `examples/forge_assets.rs`: ogni aspetto ha
//! lo stesso scheletro, le clip stanno in `animations.gltf`. Il modello è un figlio del
//! corpo, abbassato ai piedi e girato di 180° (il glTF guarda +Z, il gioco -Z). Quando la scena è pronta
//! parte la clip di riposo, `animation.rs` prende il controllo e le ossa delle mani diventano disponibili per
//! gli oggetti impugnati.

use one_engine::math::Affine2;
use one_engine::prelude::*;
use one_engine::world_serialization::WorldInstanceReady;
use std::time::Duration;

/// Altezza del centro del corpo sul terreno (capsula da 1,7 m).
pub const CENTER_Y: f32 = 0.85;
/// Clip in `animations.gltf`, nell'ordine generato da `examples/forge_assets.rs`.
pub const CLIPS: [&str; 16] = [
    "Idle_Loop",
    "Walk_Loop",
    "Jog_Fwd_Loop",
    "Sprint_Loop",
    "Jump_Start",
    "Jump_Loop",
    "Jump_Land",
    "Sword_Idle",
    "Sword_Attack",
    "Punch_Jab",
    "Hit_Chest",
    "Death01",
    "Idle_Talking_Loop",
    "Interact",
    "Spell_Simple_Shoot",
    // Il jab destro: lo specchio di `Punch_Jab`, da `scripts/mirror_clip.py` (beta 067).
    "Punch_Jab_R",
];
const ANIMATIONS: &str = "models/characters/animations.gltf";

/// Grafo con tutte le clip, condiviso dai personaggi.
#[derive(Resource)]
pub struct CharacterAnims {
    graph: Handle<AnimationGraph>,
    clips: Vec<AnimationNodeIndex>,
}

impl CharacterAnims {
    /// Nodo del grafo della clip `index` di `CLIPS`.
    pub fn clip(&self, index: usize) -> AnimationNodeIndex {
        self.clips[index]
    }
}

/// Radice del modello (figlio del corpo).
#[derive(Component)]
pub struct CharacterModel;

/// Aspetto del corpo: serve a ricreare il modello quando il personaggio muore.
#[derive(Component, Clone)]
pub struct ModelName(pub &'static str);

/// Corpo senza vita: mostra la clip di morte, poi sparisce.
#[derive(Component)]
pub struct Corpse {
    pub timer: f32,
}

/// Durata (s) della permanenza di un corpo a terra.
const CORPSE_SECONDS: f32 = 6.0;
const DEATH_CLIP: usize = 11;

/// Radice del modello, in attesa di sapere se il file si è caricato.
#[derive(Component)]
pub struct PendingModel;

/// Identità individuale di un personaggio (nome dell'NPC o chiave deterministica del bandito)
/// usata per differenziare fisionomia, statura, corporatura, carnagione, capelli, occhi e tinture
/// sartoriali così che non esistano mai due personaggi identici nel mondo.
#[derive(Component, Clone)]
pub struct CharacterIdentity {
    pub model: &'static str,
    pub key: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IndividualPalette {
    pub skin: [f32; 3],
    pub hair: [f32; 3],
    pub tunic: [f32; 3],
    pub linen: [f32; 3],
    pub accent: [f32; 3],
    pub trousers: [f32; 3],
    pub leather: [f32; 3],
    pub eye_offset: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IndividualLook {
    pub scale: Vec3,
    pub palette: Option<IndividualPalette>,
}

fn hash_identity(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h ^= h >> 30;
    h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^ (h >> 31)
}

fn unit_f32(h: u64, shift: u32) -> f32 {
    (((h >> shift) & 0xffff) as f32) / 65535.0
}

/// Risolve il modello `.gltf` 3D scolpito specifico per ciascun abitante/personaggio nominato,
/// mantenendo compatibilità totale con `abitanti.txt` e con gli script delle voci.
pub fn resolve_npc_model(base_model: &str, npc_name: &str) -> &'static str {
    match npc_name {
        "Osvaldo" => "civile-m-ocra",
        "Marta" => "civile-f-rosa",
        "Don Anselmo" => "prete",
        "Rosa" | "Nonna Calliope" => "civile-f-anziana",
        "Pietro" | "Milo" => "ragazzo",
        "Beppe" | "Giona" | "Martino" => "contadino",
        "Ferruccio" | "Corrado" => "civile-m-rosso",
        "Brando" | "Tullio" | "Rocco" | "Brenno" => "artigiano",
        "Silvia" | "Guardia Greta" => "arciera",
        "Luce" | "Freydis" => "esploratrice",
        "Agnese" | "Mirta" => "civile-f-viola",
        "Tonio" | "Sereno" | "Mercante del sale" => "mercante",
        "Nina" | "Dalia" => "civile-f-pescivendola",
        "Gaspare" | "Olmo" | "Passante col cappuccio" => "civile-m-verde",
        "Ettore" => "guardiano-faro",
        "Gino" | "Lino" => "mugnaio",
        "Ida" | "Sira" | "Ada" | "Passante con lo scialle" => "civile-f-contadina",
        "Anziano Vieri" | "Nereo" | "Barnaba" => "anziano",
        "Capitano Dario" | "Sergente Valerio" => "capitano",
        "Guardia Bruno" | "Guardia Fausto" | "Guardia Ivo" | "Guardia Vespero" | "Soldato Ugo" => {
            "guardia-barba"
        }
        "Guardia Ennio" | "Guardia Carlo" | "Guardia Gino" | "Guardia Mario" | "Soldato Fosco"
        | "Esploratore Sten" => "guardia-giovane",
        "Guardia Aldo" | "Guardia Dino" | "Guardia Livio" | "Guardia Tancredi" => "guardia",
        "Predone della corda" | "Esploratore Ivo" => "ladro-fascia",
        "Vago" => "ladro",
        _ => match base_model {
            "giocatrice" => "giocatrice",
            "giocatore" => "giocatore",
            "viandante" => "viandante",
            "ladro" => "ladro",
            "ladro-fascia" => "ladro-fascia",
            "ladro-barba" => "ladro-barba",
            "guardia" => "guardia",
            "guardia-barba" => "guardia-barba",
            "guardia-giovane" => "guardia-giovane",
            "capitano" => "capitano",
            "guardiano-faro" => "guardiano-faro",
            "prete" => "prete",
            "anziano" => "anziano",
            "civile-m-ocra" => "civile-m-ocra",
            "mercante" => "mercante",
            "mugnaio" => "mugnaio",
            "civile-m-rosso" => "civile-m-rosso",
            "artigiano" => "artigiano",
            "contadino" => "contadino",
            "civile-m-verde" => "civile-m-verde",
            "ragazzo" => "ragazzo",
            "arciera" => "arciera",
            "esploratrice" => "esploratrice",
            "civile-f-viola" => "civile-f-viola",
            "civile-f-anziana" => "civile-f-anziana",
            "civile-f-rosa" => "civile-f-rosa",
            "civile-f-pescivendola" => "civile-f-pescivendola",
            "civile-f-contadina" => "civile-f-contadina",
            _ => "civile-m-ocra",
        },
    }
}

/// Sceglie uno dei tre modelli 3D scolpiti di bandito/predone in modo deterministico dalla posizione.
pub fn resolve_enemy_model(pos: Vec3) -> (&'static str, String) {
    let kx = (pos.x * 10.0).round() as i32;
    let kz = (pos.z * 10.0).round() as i32;
    let key = format!("enemy:{kx}:{kz}");
    let h = hash_identity(&key);
    let model = match h % 3 {
        0 => "ladro",
        1 => "ladro-fascia",
        _ => "ladro-barba",
    };
    (model, key)
}

/// Calcola statura, corporatura e palette individuale naturale per un personaggio specifico.
pub fn individual_look(model: &str, key: &str) -> Option<IndividualLook> {
    if matches!(model, "giocatrice" | "giocatore" | "viandante") || key.is_empty() {
        return None;
    }
    let h = hash_identity(key);
    let sy = 0.962 + unit_f32(h, 0) * 0.076; // ±3,8% di statura umana naturale
    let build_bias = sy + (unit_f32(h, 16) - 0.5) * 0.055;
    let sx = build_bias.clamp(0.95, 1.055);
    let scale = Vec3::new(sx, sy, sx);

    // Gli esemplari primari per cui il `.gltf` è già stato dipinto su misura mantengono la loro
    // palette originale, ricevendo solo la propria statura/corporatura individuale.
    let is_primary_exemplar = matches!(
        key,
        "Osvaldo"
            | "Marta"
            | "Don Anselmo"
            | "Rosa"
            | "Pietro"
            | "Beppe"
            | "Ferruccio"
            | "Silvia"
            | "Agnese"
            | "Tonio"
            | "Nina"
            | "Gaspare"
            | "Ettore"
            | "Gino"
            | "Ida"
            | "Anziano Vieri"
            | "Capitano Dario"
            | "Luce"
            | "Guardia Aldo"
            | "Guardia Bruno"
            | "Guardia Ennio"
    );
    if is_primary_exemplar {
        return Some(IndividualLook {
            scale,
            palette: None,
        });
    }

    // Carnagioni umane realistiche (chiara nordica, dorata mediterranea, ambrata/abbronzata dal sole).
    const SKINS: [[f32; 3]; 8] = [
        [0.88, 0.73, 0.62],
        [0.85, 0.69, 0.57],
        [0.83, 0.66, 0.54],
        [0.81, 0.64, 0.51],
        [0.78, 0.61, 0.49],
        [0.75, 0.58, 0.45],
        [0.86, 0.70, 0.59],
        [0.79, 0.63, 0.52],
    ];
    // Capelli e barbe naturali (nero corvino, castano scuro, castano caldo, ramato, biondo cenere,
    // biondo grano, sale e pepe, grigio argento per anziani).
    const HAIRS_YOUNG: [[f32; 3]; 7] = [
        [0.11, 0.09, 0.08],
        [0.18, 0.12, 0.08],
        [0.27, 0.18, 0.11],
        [0.40, 0.20, 0.10],
        [0.45, 0.35, 0.23],
        [0.60, 0.46, 0.26],
        [0.33, 0.27, 0.22],
    ];
    const HAIRS_ELDER: [[f32; 3]; 3] = [[0.58, 0.56, 0.53], [0.72, 0.70, 0.67], [0.45, 0.43, 0.40]];
    // Tinture storiche naturali in lana/lino (guado, robbia, reseda, noce, indaco, salvia, carbone, ocra).
    const CIVIL_TUNICS: [([f32; 3], [f32; 3], [f32; 3]); 12] = [
        ([0.23, 0.33, 0.42], [0.68, 0.60, 0.46], [0.20, 0.22, 0.26]), // blu guado + sabbia
        ([0.44, 0.24, 0.20], [0.76, 0.69, 0.58], [0.24, 0.20, 0.18]), // rosso robbia + ecrù
        ([0.28, 0.37, 0.25], [0.56, 0.44, 0.30], [0.22, 0.22, 0.18]), // verde salvia + tabacco
        ([0.50, 0.38, 0.21], [0.34, 0.26, 0.20], [0.25, 0.21, 0.17]), // ocra dorata + bruno
        ([0.34, 0.25, 0.35], [0.74, 0.68, 0.59], [0.22, 0.19, 0.23]), // malva bruciata + lino
        ([0.20, 0.31, 0.31], [0.64, 0.52, 0.36], [0.18, 0.21, 0.22]), // ottanio nordico + ocra
        ([0.38, 0.30, 0.22], [0.72, 0.64, 0.49], [0.21, 0.19, 0.17]), // mallo di noce + canapa
        ([0.47, 0.30, 0.25], [0.42, 0.35, 0.28], [0.24, 0.20, 0.19]), // terracotta + fango
        ([0.26, 0.29, 0.36], [0.66, 0.56, 0.44], [0.19, 0.20, 0.24]), // ardesia + avena
        ([0.36, 0.39, 0.24], [0.78, 0.73, 0.62], [0.23, 0.23, 0.18]), // oliva muschio + crema
        ([0.42, 0.21, 0.26], [0.69, 0.62, 0.52], [0.23, 0.18, 0.20]), // vinaccia + grezzo
        ([0.31, 0.35, 0.30], [0.50, 0.36, 0.24], [0.20, 0.21, 0.19]), // lichene + cuoio chiaro
    ];

    let skin = SKINS[(h as usize) % SKINS.len()];
    let is_elder = matches!(model, "anziano" | "civile-f-anziana" | "prete");
    let hair = if is_elder {
        HAIRS_ELDER[((h >> 8) as usize) % HAIRS_ELDER.len()]
    } else {
        HAIRS_YOUNG[((h >> 8) as usize) % HAIRS_YOUNG.len()]
    };

    let (tunic, accent, trousers) =
        if matches!(key, "Soldato Ugo" | "Soldato Fosco" | "Sergente Valerio") {
            // Disertori del Nord: sopravvesti consumate oliva-ferro / bruno-cenere.
            match key {
                "Sergente Valerio" => ([0.29, 0.25, 0.20], [0.54, 0.46, 0.34], [0.19, 0.18, 0.17]),
                "Soldato Ugo" => ([0.24, 0.28, 0.23], [0.50, 0.45, 0.36], [0.18, 0.19, 0.17]),
                _ => ([0.27, 0.24, 0.24], [0.52, 0.47, 0.39], [0.18, 0.18, 0.19]),
            }
        } else if matches!(
            key,
            "Guardia Tancredi" | "Guardia Vespero" | "Guardia Greta" | "Esploratore Sten"
        ) {
            // Guardie ed esploratori di Fontebruma: livrea nordica grigio-ardesia / blu bruma.
            let shade = 0.90 + unit_f32(h, 24) * 0.22;
            (
                [0.18 * shade, 0.27 * shade, 0.34 * shade],
                [0.58 * shade, 0.55 * shade, 0.47 * shade],
                [0.18, 0.20, 0.22],
            )
        } else if model.starts_with("guardia") {
            // Guardie di Fontevivo: ciascuna con diversa sfumatura d'indaco/guado civico e usura.
            let shade = 0.86 + unit_f32(h, 24) * 0.28;
            let warm = (unit_f32(h, 32) - 0.5) * 0.05;
            (
                [(0.16 + warm) * shade, 0.26 * shade, (0.43 - warm) * shade],
                [0.64 * shade, 0.58 * shade, 0.45 * shade],
                [0.19 * shade, 0.21 * shade, 0.24 * shade],
            )
        } else if model.starts_with("ladro") {
            // Banditi e predoni: tinte scure da macchia/bosco (carbone, fango, corteccia, verde cupo, ruggine).
            const BANDIT_PALETTES: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
                ([0.16, 0.17, 0.19], [0.30, 0.17, 0.16], [0.14, 0.14, 0.15]),
                ([0.21, 0.23, 0.18], [0.32, 0.26, 0.18], [0.16, 0.16, 0.14]),
                ([0.24, 0.18, 0.15], [0.20, 0.20, 0.22], [0.15, 0.14, 0.13]),
                ([0.18, 0.21, 0.23], [0.35, 0.24, 0.17], [0.14, 0.15, 0.16]),
                ([0.23, 0.21, 0.17], [0.27, 0.18, 0.20], [0.16, 0.15, 0.14]),
                ([0.19, 0.17, 0.20], [0.33, 0.28, 0.20], [0.15, 0.14, 0.15]),
            ];
            BANDIT_PALETTES[((h >> 16) as usize) % BANDIT_PALETTES.len()]
        } else {
            let base = CIVIL_TUNICS[((h >> 16) as usize) % CIVIL_TUNICS.len()];
            let lum = 0.92 + unit_f32(h, 40) * 0.16;
            (
                [base.0[0] * lum, base.0[1] * lum, base.0[2] * lum],
                [base.1[0] * lum, base.1[1] * lum, base.1[2] * lum],
                base.2,
            )
        };

    let l_tone = 0.78 + unit_f32(h, 36) * 0.14;
    let linen = [l_tone, l_tone * 0.96, l_tone * 0.88];
    let lt_k = 0.82 + unit_f32(h, 44) * 0.34;
    let leather = [0.26 * lt_k, 0.16 * lt_k, 0.10 * lt_k];
    let qx = if ((h >> 48) & 1) == 1 { 0.5 } else { 0.0 };
    let qy = if ((h >> 49) & 1) == 1 { 0.5 } else { 0.0 };

    Some(IndividualLook {
        scale,
        palette: Some(IndividualPalette {
            skin,
            hair,
            tunic,
            linen,
            accent,
            trousers,
            leather,
            eye_offset: [qx, qy],
        }),
    })
}

/// Ossa delle mani del personaggio (sul corpo, cioè sul genitore del modello).
#[derive(Component, Clone, Copy)]
pub struct HandBones {
    pub right: Entity,
    pub left: Entity,
    /// Osso della schiena (`spine_03`), dove si porta l'arma in corsa.
    pub back: Option<Entity>,
}

/// Oggetto da agganciare a una mano del corpo a cui è figlio, appena le ossa sono pronte.
#[derive(Component)]
pub struct AttachToHand {
    pub right: bool,
}

/// Avvio: carica le clip e costruisce il grafo delle animazioni.
pub fn load_character_anims(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    let handles: Vec<Handle<AnimationClip>> = (0..CLIPS.len())
        .map(|i| asset_server.load(GltfAssetLabel::Animation(i).from_asset(ANIMATIONS)))
        .collect();
    let (graph, clips) = AnimationGraph::from_clips(handles);
    commands.insert_resource(CharacterAnims {
        graph: graphs.add(graph),
        clips,
    });
}

/// Crea il modello `name` come figlio del corpo.
pub fn spawn_character(parent: &mut ChildSpawnerCommands, asset_server: &AssetServer, name: &str) {
    spawn_character_with_id(parent, asset_server, name, None);
}

/// Crea il modello `name` associandogli un'identità individuale (`identity`) per differenziare
/// statura, corporatura, carnagione, capelli, iride e tinture sartoriali dell'istanza.
pub fn spawn_character_with_id(
    parent: &mut ChildSpawnerCommands,
    asset_server: &AssetServer,
    name: &str,
    identity: Option<&str>,
) {
    let static_model = resolve_npc_model(name, identity.unwrap_or(""));
    let chosen_model = if identity.is_some() {
        static_model
    } else {
        name
    };
    let scale = identity
        .and_then(|id| individual_look(chosen_model, id))
        .map_or(Vec3::ONE, |l| l.scale);
    let scene: Handle<WorldAsset> = asset_server.load(
        GltfAssetLabel::Scene(0).from_asset(format!("models/characters/{chosen_model}.gltf")),
    );
    let mut cmd = parent.spawn((
        PendingModel,
        CharacterModel,
        WorldAssetRoot(scene),
        Transform::from_xyz(0.0, -CENTER_Y, 0.0)
            .with_rotation(Quat::from_rotation_y(std::f32::consts::PI))
            .with_scale(scale),
    ));
    if let Some(id) = identity {
        cmd.insert(CharacterIdentity {
            model: resolve_npc_model(chosen_model, ""),
            key: id.to_string(),
        });
    }
    cmd.observe(on_character_ready);
}

/// Scena pronta: avvia la clip di riposo (fase diversa per ciascuno), applica i tratti cromatici
/// individuali e registra le ossa delle mani.
#[allow(clippy::too_many_arguments)]
fn on_character_ready(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    anims: Res<CharacterAnims>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    names: Query<&Name>,
    identities: Query<&CharacterIdentity>,
    mat_handles: Query<&MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    corpses: Query<(), With<Corpse>>,
    mut players: Query<(Entity, &mut AnimationPlayer)>,
) {
    let root = ready.entity;
    let body = parents.get(root).ok().map(|p| p.parent());
    let dying = body.is_some_and(|b| corpses.contains(b));
    let palette = identities
        .get(root)
        .ok()
        .and_then(|id| individual_look(id.model, &id.key))
        .and_then(|l| l.palette);

    let (mut right, mut left, mut back) = (None, None, None);
    for e in children.iter_descendants(root) {
        if let Ok(name) = names.get(e) {
            match name.as_str() {
                "hand_r" => right = Some(e),
                "hand_l" => left = Some(e),
                "spine_03" => back = Some(e),
                _ => {}
            }
            if let (Some(pal), Ok(mh)) = (palette, mat_handles.get(e))
                && let Some(base_mat) = materials.get(&mh.0).cloned()
            {
                let mut cloned = base_mat;
                let changed = match name.as_str() {
                    "part_Head" | "body_skin" => {
                        cloned.base_color = Color::srgb(pal.skin[0], pal.skin[1], pal.skin[2]);
                        true
                    }
                    "part_Hair" | "part_Eyebrows" => {
                        cloned.base_color = Color::srgb(pal.hair[0], pal.hair[1], pal.hair[2]);
                        true
                    }
                    "garment_tunic" => {
                        cloned.base_color = Color::srgb(pal.tunic[0], pal.tunic[1], pal.tunic[2]);
                        true
                    }
                    "garment_linen" => {
                        cloned.base_color = Color::srgb(pal.linen[0], pal.linen[1], pal.linen[2]);
                        true
                    }
                    "garment_accent" => {
                        cloned.base_color =
                            Color::srgb(pal.accent[0], pal.accent[1], pal.accent[2]);
                        true
                    }
                    "garment_trousers" => {
                        cloned.base_color =
                            Color::srgb(pal.trousers[0], pal.trousers[1], pal.trousers[2]);
                        true
                    }
                    "gear_leather" => {
                        cloned.base_color =
                            Color::srgb(pal.leather[0], pal.leather[1], pal.leather[2]);
                        true
                    }
                    "part_Eyes" if pal.eye_offset != [0.0, 0.0] => {
                        cloned.uv_transform =
                            Affine2::from_translation(Vec2::from_array(pal.eye_offset));
                        true
                    }
                    _ => false,
                };
                if changed {
                    let new_h = materials.add(cloned);
                    commands.entity(e).insert(MeshMaterial3d(new_h));
                }
            }
        }
        if let Ok((player_entity, mut player)) = players.get_mut(e) {
            let mut transitions = AnimationTransitions::new();
            if dying {
                transitions.play(&mut player, anims.clips[DEATH_CLIP], Duration::ZERO);
            } else {
                let phase = (root.to_bits().wrapping_mul(2_654_435_761) % 1000) as f32 / 1000.0;
                transitions
                    .play(&mut player, anims.clips[0], Duration::ZERO)
                    .repeat()
                    .seek_to(phase);
                if let Some(body) = body {
                    commands
                        .entity(body)
                        .insert(crate::animation::Animator::new(player_entity, root));
                }
            }
            commands
                .entity(player_entity)
                .insert((AnimationGraphHandle(anims.graph.clone()), transitions));
        }
    }
    if let (Some(right), Some(left), Ok(body)) = (right, left, parents.get(root)) {
        commands
            .entity(body.parent())
            .insert(HandBones { right, left, back });
    } else {
        warn!("[FIGURE] modello senza ossa delle mani");
    }
}

/// Oggetto da agganciare all'osso della schiena (`spine_03`), tenendo la posa che ha rispetto al
/// corpo: così segue il busto in ogni animazione (la bisaccia, ADR 0059).
#[derive(Component)]
pub struct AttachToBack;

/// Sistema: aggancia alle ossa delle mani gli oggetti in attesa (armi, scudo, lancia, lanterna) e
/// alla schiena quelli che ci vanno portati.
pub fn attach_to_hands(
    mut commands: Commands,
    pending: Query<(Entity, &AttachToHand, &ChildOf)>,
    backs: Query<(Entity, &Transform, &ChildOf), With<AttachToBack>>,
    bones: Query<&HandBones>,
    globals: Query<&GlobalTransform>,
) {
    for (e, local, parent) in &backs {
        let Some(back) = bones.get(parent.parent()).ok().and_then(|b| b.back) else {
            continue;
        };
        let (Ok(body), Ok(bone)) = (globals.get(parent.parent()), globals.get(back)) else {
            continue;
        };
        // La stessa posa nel mondo, espressa nel riferimento dell'osso.
        let world = body.affine() * local.compute_affine();
        let rel = bone.affine().inverse() * world;
        commands
            .entity(e)
            .remove::<AttachToBack>()
            .insert((Transform::from_matrix(rel.into()), ChildOf(back)));
    }
    for (e, hand, parent) in &pending {
        if let Ok(b) = bones.get(parent.parent()) {
            let bone = if hand.right { b.right } else { b.left };
            commands
                .entity(e)
                .remove::<AttachToHand>()
                .insert(ChildOf(bone));
        }
    }
}

/// Sistema: se il file di un modello non si carica, mostra una figura a blocchi al suo posto.
pub fn model_fallback(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    pending: Query<(Entity, &WorldAssetRoot), With<PendingModel>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (e, root) in &pending {
        let state = asset_server.load_state(&root.0);
        if state.is_loaded() {
            commands.entity(e).remove::<PendingModel>();
        } else if state.is_failed() {
            error!("[FIGURE] modello non caricato: figura di ripiego");
            let block = (
                Mesh3d(meshes.add(Cuboid::new(0.6, 1.7, 0.4))),
                MeshMaterial3d(materials.add(Color::srgb(0.5, 0.45, 0.4))),
                Transform::from_xyz(0.0, CENTER_Y, 0.0),
            );
            commands
                .entity(e)
                .remove::<PendingModel>()
                .with_children(|c| {
                    c.spawn(block);
                });
        }
    }
}

/// Crea un corpo senza collider che esegue la clip di morte.
pub fn spawn_corpse(
    commands: &mut Commands,
    asset_server: &AssetServer,
    model: &str,
    at: Vec3,
    yaw: Quat,
) {
    commands
        .spawn((
            crate::scene::SceneNode,
            Corpse {
                timer: CORPSE_SECONDS,
            },
            Transform::from_translation(at).with_rotation(yaw),
            Visibility::default(),
        ))
        .with_children(|c| spawn_character(c, asset_server, model));
}

/// Sistema: toglie i corpi dopo qualche secondo.
pub fn tick_corpses(
    mut commands: Commands,
    time: Res<Time>,
    mut corpses: Query<(Entity, &mut Corpse)>,
) {
    for (e, mut c) in &mut corpses {
        c.timer -= time.delta_secs();
        if c.timer <= 0.0 {
            commands.entity(e).despawn();
        }
    }
}

/// Sistema: aggiorna dal vivo il modello 3D del protagonista (`giocatrice` / `giocatore`)
/// quando cambia `Character::sex` (Nuova partita, Specchio della Marea, caricamento o shell).
pub fn sync_player_model(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    character: Res<crate::character::Character>,
    mut visuals: Query<
        (Entity, &mut ModelName, Option<&Children>),
        With<crate::player::PlayerVisual>,
    >,
    models: Query<(), With<CharacterModel>>,
    held: Query<Entity, With<crate::equipment::HeldItem>>,
) {
    let wanted = character.sex.model();
    for (visual_entity, mut current, children) in &mut visuals {
        if current.0 == wanted {
            continue;
        }
        current.0 = wanted;
        if let Some(children) = children {
            for child in children.iter() {
                if models.contains(child) {
                    commands.entity(child).despawn();
                }
            }
        }
        for item in &held {
            commands.entity(item).despawn();
        }
        commands
            .entity(visual_entity)
            .remove::<HandBones>()
            .remove::<crate::animation::Animator>()
            .with_children(|visual| {
                spawn_character(visual, &asset_server, wanted);
            });
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, load_character_anims).add_systems(
        Update,
        (
            sync_player_model,
            attach_to_hands,
            model_fallback,
            tick_corpses,
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/models/characters")
    }

    #[test]
    fn every_clip_is_in_the_animation_file_in_order() {
        let text = std::fs::read_to_string(dir().join("animations.gltf")).unwrap();
        let mut last = 0;
        for clip in CLIPS {
            let at = text
                .find(&format!("\"name\":\"{clip}\""))
                .unwrap_or_else(|| panic!("manca la clip {clip}"));
            assert!(at > last, "clip fuori ordine: {clip}");
            last = at;
        }
    }

    #[test]
    fn every_villager_model_exists_and_every_npc_is_unique() {
        let mut seen = std::collections::HashSet::new();
        for path in [
            "assets/world/abitanti.txt",
            "assets/world/nord/abitanti.txt",
        ] {
            let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
            for def in crate::villagers::parse(&std::fs::read_to_string(full).unwrap()) {
                assert!(
                    dir().join(format!("{}.gltf", def.model)).exists(),
                    "{}: manca il modello base '{}'",
                    def.name,
                    def.model
                );
                let resolved = resolve_npc_model(&def.model, &def.name);
                assert!(
                    dir().join(format!("{resolved}.gltf")).exists(),
                    "{}: manca il modello risolto '{resolved}'",
                    def.name
                );
                // Gaspare compare sia sull'isola sia sul continente (è la stessa persona che ti traghetta!).
                if def.name == "Gaspare" && path.contains("nord") {
                    continue;
                }
                let look = individual_look(resolved, &def.name).expect("look individuale");
                let signature = format!("{resolved}:{look:?}");
                assert!(
                    seen.insert(signature.clone()),
                    "due personaggi condividono lo stesso aspetto: {} ({signature})",
                    def.name
                );
            }
        }
        for model in [
            "giocatrice",
            "giocatore",
            "viandante",
            "ladro",
            "ladro-fascia",
            "ladro-barba",
        ] {
            assert!(dir().join(format!("{model}.gltf")).exists(), "{model}");
        }
    }

    #[test]
    fn textures_referenced_by_models_exist() {
        for entry in std::fs::read_dir(dir()).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "gltf") {
                let text = std::fs::read_to_string(&path).unwrap();
                for part in text.split("\"uri\":\"").skip(1) {
                    let uri = part.split('"').next().unwrap();
                    assert!(dir().join(uri).exists(), "{path:?}: manca {uri}");
                }
            }
        }
    }
}
