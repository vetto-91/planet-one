//! Variabili d'ambiente di debug per provare il gioco senza giocarlo.
//!
//! - `PLANET_ONE_HOUR=21.5`: ora di gioco iniziale (vedi `daynight`).
//! - `PLANET_ONE_DATE=anno,mese,giorno`: data di gioco iniziale (es. `0,12,21`, solstizio d'inverno).
//! - `PLANET_ONE_WEATHER=sereno|nuvoloso|pioggia|temporale|nebbia|neve`: forza il meteo (anche in sviluppo).
//! - `PLANET_ONE_POS=x,y,z`: teletrasporta il player (dopo ~1 s).
//! - `PLANET_ONE_GIVE=1`: tutti gli oggetti in inventario (armi, scudo, frecce, 200 monete).
//! - `PLANET_ONE_SHELL="god;coordinate"`: comandi della shell eseguiti all'avvio, separati da `;`.
//! - `PLANET_ONE_SESSION=Nome`: partita attiva senza menu (salvataggi di prova; F5/F9).
//! - `PLANET_ONE_MENU=1`: mostra il menu anche con le altre variabili; `PLANET_ONE_WINDOWED=1`: a finestra.
//! - `PLANET_ONE_DELAY_SCALE=0.1`: moltiplica i ritardi con cui il Viandante chiude porta/finestre.
//! - `PLANET_ONE_HEADLESS=1`: niente finestra, la camera disegna in un'immagine (pilota senza schermo).
//! - `PLANET_ONE_SIZE=1280x720`: dimensione della finestra (screenshot ripetibili).
//! - `PLANET_ONE_ANIM=sprint|jog|walk`: forza l'animazione del giocatore (per gli screenshot).
//! - `PLANET_ONE_LOOK=yaw,pitch[,distanza[,1]]`: orientamento della camera in gradi
//!   (il quarto valore 1 attiva la prima persona).
//!
//! Se le variabili non sono impostate non succede nulla.

use crate::camera::OrbitCamera;
use crate::player::Player;
use one_engine::prelude::*;

/// Dimensione della finestra: `PLANET_ONE_SIZE=LxA` (es. `1280x720`), altrimenti 1280×720.
pub fn window_size() -> (u32, u32) {
    std::env::var("PLANET_ONE_SIZE")
        .ok()
        .and_then(|s| parse_size(&s))
        .unwrap_or((1280, 720))
}

fn parse_size(text: &str) -> Option<(u32, u32)> {
    let (w, h) = text.trim().split_once(['x', 'X', '*'])?;
    let (w, h) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
    (w >= 320 && h >= 240).then_some((w, h))
}

/// Modalità senza finestra (`PLANET_ONE_HEADLESS=1`): la camera disegna in un'immagine.
pub fn headless() -> bool {
    std::env::var("PLANET_ONE_HEADLESS").is_ok_and(|v| v != "0")
}

/// Senza finestra il gioco gira di base a 60 Hz. Con `PLANET_ONE_HEADLESS=libero` va più veloce
/// che può: misura quanto costa davvero un fotogramma, senza il limite di una finestra (in un
/// container la finestra passa da Xwayland e decide lei gli FPS).
pub fn headless_frame() -> std::time::Duration {
    if std::env::var("PLANET_ONE_HEADLESS").is_ok_and(|v| v == "libero") {
        std::time::Duration::ZERO
    } else {
        std::time::Duration::from_secs_f64(1.0 / 60.0)
    }
}

/// Immagine su cui disegna la camera nella modalità senza finestra (foto del pilota).
#[derive(Resource, Clone)]
pub struct HeadlessTarget(pub Handle<Image>);

/// Crea l'immagine di destinazione della camera senza finestra (dimensione di `PLANET_ONE_SIZE`).
pub fn headless_target(images: &mut Assets<Image>) -> Handle<Image> {
    let (w, h) = window_size();
    let mut image = Image::new_target_texture(
        w,
        h,
        one_engine::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        None,
    );
    // Le foto copiano l'immagine dalla GPU.
    image.texture_descriptor.usage |= one_engine::render::render_resource::TextureUsages::COPY_SRC;
    images.add(image)
}

/// Con le variabili di prova si entra subito in partita, a finestra, senza menu.
/// `PLANET_ONE_MENU=1` mostra comunque il menu.
pub fn skip_menu() -> bool {
    let test = [
        "PLANET_ONE_POS",
        "PLANET_ONE_HOUR",
        "PLANET_ONE_LOOK",
        "PLANET_ONE_SHELL",
        "PLANET_ONE_SCRIPT",
        "PLANET_ONE_HEADLESS",
    ]
    .iter()
    .any(|v| std::env::var_os(v).is_some());
    test && std::env::var_os("PLANET_ONE_MENU").is_none()
}

/// Sistema (Update): applica una sola volta posizione e orientamento di debug.
pub fn apply_debug_env(
    mut orbit: ResMut<OrbitCamera>,
    mut players: Query<&mut Transform, With<Player>>,
    mut inventory: ResMut<crate::inventory::Inventory>,
    mut shell: ResMut<crate::shell::Shell>,
    mut session: ResMut<crate::save::Session>,
    mut character: ResMut<crate::character::Character>,
    mut frames: Local<u32>,
) {
    *frames += 1;
    if *frames != 60 {
        return;
    }
    if let Ok(name) = std::env::var("PLANET_ONE_SESSION") {
        crate::save::start_test_session(&mut session, &name);
        character.name = name;
    }
    if let Ok(commands) = std::env::var("PLANET_ONE_SHELL") {
        shell
            .pending
            .extend(commands.split(';').map(|c| c.trim().to_string()));
    }
    // PLANET_ONE_GIVE=1: tutti gli oggetti in inventario (per provare armi e negozi).
    if std::env::var("PLANET_ONE_GIVE").is_ok_and(|v| v != "0") {
        use crate::inventory::ItemKind::*;
        for k in [
            ShortSword,
            LongSword,
            Axe,
            Shield,
            Bow,
            HealthPotion,
            Apple,
            Fish,
        ] {
            inventory.add(k, 1);
        }
        inventory.add(Arrow, 20);
        inventory.add(Coin, 200);
    }
    let parse = |name: &str| -> Option<Vec<f32>> {
        let v = std::env::var(name).ok()?;
        Some(v.split(',').filter_map(|x| x.trim().parse().ok()).collect())
    };
    if let Some(p) = parse("PLANET_ONE_LOOK")
        && p.len() >= 2
    {
        orbit.yaw = p[0].to_radians();
        orbit.pitch = p[1].to_radians();
        if let Some(d) = p.get(2) {
            orbit.distance = *d;
        }
        if p.get(3) == Some(&1.0) {
            orbit.first_person_lock = true;
            orbit.mode = crate::camera::CameraMode::FirstPerson;
        }
    }
    if let Some(p) = parse("PLANET_ONE_POS")
        && p.len() == 3
        && let Ok(mut t) = players.single_mut()
    {
        t.translation = Vec3::new(p[0], p[1], p[2]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_sizes_parse() {
        assert_eq!(parse_size("1280x720"), Some((1280, 720)));
        assert_eq!(parse_size(" 800 X 600 "), Some((800, 600)));
        assert_eq!(parse_size("10x10"), None);
        assert_eq!(parse_size("grande"), None);
    }
}
