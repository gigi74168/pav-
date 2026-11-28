use glam::Vec3;
use js_sys::{Float32Array, Object, Reflect, Uint8Array};
use pave_ville::{Arbre, Immeuble, SommetMaillage, SommetSol, Tuile, Ville};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlBuffer, WebGlProgram,
    WebGlUniformLocation, WebGlVertexArrayObject,
};

use crate::calque::SommetCalque;
use crate::camera::{Camera, Frustum};
use crate::lumiere::Lumiere;
use crate::shaders::*;

/// Erreurs de rendu, avec un message en français prêt à afficher.
#[derive(Debug)]
pub enum ErreurRendu {
    PasDeWebGl2,
    Shader(String),
    Ressource(&'static str),
}

impl std::fmt::Display for ErreurRendu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErreurRendu::PasDeWebGl2 => f.write_str(
                "Ton navigateur ou ta carte graphique ne gère pas WebGL2, nécessaire pour Pavé. \
                 Essaie une version récente de Firefox, Chrome, Edge ou Safari.",
            ),
            ErreurRendu::Shader(s) => write!(f, "Erreur de compilation graphique : {s}"),
            ErreurRendu::Ressource(s) => {
                write!(f, "Impossible de créer la ressource graphique « {s} »")
            }
        }
    }
}

impl From<ErreurRendu> for JsValue {
    fn from(e: ErreurRendu) -> JsValue {
        JsValue::from_str(&e.to_string())
    }
}

/// Statistiques de la dernière image.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub appels: u32,
    pub immeubles_proches: u32,
    pub immeubles_lointains: u32,
    pub tuiles_visibles: u32,
}

/// Vue en octets d'une tranche de structures `#[repr(C)]` sans pointeurs.
fn octets<T: Copy>(s: &[T]) -> &[u8] {
    // SAFETY : T est Copy et #[repr(C)] (types du crate pave-ville), lecture seule.
    unsafe { std::slice::from_raw_parts(s.as_ptr() as *const u8, std::mem::size_of_val(s)) }
}

fn tampon(gl: &Gl, cible: u32, donnees: &[u8], usage: u32) -> Result<WebGlBuffer, ErreurRendu> {
    let b = gl.create_buffer().ok_or(ErreurRendu::Ressource("tampon"))?;
    gl.bind_buffer(cible, Some(&b));
    // SAFETY : la vue sur la mémoire wasm est utilisée immédiatement, sans allocation entre deux.
    unsafe { gl.buffer_data_with_array_buffer_view(cible, &Uint8Array::view(donnees), usage) };
    Ok(b)
}

fn programme(gl: &Gl, vs: &str, fs: &str, defines: &str) -> Result<WebGlProgram, ErreurRendu> {
    let src_vs = format!("{ENTETE}{defines}{vs}");
    let src_fs = format!("{ENTETE}{defines}{COMMUN_FS}{fs}");
    let shader = |kind, src: &str| -> Result<_, ErreurRendu> {
        let s = gl
            .create_shader(kind)
            .ok_or(ErreurRendu::Ressource("shader"))?;
        gl.shader_source(&s, src);
        gl.compile_shader(&s);
        if !gl
            .get_shader_parameter(&s, Gl::COMPILE_STATUS)
            .as_bool()
            .unwrap_or(false)
        {
            return Err(ErreurRendu::Shader(
                gl.get_shader_info_log(&s).unwrap_or_default(),
            ));
        }
        Ok(s)
    };
    let p = gl
        .create_program()
        .ok_or(ErreurRendu::Ressource("programme"))?;
    gl.attach_shader(&p, &shader(Gl::VERTEX_SHADER, &src_vs)?);
    gl.attach_shader(&p, &shader(Gl::FRAGMENT_SHADER, &src_fs)?);
    gl.link_program(&p);
    if !gl
        .get_program_parameter(&p, Gl::LINK_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        return Err(ErreurRendu::Shader(
            gl.get_program_info_log(&p).unwrap_or_default(),
        ));
    }
    let bloc = gl.get_uniform_block_index(&p, "Scene");
    if bloc != Gl::INVALID_INDEX {
        gl.uniform_block_binding(&p, bloc, 0);
    }
    Ok(p)
}

/// (location, composantes, type, normalisé, décalage)
type Attr = (u32, i32, u32, bool, i32);

fn attributs(gl: &Gl, attrs: &[Attr], stride: i32, base: i32, diviseur: u32) {
    for &(loc, n, ty, norm, off) in attrs {
        gl.enable_vertex_attrib_array(loc);
        gl.vertex_attrib_pointer_with_i32(loc, n, ty, norm, stride, base + off);
        gl.vertex_attrib_divisor(loc, diviseur);
    }
}

const ATTR_IMMEUBLE: &[Attr] = &[
    (1, 4, Gl::FLOAT, false, 0),
    (2, 3, Gl::FLOAT, false, 16),
    (3, 4, Gl::UNSIGNED_BYTE, false, 28),
];
const TAILLE_IMMEUBLE: i32 = std::mem::size_of::<Immeuble>() as i32;
const ATTR_ARBRE: &[Attr] = &[
    (1, 3, Gl::FLOAT, false, 0),
    (2, 4, Gl::UNSIGNED_BYTE, true, 12),
];
const TAILLE_ARBRE: i32 = std::mem::size_of::<Arbre>() as i32;

