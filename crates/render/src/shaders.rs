//! Shaders GLSL ES 3.00 (WebGL2). Un bloc d'uniformes commun (`Scene`) partagé par tous.
//! Les détails des façades (fenêtres, balcons filants, boutiques, lucarnes, cheminées) sont
//! dessinés ici, sans aucune texture : rien à télécharger.

pub const ENTETE: &str = r#"#version 300 es
precision highp float;
layout(std140) uniform Scene {
    mat4 u_vp;
    vec4 u_oeil;        // xyz : œil, w : distance caméra
    vec4 u_soleil;      // xyz : direction vers le soleil
    vec4 u_coul_soleil;
    vec4 u_ambiant;
    vec4 u_brume;
    vec4 u_ombre;
    vec4 u_params;      // x : début brume, y : fin brume, z : nuit, w : temps (s)
};
"#;

/// Fonctions communes aux fragments.
pub const COMMUN_FS: &str = r#"
float h21(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
vec3 eclairer(vec3 c, vec3 n) {
    float d = max(dot(n, u_soleil.xyz), 0.0);
    float ciel = 0.62 + 0.38 * n.z;
    return c * (u_ambiant.rgb * ciel + u_coul_soleil.rgb * d);
}
vec3 brume(vec3 c, vec3 p) {
    float f = smoothstep(u_params.x, u_params.y, distance(p, u_oeil.xyz));
    return mix(c, u_brume.rgb, f);
}
"#;

// ------------------------------------------------------------------ sol

pub const SOL_VS: &str = r#"
layout(location=0) in vec2 a_pos;
layout(location=1) in vec4 a_couleur;
layout(location=2) in float a_mat;
out vec3 v_monde;
out vec3 v_couleur;
flat out float v_mat;
void main() {
    v_monde = vec3(a_pos, 0.0);
    v_couleur = a_couleur.rgb;
    v_mat = a_mat;
    gl_Position = u_vp * vec4(a_pos, 0.0, 1.0);
}"#;

pub const SOL_FS: &str = r#"
in vec3 v_monde;
in vec3 v_couleur;
flat in float v_mat;
out vec4 o;
void main() {
    vec3 c = v_couleur;
    vec2 p = v_monde.xy;
    float fw = fwidth(p.x);
    if (v_mat > 0.5 && v_mat < 1.5) {          // eau : petites vagues
        float t = u_params.w;
        float v = sin(p.x * 0.11 + t * 0.9 + sin(p.y * 0.07 + t * 0.5) * 2.0) * sin(p.y * 0.13 - t * 0.7);
        c *= 0.95 + 0.07 * v * (1.0 - smoothstep(0.5, 3.0, fw));
        c += u_coul_soleil.rgb * 0.05;
    } else if (v_mat < 2.5 && v_mat > 1.5) {   // herbe
        c *= 0.9 + 0.12 * h21(floor(p / 3.0));
    } else if (v_mat < 3.5 && v_mat > 2.5) {   // bitume
        c *= 0.96 + 0.05 * h21(floor(p / 2.0));
    } else if (v_mat > 3.5) {                  // pavés
        vec2 f = fract(p / 1.2);
        float joint = step(0.9, max(f.x, f.y));
        c *= 1.0 - 0.06 * joint * (1.0 - smoothstep(0.1, 0.6, fw));
    }
    c = eclairer(c, vec3(0.0, 0.0, 1.0));
    o = vec4(brume(c, v_monde), 1.0);
}"#;

// ------------------------------------------------------------------ immeubles

/// Calcul commun de la position d'un sommet du gabarit (immeuble + ombre).
pub const GABARIT: &str = r#"
layout(location=0) in vec4 a_gabarit;   // sx, sy, niveau (0 sol, 1 corniche, 2 faîte), face
layout(location=1) in vec4 a_pos_demi;  // x, y, demi-largeur, demi-profondeur
layout(location=2) in vec3 a_dir_h;     // cos, sin, hauteur à la corniche
layout(location=3) in vec4 a_style;     // teinte, boutique, drapeaux, graine
const float BRISIS = 4.6;
const float RETRAIT = 1.8;
float annexe() { return mod(a_style.z, 2.0); }
vec3 local_gabarit(out float R, out float ins) {
    float H = a_dir_h.z;
    float ann = annexe();
    R = ann > 0.5 ? 0.0 : BRISIS;
    ins = ann > 0.5 ? 0.0 : RETRAIT;
    float niveau = a_gabarit.z;
    vec2 demi = a_pos_demi.zw;
    float ly = niveau > 1.5 ? a_gabarit.y * (demi.y - ins) : a_gabarit.y * demi.y;
    float z = niveau < 0.5 ? 0.0 : (niveau < 1.5 ? H : H + R);
    return vec3(a_gabarit.x * demi.x, ly, z);
}
vec2 tourner(vec2 v) { vec2 d = a_dir_h.xy; return vec2(d.x * v.x - d.y * v.y, d.y * v.x + d.x * v.y); }
"#;

pub const IMMEUBLE_VS: &str = r#"
out vec3 v_monde;
out vec3 v_n;
out vec2 v_uv;
flat out vec4 v_style;
flat out vec4 v_dim;  // hauteur, face, annexe, demi-profondeur du toit
void main() {
    float R, ins;
    vec3 l = local_gabarit(R, ins);
    float face = a_gabarit.w;
    vec3 nl;
    if (face < 0.5) nl = vec3(0.0, -1.0, 0.0);
    else if (face < 1.5) nl = vec3(0.0, 1.0, 0.0);
    else if (face < 2.5) nl = vec3(-1.0, 0.0, 0.0);
    else if (face < 3.5) nl = vec3(1.0, 0.0, 0.0);
    else if (face < 4.5) nl = normalize(vec3(0.0, -R, ins + 0.001));
    else if (face < 5.5) nl = normalize(vec3(0.0, R, ins + 0.001));
    else if (face < 6.5) nl = vec3(0.0, 0.0, 1.0);
    else if (face < 7.5) nl = vec3(-1.0, 0.0, 0.0);
    else nl = vec3(1.0, 0.0, 0.0);
    if (annexe() > 0.5 && face > 3.5 && face < 6.5) nl = vec3(0.0, 0.0, 1.0);
    v_n = vec3(tourner(nl.xy), nl.z);
    vec2 demi = a_pos_demi.zw;
    bool long_x = face < 1.5 || (face > 3.5 && face < 6.5);
    v_uv = long_x ? vec2(l.x + demi.x, l.z) : vec2(l.y + demi.y, l.z);
    if (face > 5.5 && face < 6.5) v_uv = vec2(l.x + demi.x, l.y);
    v_monde = vec3(a_pos_demi.xy + tourner(l.xy), l.z);
    v_style = a_style;
    v_dim = vec4(a_dir_h.z, face, annexe(), demi.y - ins);
    gl_Position = u_vp * vec4(v_monde, 1.0);
}"#;

pub const IMMEUBLE_FS: &str = r#"
in vec3 v_monde;
in vec3 v_n;
in vec2 v_uv;
flat in vec4 v_style;
flat in vec4 v_dim;
out vec4 o;

vec3 pierre(float t) {
    if (t < 0.5) return vec3(0.89, 0.84, 0.73);
    if (t < 1.5) return vec3(0.91, 0.87, 0.77);
    if (t < 2.5) return vec3(0.86, 0.80, 0.69);
    if (t < 3.5) return vec3(0.90, 0.85, 0.76);
    if (t < 4.5) return vec3(0.87, 0.83, 0.75);
    return vec3(0.92, 0.88, 0.80);
}
vec3 boutique(float t) {
    if (t < 0.5) return vec3(0.42, 0.10, 0.12);
    if (t < 1.5) return vec3(0.12, 0.25, 0.20);
    if (t < 2.5) return vec3(0.14, 0.18, 0.32);
    if (t < 3.5) return vec3(0.20, 0.20, 0.22);
    if (t < 4.5) return vec3(0.55, 0.36, 0.12);
    if (t < 5.5) return vec3(0.35, 0.12, 0.30);
    if (t < 6.5) return vec3(0.75, 0.70, 0.60);
    return vec3(0.10, 0.32, 0.36);
}
const vec3 VERRE = vec3(0.22, 0.26, 0.31);
const vec3 FER = vec3(0.13, 0.13, 0.15);
const vec3 LUMIERE = vec3(1.0, 0.78, 0.45);

vec3 facade(float u, float v, float H, vec3 pr, float detail, inout vec3 emis) {
    if (v > H - 0.75) {                                   // corniche
        vec3 c = v < H - 0.55 ? pr * 0.72 : pr * 1.05;
        return mix(pr * 0.95, c, detail);
    }
    float e, b, hE;
    if (v < 4.2) { e = 0.0; b = 0.0; hE = 4.2; }
    else if (v < 6.6) { e = 1.0; b = 4.2; hE = 2.4; }
    else { e = 2.0 + floor((v - 6.6) / 3.0); b = 6.6 + (e - 2.0) * 3.0; hE = 3.0; }
    float fy = (v - b) / hE;
    vec3 c = pr;
    vec3 moyenne;
    if (e < 0.5) {                                        // rez-de-chaussée commerçant
        float sx = fract(u / 6.4);
        vec3 bq = boutique(v_style.y);
        if (sx > 0.1 && sx < 0.9 && fy < 0.74) {
            float cadre = clamp(step(sx, 0.14) + step(0.86, sx) + step(0.69, fy), 0.0, 1.0);
            c = mix(vec3(0.16, 0.18, 0.21), bq, cadre);
            emis += LUMIERE * 0.55 * (1.0 - cadre) * step(0.35, h21(vec2(floor(u / 6.4), v_style.w)));
        } else if (fy > 0.74 && fy < 0.9) {
            c = bq * (0.85 + 0.25 * step(0.5, fract(u * 1.1)));
        } else {
            c = pr * (0.86 + 0.08 * step(0.12, fract(v / 0.6)));
        }
        moyenne = mix(pr * 0.55, bq, 0.25);
    } else {
        float fx = fract(u / 3.2);
        float haut = e < 1.5 ? 0.8 : 0.88;
        if (fx > 0.3 && fx < 0.7 && fy > 0.18 && fy < haut) {
            bool cadre = fx < 0.335 || fx > 0.665 || fy < 0.22;
            c = cadre ? pr * 0.8 : VERRE;
            if (!cadre) {
                float allume = step(0.52, h21(vec2(floor(u / 3.2) + v_style.w * 7.0, e + v_style.w)));
                emis += LUMIERE * allume;
            }
        }
        if (fy < 0.05) c *= 0.9;
        if ((e == 2.0 || e == 5.0) && fy < 0.22) {        // balcons filants (2e et 5e)
            float barreau = step(0.4, fract(u * 3.0)) * 0.75;
            c = mix(c, FER, max(barreau * step(0.04, fy), step(fy, 0.045)));
        }
        moyenne = pr * 0.8;
    }
    // Petite occlusion ambiante au pied des murs.
    c *= mix(0.78, 1.0, smoothstep(0.0, 2.5, v));
    return mix(moyenne, c, detail);
}

void main() {
    float H = v_dim.x, face = v_dim.y, ann = v_dim.z;
    float u = v_uv.x, v = v_uv.y;
    vec2 fw = fwidth(v_uv);
    float detail = 1.0 - smoothstep(0.22, 0.75, max(fw.x, fw.y));
    vec3 pr = pierre(v_style.x);
    vec3 emis = vec3(0.0);
    vec3 c;
    if (ann > 0.5) {
        if (face > 3.5) c = vec3(0.60, 0.58, 0.54) * (0.94 + 0.06 * h21(floor(v_uv / 2.0)));
        else {
            c = pr * 0.84;
            vec2 f = vec2(fract(u / 3.0), fract(v / 3.0));
            if (f.x > 0.35 && f.x < 0.65 && f.y > 0.3 && f.y < 0.75 && v < H - 0.5) {
                c = mix(c, VERRE, detail);
                emis += LUMIERE * 0.6 * step(0.6, h21(vec2(floor(u / 3.0), floor(v / 3.0) + v_style.w)));
            }
        }
    } else if (face < 1.5) {
        c = facade(u, v, H, pr, detail, emis);
    } else if (face < 3.5) {                              // mur pignon (aveugle)
        c = pr * (v > H - 0.75 ? 0.95 : 0.88);
        c *= mix(0.78, 1.0, smoothstep(0.0, 2.5, v));
    } else if (face < 5.5) {                              // brisis en zinc, lucarnes
        float s = (v - H) / 4.6;
        vec3 zinc = vec3(0.50, 0.56, 0.63) * (0.95 + 0.06 * step(0.5, fract(u * 2.0)) * detail);
        c = zinc;
        float lx = fract(u / 3.2);
        if (lx > 0.32 && lx < 0.68 && s > 0.12 && s < 0.72) {
            bool vitre = lx > 0.39 && lx < 0.61 && s > 0.22 && s < 0.62;
            c = mix(zinc, vitre ? VERRE : vec3(0.86, 0.84, 0.80), detail);
            if (vitre) emis += LUMIERE * 0.8 * step(0.65, h21(vec2(floor(u / 3.2), v_style.w + 3.0)));
        }
    } else if (face < 6.5) {                              // terrasson et souches de cheminée
        c = vec3(0.60, 0.65, 0.71);
        float cx = fract(u / 6.4);
        if (abs(v) < 0.8 && cx > 0.08 && cx < 0.26) c = mix(c, vec3(0.74, 0.44, 0.32), detail);
    } else {
        c = vec3(0.47, 0.52, 0.58);
    }
    vec3 col = eclairer(c, normalize(v_n)) + emis * u_params.z;
    o = vec4(brume(col, v_monde), 1.0);
}"#;

/// Version lointaine (8 sommets) : normales calculées par dérivées, couleurs moyennes.
pub const IMMEUBLE_LOIN_VS: &str = r#"
out vec3 v_monde;
flat out vec4 v_style;
void main() {
    float R, ins;
    vec3 l = local_gabarit(R, ins);
    v_monde = vec3(a_pos_demi.xy + tourner(l.xy * vec2(1.0, a_gabarit.z > 1.5 ? 0.85 : 1.0)), l.z);
    v_style = a_style;
    gl_Position = u_vp * vec4(v_monde, 1.0);
}"#;

pub const IMMEUBLE_LOIN_FS: &str = r#"
in vec3 v_monde;
flat in vec4 v_style;
out vec4 o;
void main() {
    vec3 n = normalize(cross(dFdx(v_monde), dFdy(v_monde)));
    vec3 c = n.z > 0.6 ? vec3(0.58, 0.63, 0.69) : vec3(0.74, 0.69, 0.60);
    vec3 col = eclairer(c, n) + vec3(1.0, 0.78, 0.45) * 0.25 * u_params.z * step(n.z, 0.6);
    o = vec4(brume(col, v_monde), 1.0);
}"#;

/// Ombre projetée au sol : le sommet est écrasé le long de la direction du soleil.
pub const OMBRE_IMMEUBLE_VS: &str = r#"
void main() {
    float R, ins;
    vec3 l = local_gabarit(R, ins);
    vec3 p = vec3(a_pos_demi.xy + tourner(l.xy), l.z);
    vec2 g = p.xy - u_soleil.xy / max(u_soleil.z, 0.3) * p.z;
    gl_Position = u_vp * vec4(g, 0.0, 1.0);
}"#;

pub const OMBRE_FS: &str = r#"
out vec4 o;
void main() { o = vec4(u_ombre.rgb, 1.0); }"#;

// ------------------------------------------------------------------ arbres

pub const ARBRE_VS: &str = r#"
layout(location=0) in vec3 a_gabarit;
layout(location=1) in vec3 a_pos_r;
layout(location=2) in vec4 a_couleur;
out vec3 v_monde;
out vec3 v_n;
out vec3 v_couleur;
#ifdef OMBRE
#else
#endif
void main() {
    float r = a_pos_r.z;
    vec3 p = vec3(a_pos_r.xy + a_gabarit.xy * r, 2.2 + r * 1.05 + a_gabarit.z * r * 1.15);
    v_n = normalize(a_gabarit * vec3(1.0, 1.0, 0.85));
    v_couleur = a_couleur.rgb;
    v_monde = p;
#ifdef OMBRE
    vec2 g = p.xy - u_soleil.xy / max(u_soleil.z, 0.3) * p.z;
    gl_Position = u_vp * vec4(g, 0.0, 1.0);
#else
    gl_Position = u_vp * vec4(p, 1.0);
#endif
}"#;

pub const ARBRE_FS: &str = r#"
in vec3 v_monde;
in vec3 v_n;
in vec3 v_couleur;
out vec4 o;
void main() {
    vec3 c = v_couleur * (0.9 + 0.15 * h21(floor(v_monde.xy * 0.8 + v_monde.z)));
    o = vec4(brume(eclairer(c, normalize(v_n)), v_monde), 1.0);
}"#;

// ------------------------------------------------------------------ monuments

pub const MAILLAGE_VS: &str = r#"
layout(location=0) in vec3 a_pos;
layout(location=1) in vec4 a_normale;
layout(location=2) in vec4 a_couleur;
out vec3 v_monde;
out vec3 v_n;
out vec3 v_couleur;
void main() {
    v_monde = a_pos;
    v_n = a_normale.xyz;
    v_couleur = a_couleur.rgb;
#ifdef OMBRE
    vec2 g = a_pos.xy - u_soleil.xy / max(u_soleil.z, 0.3) * a_pos.z;
    gl_Position = u_vp * vec4(g, 0.0, 1.0);
#else
    gl_Position = u_vp * vec4(a_pos, 1.0);
#endif
}"#;

pub const MAILLAGE_FS: &str = r#"
in vec3 v_monde;
in vec3 v_n;
in vec3 v_couleur;
out vec4 o;
void main() {
    vec3 n = normalize(v_n);
    // Éclairage double face : la normale regarde toujours vers l'œil.
    if (dot(n, u_oeil.xyz - v_monde) < 0.0) n = -n;
    o = vec4(brume(eclairer(v_couleur, n), v_monde), 1.0);
}"#;

// ------------------------------------------------------------------ agents

pub const AGENT_VS: &str = r#"
layout(location=0) in vec2 a_coin;
layout(location=1) in vec2 a_pos;
layout(location=2) in vec4 a_couleur;
uniform float u_rayon;
out vec2 v_uv;
out vec3 v_couleur;
out vec3 v_monde;
void main() {
    v_uv = a_coin;
    v_couleur = a_couleur.rgb;
    v_monde = vec3(a_pos + a_coin * u_rayon, 0.25);
    gl_Position = u_vp * vec4(v_monde, 1.0);
}"#;

pub const AGENT_FS: &str = r#"
in vec2 v_uv;
in vec3 v_couleur;
in vec3 v_monde;
out vec4 o;
void main() {
    float d = dot(v_uv, v_uv);
    if (d > 1.0) discard;
    float l = 1.0 - 0.35 * d + 0.12 * (-v_uv.x + v_uv.y);
    o = vec4(brume(v_couleur * l * (u_ambiant.rgb + u_coul_soleil.rgb), v_monde), 1.0);
}"#;

// ------------------------------------------------------------------ calques tactiques

pub const CALQUE_VS: &str = r#"
layout(location=0) in vec3 a_pos;
layout(location=1) in vec4 a_couleur;
layout(location=2) in float a_u;
layout(location=3) in float a_anim;
out vec3 v_monde;
out vec4 v_couleur;
out float v_u;
out float v_anim;
void main() {
    v_monde = a_pos;
    v_couleur = a_couleur;
    v_u = a_u;
    v_anim = a_anim;
    gl_Position = u_vp * vec4(a_pos, 1.0);
}"#;

pub const CALQUE_FS: &str = r#"
in vec3 v_monde;
in vec4 v_couleur;
in float v_u;
in float v_anim;
out vec4 o;
void main() {
    vec4 c = v_couleur;
    if (v_anim > 0.5) {
        float phase = fract((v_u - u_params.w * 28.0) / 26.0);
        float bande = smoothstep(0.0, 0.12, phase) * (1.0 - smoothstep(0.32, 0.44, phase));
        c.rgb = mix(c.rgb, vec3(1.0, 0.96, 0.88), bande * 0.65);
    }
    o = vec4(brume(c.rgb, v_monde), c.a);
}"#;
