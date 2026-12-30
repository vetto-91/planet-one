//! Appoggio a terra degli oggetti di scena (la casetta è in `hut.rs`) e controllo degli appoggi.

use crate::terrain::TerrainField;
use one_engine::prelude::*;
use serde_json::{Value, json};

/// Appoggia l'entità al terreno sotto di lei, con le quote di [`TerrainField`] (non un raycast).
/// `offset` si somma alla quota trovata.
#[derive(Component)]
pub struct SnapToGround {
    pub offset: f32,
    /// Semi-lati (m, x e z) dell'area da campionare: si usa la quota più bassa.
    pub half: Vec2,
}

/// Come è stato appoggiato un oggetto: serve al controllo [`audit`], che rifà il conto col terreno
/// di adesso e trova chi è stato appoggiato su un terreno diverso (per esempio quello dell'altra
/// regione, dopo un caricamento).
#[derive(Component, Clone)]
pub enum GroundCheck {
    /// Appoggiato da [`snap_to_ground`]: la quota attesa è `ground_under + offset`.
    Snap { half: Vec2, offset: f32 },
    /// Punti d'appoggio calcolati alla nascita (base di muri, piante, campi): ognuno deve stare
    /// sul terreno.
    Points(Vec<Vec3>),
}

/// Tipo e identificativo dell'oggetto, per il resoconto del controllo.
#[derive(Component, Clone)]
pub struct GroundLabel(pub String);

/// Quota più bassa del terreno tra centro e angoli dell'area: è la base degli edifici.
pub fn ground_under(field: &TerrainField, p: Vec2, half: Vec2) -> f32 {
    let (hx, hz) = (half.x, half.y);
    let heights = [(0.0, 0.0), (hx, hz), (-hx, hz), (hx, -hz), (-hx, -hz)]
        .map(|(dx, dz)| field.height_at(p.x + dx, p.y + dz));
    let low = heights.iter().copied().fold(f32::MAX, f32::min);
    let high = heights.iter().copied().fold(f32::MIN, f32::max);
    // Sul pendio la casa non resta mai sepolta di più di 35 cm dal lato alto.
    low.max(high - 0.35)
}

/// Sistema: porta a terra le entità con [`SnapToGround`] usando il campo di altezze del
/// terreno (esatto, indipendente dalla fisica). Riprova ogni frame finché il terreno della
/// regione corrente non è stato generato.
pub fn snap_to_ground(
    mut commands: Commands,
    field: Option<Res<TerrainField>>,
    mut items: Query<(Entity, &mut Transform, &SnapToGround)>,
    mut waiting: Local<bool>,
) {
    let Some(field) = field else {
        return;
    };
    if !field.is_current() {
        if !items.is_empty() && !*waiting {
            info!("[TERRAIN] campo di un'altra regione: attendo quello nuovo");
        }
        *waiting = true;
        return;
    }
    *waiting = false;
    for (entity, mut transform, snap) in &mut items {
        let p = transform.translation;
        let lowest = ground_under(&field, Vec2::new(p.x, p.z), snap.half);
        transform.translation.y = lowest + snap.offset;
        commands
            .entity(entity)
            .remove::<SnapToGround>()
            .insert(GroundCheck::Snap {
                half: snap.half,
                offset: snap.offset,
            });
        debug!(
            "[PROPS] appoggiato al terreno a y={:.2}",
            transform.translation.y
        );
    }
}

/// Sopra il terreno di più di questo (m): sospeso.
pub const FLOATING: f32 = 0.15;
/// Sotto il terreno di più di questo (m): sepolto.
pub const BURIED: f32 = 0.5;

/// Di quanto (m) un oggetto è fuori posto rispetto al terreno di adesso: positivo se sta più in alto,
/// negativo se più in basso. Per i punti vale quello più lontano dal terreno.
pub fn deviation(field: &TerrainField, check: &GroundCheck, at: Vec3) -> f32 {
    match check {
        GroundCheck::Snap { half, offset } => {
            at.y - (ground_under(field, Vec2::new(at.x, at.z), *half) + offset)
        }
        GroundCheck::Points(points) => {
            points
                .iter()
                .map(|p| p.y - field.height_at(p.x, p.z))
                .fold(
                    0.0,
                    |worst: f32, d| if d.abs() > worst.abs() { d } else { worst },
                )
        }
    }
}

/// Controllo degli appoggi (comando `appoggi`, stato `/appoggi` del pilota): quanti oggetti sono
/// sospesi o sepolti rispetto al terreno corrente, con i 20 casi peggiori.
pub fn audit(world: &mut World) -> Value {
    let region = crate::region::current().title();
    let Some(field) = world.get_resource::<TerrainField>() else {
        return json!({"terreno": "assente", "regione": region});
    };
    if !field.is_current() {
        return json!({"terreno": "di un'altra regione", "regione": region});
    }
    let q = world.query::<(&Transform, &GroundCheck, Option<&GroundLabel>)>();
    let field = world.resource::<TerrainField>();
    let mut cases: Vec<(f32, String, Vec3)> = q
        .iter(world)
        .map(|(t, check, label)| {
            let d = deviation(field, check, t.translation);
            let at = match check {
                GroundCheck::Points(p) => p.first().copied().unwrap_or(t.translation),
                GroundCheck::Snap { .. } => t.translation,
            };
            (
                d,
                label.map_or_else(|| "oggetto".to_string(), |l| l.0.clone()),
                at,
            )
        })
        .collect();
    let total = cases.len();
    let floating = cases.iter().filter(|c| c.0 > FLOATING).count();
    let buried = cases.iter().filter(|c| c.0 < -BURIED).count();
    let waiting = world
        .query_filtered::<(), With<SnapToGround>>()
        .iter(world)
        .count();
    cases.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
    let worst: Vec<Value> = cases
        .iter()
        .take(20)
        .filter(|c| c.0 > FLOATING || c.0 < -BURIED)
        .map(|(d, label, p)| {
            json!({
                "oggetto": label,
                "scarto": (d * 100.0).round() / 100.0,
                "pos": [p.x.round(), p.y.round(), p.z.round()],
            })
        })
        .collect();
    json!({
        "regione": region,
        "terreno": "ok",
        "controllati": total,
        "sospesi": floating,
        "sepolti": buried,
        "in_attesa": waiting,
        "peggiori": worst,
    })
}

/// Richiesta del controllo dalla shell (`appoggi`): il resoconto va nel log come `[APPOGGI]`.
#[derive(Resource, Default)]
pub struct AuditRequest(pub bool);

/// Sistema esclusivo: esegue il controllo chiesto dalla shell e lo scrive nel log.
pub fn run_audit(world: &mut World) {
    if !std::mem::take(&mut world.resource_mut::<AuditRequest>().0) {
        return;
    }
    let report = audit(world);
    info!(
        "[APPOGGI] {}: controllati {}, sospesi {}, sepolti {}, in attesa {} (terreno {})",
        report["regione"].as_str().unwrap_or("?"),
        report["controllati"],
        report["sospesi"],
        report["sepolti"],
        report["in_attesa"],
        report["terreno"].as_str().unwrap_or("?")
    );
    if let Some(list) = report["peggiori"].as_array() {
        for w in list {
            info!(
                "[APPOGGI]   {} scarto {} m a {}",
                w["oggetto"], w["scarto"], w["pos"]
            );
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<AuditRequest>()
        .add_systems(Last, run_audit);
}