/// Ajoute une boîte orientée dans le gabarit d'immeuble 3D détaillé.
/// Format sommet : `[sx, sy, h_mult, z_off, nx, ny, nz, part_id]`.
#[allow(clippy::too_many_arguments)]
fn push_boite_imm(
    v: &mut Vec<f32>,
    idx: &mut Vec<u16>,
    x0: f32,
    x1: f32,
    y0: f32,
    y1: f32,
    hm: f32,
    z0: f32,
    z1: f32,
    part: f32,
) {
    let faces: [([f32; 3], [[f32; 3]; 4]); 5] = [
        (
            [0.0, -1.0, 0.0],
            [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]],
        ),
        (
            [0.0, 1.0, 0.0],
            [[x1, y1, z0], [x0, y1, z0], [x0, y1, z1], [x1, y1, z1]],
        ),
        (
            [-1.0, 0.0, 0.0],
            [[x0, y1, z0], [x0, y0, z0], [x0, y0, z1], [x0, y1, z1]],
        ),
        (
            [1.0, 0.0, 0.0],
            [[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]],
        ),
        (
            [0.0, 0.0, 1.0],
            [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
        ),
    ];
    for (n, q) in faces {
        let b = (v.len() / 8) as u16;
        for p in q {
            v.extend_from_slice(&[p[0], p[1], hm, p[2], n[0], n[1], n[2], part]);
        }
        idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
}

/// Gabarit d'immeuble haussmannien 3D détaillé :
/// corps principal (9 faces) + corniche 3D + balcons 2e et 5e étages + garde-corps fer forgé
/// + chaises de bistrot, tables rondes et jardinières fleuries sur les balcons
/// + store banne de boutique + 3 lucarnes 3D + 2 cheminées en brique avec mitrons.
fn gabarit_immeuble() -> (Vec<f32>, Vec<u16>) {
    let mut v = Vec::with_capacity(2400);
    let mut idx = Vec::with_capacity(600);

    // 1. Corps principal (9 faces : 4 murs, 2 brisis, terrasson, 2 pignons de toit).
    type FaceGabarit = ([f32; 3], [(f32, f32, f32, f32); 4]);
    let faces: [FaceGabarit; 9] = [
        (
            [0.0, -1.0, 0.0],
            [
                (-1.0, -1.0, 0.0, 0.0),
                (1.0, -1.0, 0.0, 0.0),
                (1.0, -1.0, 1.0, 0.0),
                (-1.0, -1.0, 1.0, 0.0),
            ],
        ),
        (
            [0.0, 1.0, 0.0],
            [
                (1.0, 1.0, 0.0, 0.0),
                (-1.0, 1.0, 0.0, 0.0),
                (-1.0, 1.0, 1.0, 0.0),
                (1.0, 1.0, 1.0, 0.0),
            ],
        ),
        (
            [-1.0, 0.0, 0.0],
            [
                (-1.0, 1.0, 0.0, 0.0),
                (-1.0, -1.0, 0.0, 0.0),
                (-1.0, -1.0, 1.0, 0.0),
                (-1.0, 1.0, 1.0, 0.0),
            ],
        ),
        (
            [1.0, 0.0, 0.0],
            [
                (1.0, -1.0, 0.0, 0.0),
                (1.0, 1.0, 0.0, 0.0),
                (1.0, 1.0, 1.0, 0.0),
                (1.0, -1.0, 1.0, 0.0),
            ],
        ),
        (
            [0.0, -0.9, 0.4],
            [
                (-1.0, -1.0, 1.0, 0.0),
                (1.0, -1.0, 1.0, 0.0),
                (1.0, -1.0, 1.0, 4.6),
                (-1.0, -1.0, 1.0, 4.6),
            ],
        ),
        (
            [0.0, 0.9, 0.4],
            [
                (1.0, 1.0, 1.0, 0.0),
                (-1.0, 1.0, 1.0, 0.0),
                (-1.0, 1.0, 1.0, 4.6),
                (1.0, 1.0, 1.0, 4.6),
            ],
        ),
        (
            [0.0, 0.0, 1.0],
            [
                (-1.0, -1.0, 1.0, 4.6),
                (1.0, -1.0, 1.0, 4.6),
                (1.0, 1.0, 1.0, 4.6),
                (-1.0, 1.0, 1.0, 4.6),
            ],
        ),
        (
            [-1.0, 0.0, 0.0],
            [
                (-1.0, 1.0, 1.0, 0.0),
                (-1.0, -1.0, 1.0, 0.0),
                (-1.0, -1.0, 1.0, 4.6),
                (-1.0, 1.0, 1.0, 4.6),
            ],
        ),
        (
            [1.0, 0.0, 0.0],
            [
                (1.0, -1.0, 1.0, 0.0),
                (1.0, 1.0, 1.0, 0.0),
                (1.0, 1.0, 1.0, 4.6),
                (1.0, -1.0, 1.0, 4.6),
            ],
        ),
    ];
    for (f, (n, q)) in faces.iter().enumerate() {
        let b = (v.len() / 8) as u16;
        for &(x, y, hm, zo) in q {
            v.extend_from_slice(&[x, y, hm, zo, n[0], n[1], n[2], f as f32]);
        }
        idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }

    // 2. Grande corniche moulurée 3D en saillie (débord 0,65 m => sy = -1.065)
    push_boite_imm(
        &mut v, &mut idx, -1.01, 1.01, -1.065, -1.0, 1.0, -0.55, 0.08, 10.0,
    );

    // 3. Balcons filants 3D au 2e étage (z = 6.5 m) et au 5e étage (z = H - 3.6 m)
    for &(hm, z_base) in &[(0.0f32, 6.55f32), (1.0f32, -3.65f32)] {
        // Dalle de pierre (débord 1,18 m => sy = -1.118)
        push_boite_imm(
            &mut v,
            &mut idx,
            -0.96,
            0.96,
            -1.118,
            -1.0,
            hm,
            z_base,
            z_base + 0.24,
            10.0,
        );
        // Garde-corps en fer forgé (avant + côtés)
        push_boite_imm(
            &mut v,
            &mut idx,
            -0.96,
            0.96,
            -1.118,
            -1.106,
            hm,
            z_base + 0.24,
            z_base + 1.15,
            11.0,
        );
        push_boite_imm(
            &mut v,
            &mut idx,
            -0.96,
            -0.93,
            -1.118,
            -1.0,
            hm,
            z_base + 0.24,
            z_base + 1.15,
            11.0,
        );
        push_boite_imm(
            &mut v,
            &mut idx,
            0.93,
            0.96,
            -1.118,
            -1.0,
            hm,
            z_base + 0.24,
            z_base + 1.15,
            11.0,
        );
        // Table de bistrot ronde (pied + plateau) posée sur le balcon
        push_boite_imm(
            &mut v,
            &mut idx,
            -0.06,
            0.06,
            -1.072,
            -1.050,
            hm,
            z_base + 0.24,
            z_base + 0.88,
            12.0,
        );
        push_boite_imm(
            &mut v,
            &mut idx,
            -0.15,
            0.15,
            -1.095,
            -1.030,
            hm,
            z_base + 0.88,
            z_base + 0.98,
            12.0,
        );
        // Deux chaises de bistrot (assise + dossier) de chaque côté de la table !
        for sx in [-0.30f32, 0.22] {
            push_boite_imm(
                &mut v,
                &mut idx,
                sx,
                sx + 0.12,
                -1.088,
                -1.038,
                hm,
                z_base + 0.24,
                z_base + 0.66,
                12.0,
            );
            push_boite_imm(
                &mut v,
                &mut idx,
                sx + 0.01,
                sx + 0.11,
                -1.088,
                -1.074,
                hm,
                z_base + 0.66,
                z_base + 1.12,
                12.0,
            );
        }
        // Deux jardinières en terre cuite garnies de géraniums aux extrémités du balcon
        for sx in [-0.84f32, 0.56] {
            push_boite_imm(
                &mut v,
                &mut idx,
                sx,
                sx + 0.28,
                -1.108,
                -1.078,
                hm,
                z_base + 0.85,
                z_base + 1.16,
                13.0,
            );
            push_boite_imm(
                &mut v,
                &mut idx,
                sx - 0.02,
                sx + 0.30,
                -1.114,
                -1.072,
                hm,
                z_base + 1.16,
                z_base + 1.46,
                13.0,
            );
        }
    }

    // 4. Store banne rayé parisien incliné au-dessus des vitrines (rez-de-chaussée)
    {
        let b = (v.len() / 8) as u16;
        let q = [
            (-0.92, -1.165, 0.0, 2.85),
            (0.92, -1.165, 0.0, 2.85),
            (0.92, -1.0, 0.0, 3.65),
            (-0.92, -1.0, 0.0, 3.65),
        ];
        for (x, y, hm, zo) in q {
            v.extend_from_slice(&[x, y, hm, zo, 0.0, -0.45, 0.89, 14.0]);
        }
        idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
        // Lambrequin vertical avant du store
        push_boite_imm(
            &mut v, &mut idx, -0.92, 0.92, -1.168, -1.160, 0.0, 2.58, 2.85, 14.0,
        );
    }

    // 5. Trois lucarnes 3D en saillie sur le brisis de toit
    for cx in [-0.58f32, 0.0, 0.58] {
        push_boite_imm(
            &mut v,
            &mut idx,
            cx - 0.14,
            cx + 0.14,
            -1.015,
            -0.82,
            1.0,
            0.55,
            2.95,
            15.0,
        );
    }

    // 6. Deux souches de cheminées en brique + mitrons terre cuite sur le toit
    for cx in [-0.48f32, 0.44] {
        push_boite_imm(
            &mut v,
            &mut idx,
            cx - 0.045,
            cx + 0.045,
            -0.15,
            0.15,
            1.0,
            4.2,
            5.9,
            16.0,
        );
        push_boite_imm(
            &mut v,
            &mut idx,
            cx - 0.025,
            cx + 0.025,
            -0.09,
            0.09,
            1.0,
            5.9,
            6.4,
            16.0,
        );
    }

    (v, idx)
}

/// Gabarit lointain : boîte à 8 sommets (murs + toit).
fn gabarit_lointain() -> (Vec<i8>, Vec<u16>) {
    let mut v = Vec::with_capacity(32);
    for z in [0i8, 2] {
        for (x, y) in [(-1i8, -1i8), (1, -1), (1, 1), (-1, 1)] {
            v.extend_from_slice(&[x, y, z, 0]);
        }
    }
    // bas : 0..4, haut : 4..8 (ordre trigonométrique vu de dessus)
    let idx = vec![
        0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6, 3, 0, 4, 3, 4, 7, 4, 5, 6, 4, 6, 7,
    ];
    (v, idx)
}

/// Arbre 3D : tronc brun à 6 faces + houppier feuillu à 2 lobes organiques.
/// Format sommet : `[x, y, z, mat]` (mat = 0 tronc, 1 feuillage).
fn gabarit_arbre() -> (Vec<f32>, Vec<u16>) {
    let mut v = Vec::with_capacity(200);
    let mut idx = Vec::with_capacity(180);
    // Tronc (rayon 0.16 * r, z = 0..1)
    let base = 0u16;
    for k in 0..6 {
        let a = k as f32 * core::f32::consts::TAU / 6.0;
        let (s, c) = a.sin_cos();
        v.extend_from_slice(&[c * 0.16, s * 0.16, 0.0, 0.0]);
        v.extend_from_slice(&[c * 0.11, s * 0.11, 1.0, 0.0]);
    }
    for k in 0..6u16 {
        let n = (k + 1) % 6;
        let (a0, a1, b0, b1) = (
            base + k * 2,
            base + k * 2 + 1,
            base + n * 2,
            base + n * 2 + 1,
        );
        idx.extend_from_slice(&[a0, b0, b1, a0, b1, a1]);
    }
    // Deux lobes de feuillage superposés (plus naturel et volumineux qu'un seul octaèdre)
    for &(ox, oy, oz, sc) in &[(0.0f32, 0.0f32, 0.0f32, 1.0f32), (0.18, -0.14, 0.42, 0.72)] {
        let b = (v.len() / 4) as u16;
        for k in 0..8 {
            let a = k as f32 * core::f32::consts::TAU / 8.0;
            v.extend_from_slice(&[ox + a.cos() * sc, oy + a.sin() * sc, oz, 1.0]);
        }
        v.extend_from_slice(&[ox, oy, oz + sc, 1.0, ox, oy, oz - sc * 0.85, 1.0]);
        for k in 0..8u16 {
            let n = (k + 1) % 8;
            idx.extend_from_slice(&[b + k, b + n, b + 8, b + n, b + k, b + 9]);
        }
    }
    (v, idx)
}

/// Figurine 3D d'un manifestant : jambes, bassin, torse, bras articulés, tête, puis
/// accessoires (pancarte, drapeau, chaussures, mains, cheveux/bonnet, sac à dos).
/// Avant = +x, gauche = +y. Format sommet : `[x, y, z, part, nx, ny, nz]`.
/// Parts : 0/1 jambes, 2 torse, 3 tête, 4 pancarte, 5/6 bras, 7 cheveux, 8 sac,
/// 9 drapeau (mât), 10 bassin, 11/12 chaussures, 13/14 mains, 15 drapeau (tissu), 16 col.
fn gabarit_agent() -> (Vec<f32>, Vec<u16>, i32) {
    let mut v: Vec<f32> = Vec::with_capacity(2400);
    let mut idx: Vec<u16> = Vec::with_capacity(1400);
    let boite = |v: &mut Vec<f32>,
                 idx: &mut Vec<u16>,
                 (x0, x1): (f32, f32),
                 (y0, y1): (f32, f32),
                 (z0, z1): (f32, f32),
                 part: f32| {
        let faces: [([f32; 3], [[f32; 3]; 4]); 5] = [
            (
                [0.0, -1.0, 0.0],
                [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]],
            ),
            (
                [0.0, 1.0, 0.0],
                [[x1, y1, z0], [x0, y1, z0], [x0, y1, z1], [x1, y1, z1]],
            ),
            (
                [-1.0, 0.0, 0.0],
                [[x0, y1, z0], [x0, y0, z0], [x0, y0, z1], [x0, y1, z1]],
            ),
            (
                [1.0, 0.0, 0.0],
                [[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]],
            ),
            (
                [0.0, 0.0, 1.0],
                [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
            ),
        ];
        for (n, q) in faces {
            let b = (v.len() / 7) as u16;
            for p in q {
                v.extend_from_slice(&[p[0], p[1], p[2], part, n[0], n[1], n[2]]);
            }
            idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
        }
    };
    let (v_, i_) = (&mut v, &mut idx);
    // --- Cœur (toujours dessiné)
    boite(v_, i_, (-0.09, 0.09), (0.03, 0.17), (0.08, 0.90), 0.0); // jambe gauche
    boite(v_, i_, (-0.09, 0.09), (-0.17, -0.03), (0.08, 0.90), 1.0); // jambe droite
    boite(v_, i_, (-0.11, 0.11), (-0.19, 0.19), (0.84, 1.02), 10.0); // bassin
    boite(v_, i_, (-0.13, 0.13), (-0.22, 0.22), (1.00, 1.50), 2.0); // torse
    boite(v_, i_, (-0.10, 0.08), (0.23, 0.33), (0.92, 1.48), 5.0); // bras gauche
    boite(v_, i_, (-0.10, 0.08), (-0.33, -0.23), (0.92, 1.48), 6.0); // bras droit
    boite(v_, i_, (-0.11, 0.11), (-0.10, 0.10), (1.54, 1.80), 3.0); // tête
    // Pancarte : manche + panneau double face (au-dessus de la tête, face à l'avant)
    boite(v_, i_, (0.30, 0.35), (-0.03, 0.03), (1.40, 2.40), 4.0);
    boite(v_, i_, (0.28, 0.37), (-0.46, 0.46), (2.12, 2.74), 4.0);
    // Drapeau : mât tenu à bout de bras + tissu (ondule dans le shader)
    boite(v_, i_, (0.48, 0.52), (-0.30, -0.26), (0.70, 3.25), 9.0);
    let coeur = idx.len() as i32;
    let (v_, i_) = (&mut v, &mut idx);
    // Tissu du drapeau en bandes (pour pouvoir onduler)
    for k in 0..4 {
        let x0 = 0.48 - k as f32 * 0.22;
        boite(v_, i_, (x0 - 0.22, x0), (-0.29, -0.27), (2.55, 3.20), 15.0);
    }
    // --- Détails (proches seulement)
    boite(v_, i_, (-0.10, 0.17), (0.04, 0.16), (0.0, 0.10), 11.0); // chaussure gauche
    boite(v_, i_, (-0.10, 0.17), (-0.16, -0.04), (0.0, 0.10), 12.0); // chaussure droite
    boite(v_, i_, (-0.06, 0.07), (0.24, 0.32), (0.80, 0.93), 13.0); // main gauche
    boite(v_, i_, (-0.06, 0.07), (-0.32, -0.24), (0.80, 0.93), 14.0); // main droite
    boite(v_, i_, (-0.13, 0.08), (-0.12, 0.12), (1.70, 1.86), 7.0); // cheveux / bonnet
    boite(v_, i_, (-0.30, -0.13), (-0.16, 0.16), (1.06, 1.44), 8.0); // sac à dos
    boite(v_, i_, (-0.08, 0.08), (-0.07, 0.07), (1.48, 1.56), 16.0); // cou / écharpe
    (v, idx, coeur)
}

struct Immeubles {
    proche: WebGlVertexArrayObject,
    loin: WebGlVertexArrayObject,
    ombre: WebGlVertexArrayObject,
    instances: WebGlBuffer,
}

struct Arbres {
    vao: WebGlVertexArrayObject,
    ombre: WebGlVertexArrayObject,
    instances: WebGlBuffer,
}

struct Maillage {
    vao: WebGlVertexArrayObject,
    ombre: WebGlVertexArrayObject,
    n: i32,
}

struct MaillageDynamique {
    vao: WebGlVertexArrayObject,
    ombre: WebGlVertexArrayObject,
    sommets: WebGlBuffer,
    indices: WebGlBuffer,
    n: i32,
}

struct CalqueGl {
    vao: WebGlVertexArrayObject,
    tampon: WebGlBuffer,
    n: i32,
}

struct Agents {
    vao: WebGlVertexArrayObject,
    tampon: WebGlBuffer,
    data: Vec<u32>,
    count: usize,
    n_idx: i32,
    n_idx_coeur: i32,
}

struct Programmes {
    sol: WebGlProgram,
    imm: WebGlProgram,
    imm_loin: WebGlProgram,
    ombre_imm: WebGlProgram,
    arbre: WebGlProgram,
    ombre_arbre: WebGlProgram,
    maillage: WebGlProgram,
    ombre_maillage: WebGlProgram,
    agent: WebGlProgram,
    calque: WebGlProgram,
}

/// Niveau de qualité graphique (étape 10 : qualité adaptative pour vieux PC et mobiles).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Qualite {
    Bas,
    Moyen,
    Eleve,
}

