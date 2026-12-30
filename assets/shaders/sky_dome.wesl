// Volta celeste atmosferica in tempo reale: diffusione Rayleigh e Mie per alba, giorno, tramonto
// e crepuscolo, nuvole panoramiche animate dal vento e illuminate dal basso al tramonto, aureola
// solare con oscuramento al bordo, luna con mari e crateri e volta stellata con Via Lattea.
//
// La profondità in clip-space è fissata appena davanti all'infinito (reverse-Z = 1e-6), così ogni
// geometria opaca e trasparente del mondo (terreno, edifici, montagne a 900 m, mare fino a 4 km)
// passa sempre davanti alla volta celeste per early-Z hardware.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> sun_dir_time: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101)
var<uniform> sky_params: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102)
var<uniform> horizon_fog: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103)
var clouds_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104)
var clouds_samp: sampler;

const PI: f32 = 3.14159265;
const TAU: f32 = 6.28318530;

fn hash3(p: vec3<f32>) -> vec3<f32> {
    var q = vec3<f32>(
        dot(p, vec3<f32>(127.1, 311.7, 74.7)),
        dot(p, vec3<f32>(269.5, 183.3, 246.1)),
        dot(p, vec3<f32>(113.5, 271.9, 124.6)),
    );
    return fract(sin(q) * 43758.5453);
}

fn noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let n000 = hash3(i).x;
    let n100 = hash3(i + vec3<f32>(1.0, 0.0, 0.0)).x;
    let n010 = hash3(i + vec3<f32>(0.0, 1.0, 0.0)).x;
    let n110 = hash3(i + vec3<f32>(1.0, 1.0, 0.0)).x;
    let n001 = hash3(i + vec3<f32>(0.0, 0.0, 1.0)).x;
    let n101 = hash3(i + vec3<f32>(1.0, 0.0, 1.0)).x;
    let n011 = hash3(i + vec3<f32>(0.0, 1.0, 1.0)).x;
    let n111 = hash3(i + vec3<f32>(1.0, 1.0, 1.0)).x;
    let nx00 = mix(n000, n100, u.x);
    let nx10 = mix(n010, n110, u.x);
    let nx01 = mix(n001, n101, u.x);
    let nx11 = mix(n011, n111, u.x);
    let nxy0 = mix(nx00, nx10, u.y);
    let nxy1 = mix(nx01, nx11, u.y);
    return mix(nxy0, nxy1, u.z);
}

fn fbm3(p: vec3<f32>) -> f32 {
    return noise3(p) * 0.55 + noise3(p * 2.07 + 3.1) * 0.30 + noise3(p * 4.19 + 7.3) * 0.15;
}

// Campo stellare 3D senza distorsioni ai poli: due griglie di celle sferiche con colori di corpo nero.
fn star_layer(dir: vec3<f32>, scale: f32, density: f32, twinkle_t: f32) -> vec3<f32> {
    let p = dir * scale;
    let cell = floor(p);
    let rnd = hash3(cell);
    if rnd.x > density {
        return vec3<f32>(0.0);
    }
    let center = cell + vec3<f32>(0.22) + rnd * 0.56;
    let dist = length(p - center);
    // Raggio sub-pixel morbido per evitare sfarfallio con la camera in rotazione.
    let mag = pow(rnd.y, 3.2);
    let radius = 0.085 + 0.065 * mag;
    let core = exp(-dist * dist / (radius * radius * 0.36));
    let halo = exp(-dist * dist / (radius * radius * 1.9)) * 0.22 * mag;
    // Scintillio leggero, più vivo vicino all'orizzonte dove lo strato d'aria è spesso.
    let tw = 0.86 + 0.14 * sin(twinkle_t * (1.8 + rnd.z * 3.5) + rnd.x * 40.0);
    // Temperatura stellare: azzurro-bianco (O/B/A), bianco-giallo (F/G), ambra tenue (K).
    let warm = rnd.z;
    let tint = mix(
        vec3<f32>(0.72, 0.84, 1.0),
        mix(vec3<f32>(1.0, 0.98, 0.94), vec3<f32>(1.0, 0.78, 0.56), smoothstep(0.55, 1.0, warm)),
        smoothstep(0.0, 0.65, warm),
    );
    return tint * (core * (0.28 + 1.85 * mag) + halo) * tw;
}

