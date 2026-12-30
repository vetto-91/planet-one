# OneEngine

**OneEngine** è un motore di gioco 3D completo scritto da zero in Rust, progettato per coniugare **grafica fotorealistica PBR HDR** e **massima efficienza CPU/GPU** (centinaia di FPS a 1080p).

Questa cartella è **completamente autonoma** (include anche il sub-crate delle macro procedurali in `macros/`) e può essere usata sia dentro un workspace Cargo condiviso con un gioco, sia estratta come repository Git indipendente per altri progetti.

---

## Caratteristiche principali

- **ECS Sparse-Set cache-friendly** (`src/ecs/`): allocazione atomica lock-free delle entità a 64 bit (`Entity`), colonne tipizzate contigue `ComponentColumn<T>`, change-detection (`Added<T>`, `Changed<T>`), cache diretta `NonNull` dei puntatori alle colonne pre-risolta una sola volta per sistema, gerarchie `ChildOf`/`Children`, ciclo `FixedUpdate` a 64 Hz con interpolazione visiva, macchine a stati (`States`, `OnEnter`, `OnExit`), code messaggi ed eventi osservati (`On<E>`).
- **Renderer PBR HDR Forward+ su `wgpu 30`** (`src/render/`, Vulkan / DX12 / Metal):
  - Pipeline `Rgba16Float` con hardware instancing automatico e scala di rendering interna (`100% / 75% / 50%` + upscaling **CAS**).
  - **Ombre**: 4 cascate solari CSM stabilizzate `4096×4096` (PCF 12-tap Vogel + contact shadows) e atlante `2048×2048` per fino a 10 luci puntiformi con **cubemap prospettiche a 6 facce `90°`**.
  - **Domini PBR dedicati**: `Standard` (Cook-Torrance GGX multi-scatter), `Skin` (Subsurface Scattering), `Cloth` (sheen microfibra Charlie), `Hair` (anisotropo Kajiya-Kay), `Eye` (clearcoat corneale), `Foliage` (traslucenza + vento GPU).
  - **Shader `.wgsl` esterni e custom a runtime** (`WgslShader`): carica file `.wgsl` da disco (`asset_server.load::<WgslShader>("shaders/effetto.wgsl")`) o da stringa (`WgslShader::from_wgsl(...)`) con accesso immediato a camera, luci, ombre, matrici di skinning e texture del materiale.
  - **Mondo aperto e Post-FX**: terreno splatting multi-bioma (`TerrainSplatResources`), fino a `131.072+` fili d'erba 3D istanziati su GPU (`GpuGrassSettings`), acqua 3D Gerstner con SSR/rifrazione/Beer-Lambert/caustiche, cielo Rayleigh/Mie con nubi volumetriche 3D raymarched, God-Rays, **GTAO**, **Dual-Kawase Bloom**, auto-esposizione, tonemapping **AgX** e **FXAA/SMAA**.
- **Fisica 3D** (`src/physics.rs`, `parry3d`): collider `TriMesh`, capsule, sfere, cilindri, cuboidi e scafi convessi; raycast, shapecast, ray-picking su mesh, character controller `MoveAndSlide` e broad-phase `SharedSpatialBvh` statica/dinamica con guardia `O(1)`.
- **Animazioni `.gltf`/`.glb` e Foot-IK** (`src/anim.rs`, `src/foot_ik.rs`): caricamento nativo di scene e clip glTF/GLB con cross-fade LERP/SLERP e solver Foot-IK analitico a 2 ossa per personaggi umanoidi.
- **Audio 3D Spaziale e UI** (`src/audio_backend.rs`, `src/ui.rs`): audio posizionale OGG/WAV su `rodio` e interfaccia utente immediata `egui`.

---

## Uso in un nuovo progetto

Nel `Cargo.toml` del nuovo gioco o applicazione 3D:

```toml
[dependencies]
# Da repository Git dedicato:
one_engine = { git = "https://github.com/vetto-91/One-Engine.git" }
# Oppure da cartella locale:
# one_engine = { path = "../One-Engine" }
```

### Esempio minimale

```rust
use one_engine::prelude::*;

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, PhysicsPlugins, EguiPlugin))
        .add_systems(Startup, setup)
        .run();
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Mesh3d(meshes.add(Sphere::new(1.0).mesh().uv(32, 16))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.85, 0.32, 0.24),
            metallic: 0.2,
            perceptual_roughness: 0.35,
            ..default()
        })),
        Transform::from_xyz(0.0, 1.0, 0.0),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 24_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(6.0, 12.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Camera3d,
        Tonemapping::AgX,
        Bloom::NATURAL,
        Transform::from_xyz(0.0, 2.5, 5.5).looking_at(Vec3::Y, Vec3::Y),
    ));
}
```

Prova subito l'esempio incluso (con cubo PBR, sfera olografica in `WgslShader` custom, ombre dinamiche e HUD `egui`):

```bash
cargo run --example minimal_3d
```

---

## Variabili d'ambiente utili

| Variabile | Descrizione |
|---|---|
| `ONE_ENGINE_ASSET_ROOT` | Cartella radice contenente `assets/` (default: `./assets` o accanto all'eseguibile). |
| `ONE_ENGINE_HEADLESS` | Se impostata, disattiva l'apertura del dispositivo audio fisico per test/CI headless. |
| `ONE_ENGINE_SIZE` | Risoluzione del framebuffer headless, es. `1920x1080` (default `1280x720`). |

---

## Estrazione come repository Git autonomo

Finché sviluppi `OneEngine` insieme a Planet One, le modifiche vivono comodamente nello stesso workspace. Quando vuoi estrarre (o aggiornare) il repository autonomo di `OneEngine`, lancia dalla radice di Planet One:

```bash
./scripts/extract_one_engine.sh ../one-engine --verify
```

Lo script estrae `crates/one_engine` (inclusa `macros/`, `examples/`, `README.md` e licenze) come repository Git autonomo pronto per `git remote add origin ... && git push`.

## Licenza

Rilasciato come software libero sotto licenza **[GNU General Public License v3.0 o successiva (`GPL-3.0-or-later`)](LICENSE)**.