impl Qualite {
    pub fn depuis_str(s: &str) -> Self {
        match s {
            "bas" => Qualite::Bas,
            "moyen" => Qualite::Moyen,
            _ => Qualite::Eleve,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Qualite::Bas => "bas",
            Qualite::Moyen => "moyen",
            Qualite::Eleve => "eleve",
        }
    }
    pub fn distance_lod(self) -> f32 {
        match self {
            Qualite::Bas => 900.0,
            Qualite::Moyen => 1_450.0,
            Qualite::Eleve => DISTANCE_LOD,
        }
    }
}

/// Distance au-delà de laquelle une tuile est dessinée en version simplifiée (m).
const DISTANCE_LOD: f32 = 1_900.0;

pub struct Renderer {
    gl: Gl,
    p: Programmes,
    ubo: WebGlBuffer,
    scene: [f32; 44],
    sol: Option<(WebGlVertexArrayObject, i32)>,
    immeubles: Option<Immeubles>,
    arbres: Option<Arbres>,
    maillage: Option<Maillage>,
    mobilier: MaillageDynamique,
    unites: MaillageDynamique,
    calque: CalqueGl,
    agents: Agents,
    u_rayon: Option<WebGlUniformLocation>,
    tuiles: Vec<Tuile>,
    /// Plages visibles (début, fin, lointain) — pré-allouées.
    plages_imm: Vec<(u32, u32, bool)>,
    plages_arbres: Vec<(u32, u32)>,
    gabarits: [(WebGlBuffer, WebGlBuffer); 3],
    n_imm_proche: i32,
    n_arbre: i32,
    largeur: u32,
    hauteur: u32,
    qualite: Qualite,
    ombres: bool,
    pub stats: Stats,
}