// Rotazione della volta stellata attorno al polo celeste (latitudine 48° Nord, asse verso -Z/+Y).
fn rotate_axis(v: vec3<f32>, axis: vec3<f32>, angle: f32) -> vec3<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return v * c + cross(axis, v) * s + axis * dot(axis, v) * (1.0 - c);
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let to_frag = in.world_position.xyz - view.world_position;
    let across = length(to_frag.xz);
    let sea_edge = max(sky_params.w, 100.0);
    // Orizzonte geometrico del mare (ADR 0061): sotto la linea dell'orizzonte lascia intatto il mare.
    let dip = max(view.world_position.y - (-1.0), 0.0) / sea_edge;
    if to_frag.y < -across * dip {
        discard;
    }
    let d = normalize(to_frag);
    let sun_d = normalize(sun_dir_time.xyz);
    let moon_d = -sun_d;
    let drift = sun_dir_time.w;
    let cloud_cover = clamp(sky_params.x, 0.0, 1.0);
    let fog_amt = clamp(sky_params.y, 0.0, 1.0);
    let flash = max(sky_params.z, 0.0);

    let elev = sun_d.y;
    let day = smoothstep(-0.08, 0.28, elev);
    let twilight = smoothstep(-0.22, 0.03, elev) * (1.0 - smoothstep(0.04, 0.36, elev));
    let night = 1.0 - smoothstep(-0.18, 0.01, elev);

    let up = clamp(d.y, 0.0, 1.0);
    let horizon_band = pow(1.0 - up, 2.8);
    let low_band = pow(1.0 - up, 6.5);

    // 1. Diffusione Rayleigh diurna (zenit azzurro profondo, orizzonte chiaro caldo-azzurro).
    let day_zenith = vec3<f32>(0.075, 0.245, 0.64) * 1550.0;
    let day_horizon = vec3<f32>(0.44, 0.60, 0.78) * 1450.0;
    var sky = mix(day_zenith, day_horizon, horizon_band) * day;

    // 2. Crepuscolo, alba e tramonto: bagliore dorato-corallo verso il sole e fascia rosata opposta.
    let flat_d = normalize(vec3<f32>(d.x, 0.0, d.z) + vec3<f32>(1e-5, 0.0, 0.0));
    let flat_sun = normalize(vec3<f32>(sun_d.x, 0.0, sun_d.z) + vec3<f32>(1e-5, 0.0, 0.0));
    let az_cos = dot(flat_d, flat_sun);
    let sunward = pow(clamp(az_cos * 0.5 + 0.5, 0.0, 1.0), 2.6);
    let anti_sun = pow(clamp(-az_cos * 0.5 + 0.5, 0.0, 1.0), 1.8);

    let dusk_zenith = vec3<f32>(0.038, 0.082, 0.24) * 780.0;
    let dusk_warm = mix(
        vec3<f32>(0.92, 0.26, 0.12),
        vec3<f32>(1.18, 0.58, 0.18),
        clamp((elev + 0.12) * 4.0, 0.0, 1.0),
    ) * 1580.0;
    let venus_belt = vec3<f32>(0.36, 0.20, 0.34) * 720.0;
    let dusk_horizon = mix(venus_belt, dusk_warm, sunward) + venus_belt * anti_sun * 0.35;
    let dusk_sky = mix(dusk_zenith, dusk_horizon, pow(1.0 - up, 2.3))
        + dusk_warm * low_band * sunward * 0.55;
    sky += dusk_sky * twilight * (1.0 - 0.55 * cloud_cover);

    // 3. Diffusione Mie in avanti attorno al sole (alone atmosferico caldo).
    let cos_sun = dot(d, sun_d);
    let mie_g = 0.76;
    let mie_phase = (1.0 - mie_g * mie_g) / pow(max(1.0 + mie_g * mie_g - 2.0 * mie_g * cos_sun, 1e-3), 1.5);
    let sun_vis = smoothstep(-0.14, 0.08, elev) * (1.0 - 0.82 * cloud_cover);
    let mie_tint = mix(vec3<f32>(1.0, 0.42, 0.14), vec3<f32>(1.0, 0.90, 0.72), smoothstep(0.0, 0.35, elev));
    sky += mie_tint * min(mie_phase, 14.0) * 62.0 * sun_vis;

    // 4. Cielo notturno profondo + stelle e Via Lattea.
    let night_zenith = vec3<f32>(0.008, 0.015, 0.036) * 720.0;
    let night_horizon = vec3<f32>(0.022, 0.036, 0.068) * 760.0;
    sky += mix(night_zenith, night_horizon, horizon_band) * night;

    // Transizione morbida proprio sul filo dell'orizzonte marino.
    let above_sea = smoothstep(-dip - 0.002, -dip + 0.008, d.y);

    // Nuvole dalla panoramica sky.png, campionate senza derivate di mipmap per evitare cuciture a ±π.
    let azimuth = atan2(d.x, -d.z) / TAU;
    let pano_v = 1.0 - asin(clamp(d.y, 0.0, 1.0)) / (0.5 * PI);
    let cloud_uv_a = vec2<f32>(fract(azimuth * 2.0 + drift), clamp(pano_v, 0.002, 0.992));
    let cloud_uv_b = vec2<f32>(fract(azimuth * 2.0 - drift * 0.35 + 0.37), clamp(pano_v * 0.96 + 0.02, 0.002, 0.992));
    let pano_a = textureSampleLevel(clouds_tex, clouds_samp, cloud_uv_a, 0.0).rgb;
    let pano_b = textureSampleLevel(clouds_tex, clouds_samp, cloud_uv_b, 0.0).rgb;
    // Estrae la densità nuvolosa dal contrasto bianco/azzurro della panoramica e la arricchisce col meteo.
    let lum_a = dot(pano_a, vec3<f32>(0.33, 0.38, 0.29));
    let blue_excess = max(pano_a.b - pano_a.r, 0.0);
    let base_cloud = smoothstep(0.32, 0.78, lum_a - blue_excess * 0.42);
    let wisp = dot(pano_b, vec3<f32>(0.33, 0.34, 0.33));
    let weather_fill = smoothstep(0.55 - cloud_cover * 0.48, 0.95 - cloud_cover * 0.32, mix(lum_a, wisp, 0.45));
    let horizon_fade = smoothstep(0.005, 0.14, d.y);
    let cloud_density = clamp(mix(base_cloud * 0.82, max(base_cloud, weather_fill), cloud_cover) * horizon_fade, 0.0, 1.0);

    // Stelle e Via Lattea (visibili sopra l'orizzonte e dietro i varchi tra le nuvole).
    if night > 0.01 && d.y > -dip {
        let pole = normalize(vec3<f32>(0.0, 0.743, -0.669)); // 48° Nord
        let hour_angle = atan2(-sun_d.x, sun_d.y);
        let cel = rotate_axis(d, pole, hour_angle);
        let clear_sky = (1.0 - cloud_density * 0.95) * (1.0 - cloud_cover * 0.92) * smoothstep(0.0, 0.16, d.y + dip);
        let t_twinkle = drift * 900.0;
        var stars = star_layer(cel, 72.0, 0.22, t_twinkle)
            + star_layer(cel + vec3<f32>(0.37, -0.19, 0.51), 138.0, 0.18, t_twinkle * 1.3);
        // Fascia tenue della Via Lattea inclinata sulla sfera celeste.
        let gal_plane = abs(dot(cel, normalize(vec3<f32>(0.48, 0.36, 0.80))));
        let milky = exp(-gal_plane * gal_plane * 22.0) * fbm3(cel * 6.5);
        let dust = smoothstep(0.35, 0.72, fbm3(cel * 14.0 + 2.0));
        let milky_col = vec3<f32>(0.45, 0.54, 0.78) * milky * (0.55 + 0.45 * dust) * 26.0;
        sky += (stars * 420.0 + milky_col) * night * clear_sky * above_sea;
    }

    // 5. Disco solare con oscuramento al bordo e disco lunare con mari e crateri (sopra il mare).
    if above_sea > 0.001 {
        // Sole (raggio angolare ~0.039 rad, come la sfera r=16 a 400 m).
        let sun_r = 0.039;
        let sun_ang = acos(clamp(cos_sun, -1.0, 1.0));
        if sun_ang < sun_r * 3.2 && elev > -0.12 {
            let mu = sqrt(max(1.0 - pow(min(sun_ang / sun_r, 1.0), 2.0), 0.0));
            let disc_edge = 1.0 - smoothstep(sun_r * 0.90, sun_r * 1.03, sun_ang);
            // Oscuramento al bordo fisico del disco solare + estinzione calda all'orizzonte.
            let limb = 0.42 + 0.58 * pow(mu, 0.65);
            let sun_col = mix(
                vec3<f32>(1.0, 0.36, 0.09) * 3800.0,
                vec3<f32>(1.0, 0.95, 0.82) * 6200.0,
                smoothstep(0.0, 0.28, max(elev, 0.0)),
            );
            let corona = exp(-pow(sun_ang / (sun_r * 1.45), 2.0)) * 0.32;
            sky += sun_col * (disc_edge * limb + corona) * (1.0 - cloud_density * 0.88) * (1.0 - cloud_cover * 0.85) * above_sea;
        }

        // Luna (raggio angolare ~0.025 rad, come la sfera r=10 a 400 m).
        let cos_moon = dot(d, moon_d);
        let moon_r = 0.025;
        let moon_ang = acos(clamp(cos_moon, -1.0, 1.0));
        if moon_ang < moon_r * 4.0 && moon_d.y > -0.10 {
            let moon_halo = exp(-pow(moon_ang / (moon_r * 1.8), 2.0)) * 65.0;
            sky += vec3<f32>(0.58, 0.68, 0.88) * moon_halo * (0.25 + 0.75 * night) * (1.0 - cloud_cover * 0.75) * above_sea;
            if moon_ang < moon_r * 1.05 {
                let m_right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), moon_d) + vec3<f32>(1e-5, 0.0, 0.0));
                let m_up = cross(moon_d, m_right);
                let mx = dot(d, m_right) / moon_r;
                let my = dot(d, m_up) / moon_r;
                let mz = sqrt(max(1.0 - mx * mx - my * my, 0.0));
                let m_pos = vec3<f32>(mx, my, mz);
                // Mari lunari basaltici e micro-crateri.
                let maria = smoothstep(0.47, 0.64, fbm3(m_pos * 2.4 + vec3<f32>(1.3, 2.7, 0.5)));
                let craters = fbm3(m_pos * 9.5 + 4.2);
                let albedo = mix(0.96, 0.52, maria) * (0.86 + 0.24 * craters);
                let m_limb = 0.55 + 0.45 * pow(mz, 0.55);
                let m_edge = 1.0 - smoothstep(moon_r * 0.93, moon_r * 1.03, moon_ang);
                let m_lum = mix(240.0, 950.0, night);
                let m_col = vec3<f32>(0.84, 0.88, 0.96) * albedo * m_limb * m_lum;
                sky = mix(sky, m_col, m_edge * (1.0 - cloud_density * 0.85) * above_sea);
            }
        }
    }

    // 6. Illuminazione fisica delle nuvole (sole diurno, brace dorata al tramonto, sagome notturne, lampi).
    if cloud_density > 0.002 {
        let thickness = smoothstep(0.15, 0.85, cloud_density);
        let silver = pow(clamp(cos_sun, 0.0, 1.0), 6.0) * (1.0 - thickness * 0.65);
        // Luce diurna sulle cime e ombra azzurrina alla base.
        let c_day = mix(
            vec3<f32>(0.58, 0.64, 0.74),
            vec3<f32>(1.04, 1.03, 1.01),
            1.0 - thickness * 0.52,
        ) * 1450.0 * day;
        // Al tramonto la pancia delle nuvole verso il sole si accende d'oro e corallo.
        let c_dusk_lit = mix(
            vec3<f32>(0.24, 0.20, 0.30) * 520.0,
            vec3<f32>(1.15, 0.48, 0.20) * 1550.0,
            sunward * (1.0 - thickness * 0.35),
        ) * twilight;
        // Di notte nuvole scure appena toccate dal chiarore lunare.
        let moon_lit = pow(clamp(dot(d, moon_d) * 0.5 + 0.5, 0.0, 1.0), 3.0);
        let c_night = mix(
            vec3<f32>(0.007, 0.011, 0.022),
            vec3<f32>(0.032, 0.044, 0.072),
            moon_lit * (1.0 - thickness * 0.5),
        ) * 650.0 * night;

        var cloud_col = c_day + c_dusk_lit + c_night;
        // Cielo coperto / temporale: le nubi diventano più dense e plumbee.
        let storm_darken = 1.0 - 0.52 * cloud_cover;
        cloud_col = cloud_col * storm_darken + mie_tint * silver * 900.0 * sun_vis;
        // Lampo del temporale dentro le nubi.
        cloud_col += vec3<f32>(0.78, 0.86, 1.0) * flash * (1600.0 + 900.0 * (1.0 - thickness));

        sky = mix(sky, cloud_col, cloud_density * 0.92);
    } else if flash > 0.001 {
        sky += vec3<f32>(0.72, 0.82, 1.0) * flash * 1400.0;
    }

    // 7. Con nebbia/pioggia: raccordo morbido col colore della nebbia di distanza all'orizzonte,
    //    così il confine tra mare/montagne lontane e cielo è naturale e continuo.
    let fog_hdr = horizon_fog.rgb * 1050.0;
    let fog_band = pow(1.0 - clamp(max(d.y + dip, 0.0) / (0.07 + fog_amt * 0.45), 0.0, 1.0), 2.2);
    let fog_mix = clamp(fog_band * clamp(horizon_fog.w, 0.0, 1.0), 0.0, 0.92);
    sky = mix(sky, fog_hdr, fog_mix);

    // L'esposizione predefinita della camera Bevy (EV100 = 9.7) moltiplica i colori dei mesh unlit
    // in modo diretto (1.0 = bianco pieno prima del tonemapping), mentre lo Skybox divideva per ~1000:
    // riportiamo la radianza HDR della volta nella scala fisica di camera (1/1050).
    var out: FragmentOutput;
    out.color = vec4<f32>(max(sky / 1050.0, vec3<f32>(0.0)), 1.0);
    return out;
}