impl Renderer {
    /// Crée le moteur de rendu. `max_agents` dimensionne le tampon d'agents.
    pub fn new(canvas: &HtmlCanvasElement, max_agents: usize) -> Result<Self, ErreurRendu> {
        let opts = Object::new();
        for (k, v) in [
            ("alpha", false),
            ("antialias", true),
            ("depth", true),
            ("stencil", true),
            ("premultipliedAlpha", false),
            ("preserveDrawingBuffer", false),
        ] {
            let _ = Reflect::set(&opts, &k.into(), &v.into());
        }
        let gl: Gl = canvas
            .get_context_with_context_options("webgl2", &opts)
            .ok()
            .flatten()
            .and_then(|c| c.dyn_into().ok())
            .ok_or(ErreurRendu::PasDeWebGl2)?;

        let p = Programmes {
            sol: programme(&gl, SOL_VS, SOL_FS, "")?,
            imm: programme(&gl, IMMEUBLE_VS, IMMEUBLE_FS, "")?,
            imm_loin: programme(
                &gl,
                &format!("{GABARIT}{IMMEUBLE_LOIN_VS}"),
                IMMEUBLE_LOIN_FS,
                "",
            )?,
            ombre_imm: programme(&gl, &format!("{GABARIT}{OMBRE_IMMEUBLE_VS}"), OMBRE_FS, "")?,
            arbre: programme(&gl, ARBRE_VS, ARBRE_FS, "")?,
            ombre_arbre: programme(&gl, ARBRE_VS, OMBRE_FS, "#define OMBRE 1\n")?,
            maillage: programme(&gl, MAILLAGE_VS, MAILLAGE_FS, "")?,
            ombre_maillage: programme(&gl, MAILLAGE_VS, OMBRE_FS, "#define OMBRE 1\n")?,
            agent: programme(&gl, AGENT_VS, AGENT_FS, "")?,
            calque: programme(&gl, CALQUE_VS, CALQUE_FS, "")?,
        };

        let ubo = gl
            .create_buffer()
            .ok_or(ErreurRendu::Ressource("uniformes"))?;
        gl.bind_buffer(Gl::UNIFORM_BUFFER, Some(&ubo));
        gl.buffer_data_with_i32(Gl::UNIFORM_BUFFER, 44 * 4, Gl::DYNAMIC_DRAW);
        gl.bind_buffer_base(Gl::UNIFORM_BUFFER, 0, Some(&ubo));

        let (gv, gi) = gabarit_immeuble();
        let (lv, li) = gabarit_lointain();
        let (av, ai) = gabarit_arbre();
        let n_imm_proche = gi.len() as i32;
        let n_arbre = ai.len() as i32;
        let gabarits = [
            (
                tampon(&gl, Gl::ARRAY_BUFFER, octets(&gv), Gl::STATIC_DRAW)?,
                tampon(&gl, Gl::ELEMENT_ARRAY_BUFFER, octets(&gi), Gl::STATIC_DRAW)?,
            ),
            (
                tampon(&gl, Gl::ARRAY_BUFFER, octets(&lv), Gl::STATIC_DRAW)?,
                tampon(&gl, Gl::ELEMENT_ARRAY_BUFFER, octets(&li), Gl::STATIC_DRAW)?,
            ),
            (
                tampon(&gl, Gl::ARRAY_BUFFER, octets(&av), Gl::STATIC_DRAW)?,
                tampon(&gl, Gl::ELEMENT_ARRAY_BUFFER, octets(&ai), Gl::STATIC_DRAW)?,
            ),
        ];

        // Maillages dynamiques (mobilier urbain + unités de police / véhicules / drones).
        let creer_dyn = |nom: &'static str| -> Result<MaillageDynamique, ErreurRendu> {
            let sommets = gl.create_buffer().ok_or(ErreurRendu::Ressource(nom))?;
            gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&sommets));
            gl.buffer_data_with_i32(Gl::ARRAY_BUFFER, 0, Gl::DYNAMIC_DRAW);
            let indices = gl.create_buffer().ok_or(ErreurRendu::Ressource(nom))?;
            gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&indices));
            gl.buffer_data_with_i32(Gl::ELEMENT_ARRAY_BUFFER, 0, Gl::DYNAMIC_DRAW);
            let mut vaos = Vec::with_capacity(2);
            let t_m = std::mem::size_of::<SommetMaillage>() as i32;
            for _ in 0..2 {
                let v = gl
                    .create_vertex_array()
                    .ok_or(ErreurRendu::Ressource("VAO"))?;
                gl.bind_vertex_array(Some(&v));
                gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&sommets));
                attributs(
                    &gl,
                    &[
                        (0, 3, Gl::FLOAT, false, 0),
                        (1, 4, Gl::BYTE, true, 12),
                        (2, 4, Gl::UNSIGNED_BYTE, true, 16),
                    ],
                    t_m,
                    0,
                    0,
                );
                gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&indices));
                vaos.push(v);
            }
            gl.bind_vertex_array(None);
            let (ombre, vao) = (vaos.pop().unwrap(), vaos.pop().unwrap());
            Ok(MaillageDynamique {
                vao,
                ombre,
                sommets,
                indices,
                n: 0,
            })
        };
        let mobilier = creer_dyn("mobilier")?;
        let unites = creer_dyn("unites")?;

        // Calques tactiques (zones sensibles, graphe des rues, parcours animé).
        let calque_vao = gl
            .create_vertex_array()
            .ok_or(ErreurRendu::Ressource("VAO"))?;
        gl.bind_vertex_array(Some(&calque_vao));
        let calque_tampon = gl.create_buffer().ok_or(ErreurRendu::Ressource("calque"))?;
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&calque_tampon));
        gl.buffer_data_with_i32(Gl::ARRAY_BUFFER, 0, Gl::DYNAMIC_DRAW);
        let t_c = std::mem::size_of::<SommetCalque>() as i32;
        attributs(
            &gl,
            &[
                (0, 3, Gl::FLOAT, false, 0),
                (1, 4, Gl::UNSIGNED_BYTE, true, 12),
                (2, 1, Gl::FLOAT, false, 16),
                (3, 1, Gl::FLOAT, false, 20),
            ],
            t_c,
            0,
            0,
        );
        gl.bind_vertex_array(None);
        let calque = CalqueGl {
            vao: calque_vao,
            tampon: calque_tampon,
            n: 0,
        };

        // Agents : figurines 3D instanciées (jambes animées, torse, tête, pancarte).
        let (fv, fi, coeur) = gabarit_agent();
        let fig_v = tampon(&gl, Gl::ARRAY_BUFFER, octets(&fv), Gl::STATIC_DRAW)?;
        let fig_i = tampon(&gl, Gl::ELEMENT_ARRAY_BUFFER, octets(&fi), Gl::STATIC_DRAW)?;
        let vao = gl
            .create_vertex_array()
            .ok_or(ErreurRendu::Ressource("VAO"))?;
        gl.bind_vertex_array(Some(&vao));
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&fig_v));
        attributs(
            &gl,
            &[(0, 4, Gl::FLOAT, false, 0), (3, 3, Gl::FLOAT, false, 16)],
            28,
            0,
            0,
        );
        gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&fig_i));
        let cap = max_agents.max(1);
        let tampon_agents = gl.create_buffer().ok_or(ErreurRendu::Ressource("agents"))?;
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&tampon_agents));
        gl.buffer_data_with_i32(Gl::ARRAY_BUFFER, (cap * 12) as i32, Gl::DYNAMIC_DRAW);
        attributs(
            &gl,
            &[
                (1, 2, Gl::FLOAT, false, 0),
                (2, 4, Gl::UNSIGNED_BYTE, true, 8),
            ],
            12,
            0,
            1,
        );
        gl.bind_vertex_array(None);
        let u_rayon = gl.get_uniform_location(&p.agent, "u_rayon");

        Ok(Renderer {
            gl,
            p,
            ubo,
            scene: [0.0; 44],
            sol: None,
            immeubles: None,
            arbres: None,
            maillage: None,
            mobilier,
            unites,
            calque,
            agents: Agents {
                vao,
                tampon: tampon_agents,
                data: vec![0; cap * 3],
                count: 0,
                n_idx: fi.len() as i32,
                n_idx_coeur: coeur,
            },
            u_rayon,
            tuiles: Vec::new(),
            plages_imm: Vec::with_capacity(512),
            plages_arbres: Vec::with_capacity(512),
            gabarits,
            n_imm_proche,
            n_arbre,
            largeur: canvas.width(),
            hauteur: canvas.height(),
            qualite: Qualite::Eleve,
            ombres: true,
            stats: Stats::default(),
        })
    }

    pub fn set_qualite(&mut self, q: Qualite) {
        self.qualite = q;
    }

    /// Active ou coupe les ombres portées (réglage joueur, indépendant de la qualité).
    pub fn set_ombres(&mut self, actif: bool) {
        self.ombres = actif;
    }

    pub fn qualite(&self) -> Qualite {
        self.qualite
    }

    pub fn resize(&mut self, largeur: u32, hauteur: u32) {
        self.largeur = largeur.max(1);
        self.hauteur = hauteur.max(1);
    }

    pub fn aspect(&self) -> f32 {
        self.largeur as f32 / self.hauteur as f32
    }

    /// Envoie le sol (triangles colorés) au GPU.
    pub fn charger_sol(&mut self, sol: &[SommetSol]) -> Result<(), ErreurRendu> {
        let gl = &self.gl;
        let vao = gl
            .create_vertex_array()
            .ok_or(ErreurRendu::Ressource("VAO"))?;
        gl.bind_vertex_array(Some(&vao));
        tampon(gl, Gl::ARRAY_BUFFER, octets(sol), Gl::STATIC_DRAW)?;
        attributs(
            gl,
            &[
                (0, 2, Gl::FLOAT, false, 0),
                (1, 4, Gl::UNSIGNED_BYTE, true, 8),
                (2, 1, Gl::UNSIGNED_BYTE, false, 12),
            ],
            16,
            0,
            0,
        );
        gl.bind_vertex_array(None);
        self.sol = Some((vao, sol.len() as i32));
        Ok(())
    }

    /// Envoie toute la ville au GPU (une fois, au chargement).
    pub fn charger_ville(&mut self, v: &Ville) -> Result<(), ErreurRendu> {
        self.charger_sol(&v.sol)?;
        let gl = self.gl.clone();
        let vao_gabarit =
            |g: usize, attr: &[Attr], stride: i32| -> Result<WebGlVertexArrayObject, ErreurRendu> {
                let vao = gl
                    .create_vertex_array()
                    .ok_or(ErreurRendu::Ressource("VAO"))?;
                gl.bind_vertex_array(Some(&vao));
                gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.gabarits[g].0));
                attributs(&gl, attr, stride, 0, 0);
                gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&self.gabarits[g].1));
                Ok(vao)
            };
        // Immeubles : proche (gabarit 3D f32 avec balcons/chaises/stores/cheminées), loin & ombre (boîte légère i8)
        let instances = tampon(&gl, Gl::ARRAY_BUFFER, octets(&v.immeubles), Gl::STATIC_DRAW)?;
        let proche = vao_gabarit(
            0,
            &[(0, 4, Gl::FLOAT, false, 0), (4, 4, Gl::FLOAT, false, 16)],
            32,
        )?;
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&instances));
        attributs(&gl, ATTR_IMMEUBLE, TAILLE_IMMEUBLE, 0, 1);

        let mut vaos = Vec::with_capacity(2);
        for _ in 0..2 {
            let vao = vao_gabarit(1, &[(0, 4, Gl::BYTE, false, 0)], 4)?;
            gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&instances));
            attributs(&gl, ATTR_IMMEUBLE, TAILLE_IMMEUBLE, 0, 1);
            vaos.push(vao);
        }
        let (ombre, loin) = (vaos.pop().unwrap(), vaos.pop().unwrap());
        self.immeubles = Some(Immeubles {
            proche,
            loin,
            ombre,
            instances,
        });
        // Arbres 3D (tronc + feuillage : vec4)
        let instances = tampon(&gl, Gl::ARRAY_BUFFER, octets(&v.arbres), Gl::STATIC_DRAW)?;
        let mut vaos = Vec::with_capacity(2);
        for _ in 0..2 {
            let vao = vao_gabarit(2, &[(0, 4, Gl::FLOAT, false, 0)], 16)?;
            gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&instances));
            attributs(&gl, ATTR_ARBRE, TAILLE_ARBRE, 0, 1);
            vaos.push(vao);
        }
        let (ombre, vao) = (vaos.pop().unwrap(), vaos.pop().unwrap());
        self.arbres = Some(Arbres {
            vao,
            ombre,
            instances,
        });
        // Monuments (détacher le VAO précédent avant de lier ELEMENT_ARRAY_BUFFER)
        gl.bind_vertex_array(None);
        let m = &v.monuments;
        let sommets = tampon(&gl, Gl::ARRAY_BUFFER, octets(&m.sommets), Gl::STATIC_DRAW)?;
        let indices = tampon(
            &gl,
            Gl::ELEMENT_ARRAY_BUFFER,
            octets(&m.indices),
            Gl::STATIC_DRAW,
        )?;
        let mut vaos = Vec::with_capacity(2);
        for _ in 0..2 {
            let vao = gl
                .create_vertex_array()
                .ok_or(ErreurRendu::Ressource("VAO"))?;
            gl.bind_vertex_array(Some(&vao));
            gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&sommets));
            let t = std::mem::size_of::<SommetMaillage>() as i32;
            attributs(
                &gl,
                &[
                    (0, 3, Gl::FLOAT, false, 0),
                    (1, 4, Gl::BYTE, true, 12),
                    (2, 4, Gl::UNSIGNED_BYTE, true, 16),
                ],
                t,
                0,
                0,
            );
            gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&indices));
            vaos.push(vao);
        }
        let (ombre, vao) = (vaos.pop().unwrap(), vaos.pop().unwrap());
        self.maillage = Some(Maillage {
            vao,
            ombre,
            n: m.indices.len() as i32,
        });
        gl.bind_vertex_array(None);
        self.tuiles = v.tuiles.clone();
        Ok(())
    }

    /// Remplit les instances d'agents, sans allocation. `f(i)` renvoie (x, y, couleur).
    pub fn set_agents(&mut self, n: usize, mut f: impl FnMut(usize) -> (f32, f32, u32)) {
        let cap = self.agents.data.len() / 3;
        let n = n.min(cap);
        let d = &mut self.agents.data;
        for i in 0..n {
            let (x, y, c) = f(i);
            d[i * 3] = x.to_bits();
            d[i * 3 + 1] = y.to_bits();
            d[i * 3 + 2] = c;
        }
        self.agents.count = n;
    }

    fn remplir_scene(&mut self, cam: &Camera, l: &Lumiere, temps: f32) -> (glam::Mat4, Vec3) {
        let vp = cam.vue_projection(self.aspect());
        let oeil = cam.oeil();
        let s = &mut self.scene;
        s[..16].copy_from_slice(&vp.to_cols_array());
        let mut k = 16;
        let mut pousser = |v: [f32; 4]| {
            s[k..k + 4].copy_from_slice(&v);
            k += 4;
        };
        pousser([oeil.x, oeil.y, oeil.z, cam.distance]);
        pousser([l.soleil[0], l.soleil[1], l.soleil[2], 0.0]);
        pousser([
            l.couleur_soleil[0],
            l.couleur_soleil[1],
            l.couleur_soleil[2],
            0.0,
        ]);
        pousser([l.ambiant[0], l.ambiant[1], l.ambiant[2], 0.0]);
        pousser([l.brume[0], l.brume[1], l.brume[2], 0.0]);
        pousser([l.ombre[0], l.ombre[1], l.ombre[2], 0.0]);
        pousser([
            cam.distance * 1.6 + 400.0,
            cam.distance * 4.5 + 1800.0,
            l.nuit,
            temps,
        ]);
        (vp, oeil)
    }

    /// Dessine une image complète.
    pub fn draw(&mut self, cam: &Camera, lum: &Lumiere, temps: f32, rayon_agent: f32) {
        let (vp, oeil) = self.remplir_scene(cam, lum, temps);
        let gl = &self.gl;
        let mut stats = Stats::default();
        gl.bind_buffer(Gl::UNIFORM_BUFFER, Some(&self.ubo));
        // SAFETY : vue utilisée immédiatement (voir `tampon`).
        unsafe {
            gl.buffer_sub_data_with_i32_and_array_buffer_view(
                Gl::UNIFORM_BUFFER,
                0,
                &Float32Array::view(&self.scene),
            );
        }

        gl.viewport(0, 0, self.largeur as i32, self.hauteur as i32);
        let b = lum.brume;
        gl.clear_color(b[0], b[1], b[2], 1.0);
        gl.clear_depth(1.0);
        gl.clear_stencil(0);
        gl.depth_mask(true);
        gl.clear(Gl::COLOR_BUFFER_BIT | Gl::DEPTH_BUFFER_BIT | Gl::STENCIL_BUFFER_BIT);
        gl.disable(Gl::DEPTH_TEST);
        gl.disable(Gl::CULL_FACE);

        // 1. Sol
        if let Some((vao, n)) = &self.sol {
            gl.use_program(Some(&self.p.sol));
            gl.bind_vertex_array(Some(vao));
            gl.draw_arrays(Gl::TRIANGLES, 0, *n);
            stats.appels += 1;
        }

        // Tuiles visibles (avec une marge pour les ombres qui débordent).
        let frustum = Frustum::depuis(&vp);
        self.plages_imm.clear();
        self.plages_arbres.clear();
        for t in &self.tuiles {
            let min = Vec3::new(t.min[0] - 90.0, t.min[1] - 90.0, 0.0);
            let max = Vec3::new(t.max[0] + 90.0, t.max[1] + 90.0, t.hauteur_max);
            if !frustum.boite_visible(min, max) {
                continue;
            }
            stats.tuiles_visibles += 1;
            let c = Vec3::new(
                (t.min[0] + t.max[0]) * 0.5,
                (t.min[1] + t.max[1]) * 0.5,
                0.0,
            );
            let dist_tuile = c.distance(oeil);
            let loin = dist_tuile > self.qualite.distance_lod();
            if t.immeubles.1 > t.immeubles.0 {
                match self.plages_imm.last_mut() {
                    Some(p) if p.1 == t.immeubles.0 && p.2 == loin => p.1 = t.immeubles.1,
                    _ => self.plages_imm.push((t.immeubles.0, t.immeubles.1, loin)),
                }
            }
            let voir_arbres = self.qualite != Qualite::Bas || dist_tuile < 1_300.0;
            if voir_arbres && t.arbres.1 > t.arbres.0 {
                match self.plages_arbres.last_mut() {
                    Some(p) if p.1 == t.arbres.0 => p.1 = t.arbres.1,
                    _ => self.plages_arbres.push(t.arbres),
                }
            }
        }

        // 2. Ombres portées (pochoir : désactivées en qualité Bas pour les appareils faibles).
        if lum.nuit < 0.97 && self.qualite != Qualite::Bas && self.ombres {
            gl.enable(Gl::STENCIL_TEST);
            gl.stencil_func(Gl::EQUAL, 0, 0xff);
            gl.stencil_op(Gl::KEEP, Gl::KEEP, Gl::INCR);
            gl.enable(Gl::BLEND);
            gl.blend_func(Gl::DST_COLOR, Gl::ZERO);
            if let Some(im) = &self.immeubles {
                gl.use_program(Some(&self.p.ombre_imm));
                gl.bind_vertex_array(Some(&im.ombre));
                for &(a, b, _) in &self.plages_imm {
                    gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&im.instances));
                    attributs(
                        gl,
                        ATTR_IMMEUBLE,
                        TAILLE_IMMEUBLE,
                        a as i32 * TAILLE_IMMEUBLE,
                        1,
                    );
                    gl.draw_elements_instanced_with_i32(
                        Gl::TRIANGLES,
                        30,
                        Gl::UNSIGNED_SHORT,
                        0,
                        (b - a) as i32,
                    );
                    stats.appels += 1;
                }
            }
            if self.qualite == Qualite::Eleve
                && let Some(ar) = &self.arbres
            {
                gl.use_program(Some(&self.p.ombre_arbre));
                gl.bind_vertex_array(Some(&ar.ombre));
                for &(a, b) in &self.plages_arbres {
                    gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&ar.instances));
                    attributs(gl, ATTR_ARBRE, TAILLE_ARBRE, a as i32 * TAILLE_ARBRE, 1);
                    gl.draw_elements_instanced_with_i32(
                        Gl::TRIANGLES,
                        self.n_arbre,
                        Gl::UNSIGNED_SHORT,
                        0,
                        (b - a) as i32,
                    );
                    stats.appels += 1;
                }
            }
            if let Some(m) = &self.maillage {
                gl.use_program(Some(&self.p.ombre_maillage));
                gl.bind_vertex_array(Some(&m.ombre));
                gl.draw_elements_with_i32(Gl::TRIANGLES, m.n, Gl::UNSIGNED_INT, 0);
                stats.appels += 1;
            }
            if self.mobilier.n > 0 {
                gl.use_program(Some(&self.p.ombre_maillage));
                gl.bind_vertex_array(Some(&self.mobilier.ombre));
                gl.draw_elements_with_i32(Gl::TRIANGLES, self.mobilier.n, Gl::UNSIGNED_INT, 0);
                stats.appels += 1;
            }
            if self.unites.n > 0 {
                gl.use_program(Some(&self.p.ombre_maillage));
                gl.bind_vertex_array(Some(&self.unites.ombre));
                gl.draw_elements_with_i32(Gl::TRIANGLES, self.unites.n, Gl::UNSIGNED_INT, 0);
                stats.appels += 1;
            }
            gl.disable(Gl::BLEND);
            gl.disable(Gl::STENCIL_TEST);
        }

        // 3. Volumes, avec tampon de profondeur.
        gl.enable(Gl::DEPTH_TEST);
        gl.depth_func(Gl::LEQUAL);
        gl.enable(Gl::CULL_FACE);
        gl.cull_face(Gl::BACK);
        if let Some(im) = &self.immeubles {
            for loin in [false, true] {
                let (prog, vao, n) = if loin {
                    (&self.p.imm_loin, &im.loin, 30)
                } else {
                    (&self.p.imm, &im.proche, self.n_imm_proche)
                };
                gl.use_program(Some(prog));
                gl.bind_vertex_array(Some(vao));
                for &(a, b, l) in &self.plages_imm {
                    if l != loin {
                        continue;
                    }
                    gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&im.instances));
                    attributs(
                        gl,
                        ATTR_IMMEUBLE,
                        TAILLE_IMMEUBLE,
                        a as i32 * TAILLE_IMMEUBLE,
                        1,
                    );
                    gl.draw_elements_instanced_with_i32(
                        Gl::TRIANGLES,
                        n,
                        Gl::UNSIGNED_SHORT,
                        0,
                        (b - a) as i32,
                    );
                    stats.appels += 1;
                    if loin {
                        stats.immeubles_lointains += b - a;
                    } else {
                        stats.immeubles_proches += b - a;
                    }
                }
            }
        }
        if let Some(ar) = &self.arbres {
            gl.use_program(Some(&self.p.arbre));
            gl.bind_vertex_array(Some(&ar.vao));
            for &(a, b) in &self.plages_arbres {
                gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&ar.instances));
                attributs(gl, ATTR_ARBRE, TAILLE_ARBRE, a as i32 * TAILLE_ARBRE, 1);
                gl.draw_elements_instanced_with_i32(
                    Gl::TRIANGLES,
                    self.n_arbre,
                    Gl::UNSIGNED_SHORT,
                    0,
                    (b - a) as i32,
                );
                stats.appels += 1;
            }
        }
        gl.disable(Gl::CULL_FACE);
        if let Some(m) = &self.maillage {
            gl.use_program(Some(&self.p.maillage));
            gl.bind_vertex_array(Some(&m.vao));
            gl.draw_elements_with_i32(Gl::TRIANGLES, m.n, Gl::UNSIGNED_INT, 0);
            stats.appels += 1;
        }
        if self.mobilier.n > 0 {
            gl.use_program(Some(&self.p.maillage));
            gl.bind_vertex_array(Some(&self.mobilier.vao));
            gl.draw_elements_with_i32(Gl::TRIANGLES, self.mobilier.n, Gl::UNSIGNED_INT, 0);
            stats.appels += 1;
        }
        if self.unites.n > 0 {
            gl.use_program(Some(&self.p.maillage));
            gl.bind_vertex_array(Some(&self.unites.vao));
            gl.draw_elements_with_i32(Gl::TRIANGLES, self.unites.n, Gl::UNSIGNED_INT, 0);
            stats.appels += 1;
        }

        // 3 bis. Calques tactiques (zones sensibles, graphe des rues, parcours animé).
        if self.calque.n > 0 {
            gl.enable(Gl::BLEND);
            gl.blend_func(Gl::SRC_ALPHA, Gl::ONE_MINUS_SRC_ALPHA);
            gl.depth_mask(false);
            gl.use_program(Some(&self.p.calque));
            gl.bind_vertex_array(Some(&self.calque.vao));
            gl.draw_arrays(Gl::TRIANGLES, 0, self.calque.n);
            stats.appels += 1;
            gl.depth_mask(true);
            gl.disable(Gl::BLEND);
        }

        // 4. Foule : figurines 3D instanciées
        let ag = &self.agents;
        if ag.count > 0 {
            gl.use_program(Some(&self.p.agent));
            gl.uniform1f(self.u_rayon.as_ref(), rayon_agent);
            gl.bind_vertex_array(Some(&ag.vao));
            gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&ag.tampon));
            // SAFETY : vue utilisée immédiatement.
            unsafe {
                let vue = js_sys::Uint32Array::view(&ag.data[..ag.count * 3]);
                gl.buffer_sub_data_with_i32_and_array_buffer_view(Gl::ARRAY_BUFFER, 0, &vue);
            }
            // LOD : de loin, les accessoires fins (mains, chaussures, cheveux, sac) sont invisibles.
            let n_idx = if rayon_agent > 2.2 || self.qualite == Qualite::Bas {
                ag.n_idx_coeur
            } else {
                ag.n_idx
            };
            gl.draw_elements_instanced_with_i32(
                Gl::TRIANGLES,
                n_idx,
                Gl::UNSIGNED_SHORT,
                0,
                ag.count as i32,
            );
            stats.appels += 1;
        }
        gl.bind_vertex_array(None);
        self.stats = stats;
    }

    fn envoyer_maillage_dyn(gl: &Gl, cible: &mut MaillageDynamique, m: &pave_ville::Maillage) {
        gl.bind_vertex_array(None);
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&cible.sommets));
        // SAFETY : vue utilisée immédiatement.
        unsafe {
            gl.buffer_data_with_array_buffer_view(
                Gl::ARRAY_BUFFER,
                &Uint8Array::view(octets(&m.sommets)),
                Gl::DYNAMIC_DRAW,
            );
        }
        gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&cible.indices));
        // SAFETY : vue utilisée immédiatement.
        unsafe {
            gl.buffer_data_with_array_buffer_view(
                Gl::ELEMENT_ARRAY_BUFFER,
                &Uint8Array::view(octets(&m.indices)),
                Gl::DYNAMIC_DRAW,
            );
        }
        cible.n = m.indices.len() as i32;
    }

    /// Met à jour le maillage 3D du mobilier urbain (uniquement sur interaction, jamais dans `draw`).
    pub fn maj_mobilier(&mut self, m: &pave_ville::Maillage) {
        Self::envoyer_maillage_dyn(&self.gl, &mut self.mobilier, m);
    }

    /// Met à jour le maillage 3D des unités de police, véhicules et drones.
    pub fn maj_unites(&mut self, m: &pave_ville::Maillage) {
        Self::envoyer_maillage_dyn(&self.gl, &mut self.unites, m);
    }

    /// Met à jour les triangles des calques tactiques (uniquement sur changement d'état).
    pub fn maj_calque(&mut self, sommets: &[SommetCalque]) {
        let gl = &self.gl;
        gl.bind_vertex_array(None);
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.calque.tampon));
        // SAFETY : vue utilisée immédiatement.
        unsafe {
            gl.buffer_data_with_array_buffer_view(
                Gl::ARRAY_BUFFER,
                &Uint8Array::view(octets(sommets)),
                Gl::DYNAMIC_DRAW,
            );
        }
        self.calque.n = sommets.len() as i32;
    }
}
