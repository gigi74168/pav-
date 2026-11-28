//! Shaders GLSL ES 3.00 (WebGL2). Un bloc d'uniformes commun (`Scene`) partagé par tous.
//! Esthétique « maquette parisienne » : façades haussmanniennes en pierre de taille,
//! balcons 3D garnis de chaises de bistrot, tables et jardinières, stores bannes,
//! toits en zinc avec lucarnes/cheminées, arbres à troncs, figurines 3D animées et tonemapping doux.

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

/// Fonctions communes aux fragments : éclairage hémisphérique + rebond chaud + brume + courbe filmique.
pub const COMMUN_FS: &str = r#"
float h21(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
vec3 eclairer(vec3 c, vec3 n) {
    float d = max(dot(n, u_soleil.xyz), 0.0);
    float rebond = max(dot(n, normalize(vec3(-u_soleil.x, -u_soleil.y, 0.25))), 0.0) * 0.14;
    float ciel = 0.56 + 0.44 * clamp(n.z * 0.5 + 0.5, 0.0, 1.0);
    vec3 col = c * (u_ambiant.rgb * ciel + u_coul_soleil.rgb * (d * 0.96 + rebond));
    return col;
}
vec3 filmique(vec3 x) {
    // Courbe douce inspirée ACES pour des contrastes riches sans brûler la pierre claire.
    return clamp((x * (2.25 * x + 0.06)) / (x * (2.15 * x + 0.52) + 0.08), 0.0, 1.0);
}
vec3 brume(vec3 c, vec3 p) {
    float f = smoothstep(u_params.x, u_params.y, distance(p, u_oeil.xyz));
    return filmique(mix(c, u_brume.rgb, f));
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
    float det = 1.0 - smoothstep(0.18, 1.2, fw);
    if (v_mat > 0.5 && v_mat < 1.5) {          // Seine : vagues et reflets solaires
        float t = u_params.w;
        float v1 = sin(p.x * 0.13 + t * 1.05 + sin(p.y * 0.08 + t * 0.6) * 2.2);
        float v2 = cos(p.y * 0.15 - t * 0.85);
        float onde = v1 * v2;
        c *= 0.92 + 0.09 * onde * det;
        float reflet = pow(max(0.0, onde), 3.0) * 0.22 * (1.0 - u_params.z);
        c += u_coul_soleil.rgb * (0.06 + reflet);
    } else if (v_mat < 2.5 && v_mat > 1.5) {   // parcs & pelouses
        float n1 = h21(floor(p / 3.5));
        float n2 = h21(floor(p / 11.0));
        c *= 0.88 + 0.10 * n1 + 0.08 * n2;
    } else if (v_mat < 3.5 && v_mat > 2.5) {   // bitume avec grain fin
        c *= 0.94 + 0.07 * h21(floor(p / 1.8));
    } else if (v_mat > 3.5) {                  // grandes places pavées en éventail / damier
        vec2 f = fract(p / 1.4);
        float joint = step(0.88, max(f.x, f.y));
        float nuance = 0.95 + 0.08 * h21(floor(p / 1.4));
        c *= nuance * (1.0 - 0.10 * joint * det);
    }
    c = eclairer(c, vec3(0.0, 0.0, 1.0));
    o = vec4(brume(c, v_monde), 1.0);
}"#;

// ------------------------------------------------------------------ immeubles (détaillés 3D)

/// Calcul commun pour les immeubles lointains et ombres (gabarit léger i8).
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

/// Vertex shader détaillé : gère le corps haussmannien + balcons 3D, garde-corps,
/// chaises de bistrot, tables, jardinières fleuries, stores bannes, corniches, lucarnes et cheminées.
pub const IMMEUBLE_VS: &str = r#"
layout(location=0) in vec4 a_pos_g;     // sx, sy (<-1 => débord fixe en m), h_mult, z_off
layout(location=1) in vec4 a_pos_demi;  // x, y, demi-largeur, demi-profondeur
layout(location=2) in vec3 a_dir_h;     // cos, sin, hauteur à la corniche
layout(location=3) in vec4 a_style;     // teinte, boutique, drapeaux, graine
layout(location=4) in vec4 a_meta_g;    // nx, ny, nz, part_id

out vec3 v_monde;
out vec3 v_n;
out vec2 v_uv;
flat out vec4 v_style;
flat out vec4 v_dim;  // hauteur, part_id, annexe, demi-largeur

const float BRISIS = 4.6;
const float RETRAIT = 1.8;

vec2 tourner(vec2 v) { vec2 d = a_dir_h.xy; return vec2(d.x * v.x - d.y * v.y, d.y * v.x + d.x * v.y); }

void main() {
    float H = a_dir_h.z;
    float ann = mod(a_style.z, 2.0);
    float part = a_meta_g.w;
    vec2 demi = a_pos_demi.zw;

    // Les petites annexes de cour n'ont ni balcons, ni stores, ni cheminées mansardées.
    if (ann > 0.5 && part >= 9.5) {
        v_monde = vec3(a_pos_demi.xy, 0.0);
        v_n = vec3(0.0, 0.0, 1.0);
        v_uv = vec2(0.0);
        v_style = a_style;
        v_dim = vec4(H, part, ann, demi.x);
        gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
        return;
    }

    float ins = ann > 0.5 ? 0.0 : RETRAIT;
    float R = ann > 0.5 ? 0.0 : BRISIS;
    float lx = a_pos_g.x * demi.x;
    float ly;
    if (a_pos_g.y < -1.001) {
        // Débord réel en mètres devant la façade rue (-y) : balcons, chaises, stores, corniches.
        ly = -demi.y + (a_pos_g.y + 1.0) * 10.0;
    } else if (a_pos_g.z > 1.01 || (part >= 4.0 && part <= 8.5 && a_pos_g.w > 0.5)) {
        ly = a_pos_g.y * (demi.y - ins);
    } else {
        ly = a_pos_g.y * demi.y;
    }
    float z = a_pos_g.z * H + (ann > 0.5 ? 0.0 : a_pos_g.w);
    if (part >= 4.0 && part <= 8.5 && ann > 0.5) {
        z = H;
    }

    vec3 nl = a_meta_g.xyz;
    if (part >= 4.0 && part < 5.5 && ann < 0.5) {
        nl = normalize(vec3(0.0, -R, ins + 0.001));
    } else if (part >= 5.0 && part < 6.0 && ann < 0.5) {
        nl = normalize(vec3(0.0, R, ins + 0.001));
    }
    v_n = vec3(tourner(nl.xy), nl.z);
    bool long_x = part < 1.5 || (part > 3.5 && part < 6.5) || part >= 9.5;
    v_uv = long_x ? vec2(lx + demi.x, z) : vec2(ly + demi.y, z);
    if (part > 5.5 && part < 6.5) v_uv = vec2(lx + demi.x, ly);
    v_monde = vec3(a_pos_demi.xy + tourner(vec2(lx, ly)), z);
    v_style = a_style;
    v_dim = vec4(H, part, ann, demi.x);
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
    if (t < 0.5) return vec3(0.92, 0.87, 0.76);
    if (t < 1.5) return vec3(0.94, 0.90, 0.80);
    if (t < 2.5) return vec3(0.88, 0.82, 0.71);
    if (t < 3.5) return vec3(0.93, 0.88, 0.79);
    if (t < 4.5) return vec3(0.90, 0.85, 0.76);
    return vec3(0.95, 0.91, 0.83);
}
vec3 boutique(float t) {
    if (t < 0.5) return vec3(0.54, 0.13, 0.15);   // bistrot rouge bordeaux
    if (t < 1.5) return vec3(0.11, 0.30, 0.22);   // librairie vert anglais
    if (t < 2.5) return vec3(0.14, 0.22, 0.40);   // boulangerie bleu nuit
    if (t < 3.5) return vec3(0.22, 0.22, 0.25);   // galerie anthracite
    if (t < 4.5) return vec3(0.66, 0.42, 0.14);   // brasserie ocre doré
    if (t < 5.5) return vec3(0.44, 0.16, 0.24);   // caviste lie-de-vin
    if (t < 6.5) return vec3(0.78, 0.72, 0.60);   // pâtisserie crème
    return vec3(0.12, 0.38, 0.42);                // pharmacie / café sarcelle
}
const vec3 VERRE = vec3(0.17, 0.24, 0.32);
const vec3 VOLET = vec3(0.76, 0.79, 0.82);
const vec3 FER = vec3(0.13, 0.14, 0.17);
const vec3 LUMIERE = vec3(1.0, 0.80, 0.46);

vec3 facade(float u, float v, float H, vec3 pr, float detail, inout vec3 emis) {
    if (v > H - 0.75) {                                   // corniche moulurée
        vec3 c = v < H - 0.52 ? pr * 0.74 : pr * 1.06;
        return mix(pr * 0.96, c, detail);
    }
    float e, b, hE;
    if (v < 4.2) { e = 0.0; b = 0.0; hE = 4.2; }
    else if (v < 6.6) { e = 1.0; b = 4.2; hE = 2.4; }
    else { e = 2.0 + floor((v - 6.6) / 3.0); b = 6.6 + (e - 2.0) * 3.0; hE = 3.0; }
    float fy = (v - b) / hE;
    vec3 c = pr;
    vec3 moyenne;
    if (e < 0.5) {                                        // rez-de-chaussée commerçant haussmannien
        float sx = fract(u / 6.2);
        vec3 bq = boutique(v_style.y);
        if (sx > 0.08 && sx < 0.92 && fy < 0.76) {
            float cadre = clamp(step(sx, 0.13) + step(0.87, sx) + step(0.70, fy), 0.0, 1.0);
            vec3 vitre = mix(vec3(0.15, 0.19, 0.24), vec3(0.30, 0.36, 0.42), fy);
            c = mix(vitre, bq, cadre);
            emis += LUMIERE * 0.65 * (1.0 - cadre) * step(0.28, h21(vec2(floor(u / 6.2), v_style.w)));
        } else if (fy > 0.76 && fy < 0.92) {
            c = bq * (0.88 + 0.20 * step(0.5, fract(u * 1.4)));
        } else {
            // Refends horizontaux en pierre de taille
            c = pr * (0.85 + 0.10 * step(0.14, fract(v / 0.55)));
        }
        moyenne = mix(pr * 0.58, bq, 0.30);
    } else {
        // Assises de pierre de taille subtiles
        c *= 0.96 + 0.05 * step(0.08, fract(v / 0.65));
        float fx = fract(u / 3.1);
        float haut = e < 1.5 ? 0.80 : 0.88;
        // Volets parisiens ouverts encadrant chaque fenêtre
        if ((fx > 0.17 && fx < 0.28 || fx > 0.72 && fx < 0.83) && fy > 0.16 && fy < haut) {
            c = mix(pr, VOLET * (0.90 + 0.08 * step(0.5, fract(fy * 12.0))), 0.82);
        }
        if (fx > 0.28 && fx < 0.72 && fy > 0.16 && fy < haut) {
            bool cadre = fx < 0.32 || fx > 0.68 || fy < 0.20 || abs(fx - 0.5) < 0.018 || abs(fy - 0.56) < 0.02;
            c = cadre ? pr * 0.84 : mix(VERRE, vec3(0.32, 0.42, 0.54), fy * 0.6);
            if (!cadre) {
                float allume = step(0.48, h21(vec2(floor(u / 3.1) + v_style.w * 7.0, e + v_style.w)));
                emis += LUMIERE * allume;
            }
        }
        // Bandeau d'étage et garde-corps fer forgé
        if (fy < 0.06) c *= 0.86;
        if (fy > 0.16 && fy < 0.36 && fx > 0.27 && fx < 0.73) {
            float barreau = step(0.45, fract(u * 4.2)) * 0.68;
            c = mix(c, FER, barreau);
        }
        moyenne = pr * 0.82;
    }
    // Occlusion ambiante douce au pied des murs et sous la corniche
    c *= mix(0.76, 1.0, smoothstep(0.0, 2.4, v));
    return mix(moyenne, c, detail);
}

void main() {
    float H = v_dim.x, part = v_dim.y, ann = v_dim.z;
    float u = v_uv.x, v = v_uv.y;
    vec2 fw = fwidth(v_uv);
    float detail = 1.0 - smoothstep(0.24, 0.85, max(fw.x, fw.y));
    vec3 pr = pierre(v_style.x);
    vec3 bq = boutique(v_style.y);
    vec3 emis = vec3(0.0);
    vec3 c;

    if (part >= 9.5) {
        if (part < 10.5) {
            // Dalle de balcon en pierre sculptée & corniche 3D
            c = pr * 1.03;
        } else if (part < 11.5) {
            // Garde-corps en fer forgé (ajouré subtilement)
            float motif = 0.75 + 0.25 * step(0.4, fract(u * 3.5));
            c = FER * motif;
        } else if (part < 12.5) {
            // Chaises de bistrot et petite table sur les balcons !
            float var_c = fract(v_style.w * 0.17);
            vec3 chaise = var_c < 0.33 ? vec3(0.22, 0.42, 0.30)
                        : (var_c < 0.66 ? vec3(0.62, 0.18, 0.18) : vec3(0.76, 0.62, 0.38));
            c = mix(chaise, vec3(0.92, 0.89, 0.82), step(0.55, v_n.z) * 0.45);
        } else if (part < 13.5) {
            // Jardinières en terre cuite + géraniums rouges/roses et feuillage
            float fleur = step(0.62, h21(floor(v_monde.xy * 3.5)));
            vec3 feuillage = vec3(0.20, 0.46, 0.22);
            vec3 petale = fract(v_style.w * 0.29) < 0.5 ? vec3(0.86, 0.22, 0.24) : vec3(0.92, 0.46, 0.58);
            c = v_n.z > 0.4 ? mix(feuillage, petale, fleur) : vec3(0.68, 0.34, 0.20);
        } else if (part < 14.5) {
            // Store banne rayé parisien au-dessus des boutiques
            float rayure = step(0.5, fract(u * 1.35));
            c = mix(bq, vec3(0.96, 0.93, 0.86), rayure * 0.85);
        } else if (part < 15.5) {
            // Lucarnes 3D en zinc + vitre éclairée le soir
            c = abs(v_n.z) > 0.5 ? vec3(0.44, 0.50, 0.58) : pr * 0.94;
        } else {
            // Souches de cheminées en brique + mitrons terre cuite
            c = v_n.z > 0.5 ? vec3(0.78, 0.44, 0.30) : vec3(0.72, 0.38, 0.26);
        }
    } else if (ann > 0.5) {
        if (part > 3.5) c = vec3(0.58, 0.56, 0.52) * (0.94 + 0.06 * h21(floor(v_uv / 2.0)));
        else {
            c = pr * 0.84;
            vec2 f = vec2(fract(u / 3.0), fract(v / 3.0));
            if (f.x > 0.35 && f.x < 0.65 && f.y > 0.3 && f.y < 0.75 && v < H - 0.5) {
                c = mix(c, VERRE, detail);
                emis += LUMIERE * 0.6 * step(0.6, h21(vec2(floor(u / 3.0), floor(v / 3.0) + v_style.w)));
            }
        }
    } else if (part < 1.5) {
        c = facade(u, v, H, pr, detail, emis);
    } else if (part < 3.5) {                              // mur pignon
        c = pr * (v > H - 0.75 ? 0.96 : 0.89);
        c *= mix(0.76, 1.0, smoothstep(0.0, 2.4, v));
    } else if (part < 5.5) {                              // brisis en zinc à joints debout + lucarnes
        float s = (v - H) / 4.6;
        vec3 zinc = vec3(0.46, 0.53, 0.61) * (0.93 + 0.08 * step(0.5, fract(u * 2.2)) * detail);
        c = zinc;
        float lx = fract(u / 3.1);
        if (lx > 0.32 && lx < 0.68 && s > 0.14 && s < 0.72) {
            bool vitre = lx > 0.39 && lx < 0.61 && s > 0.24 && s < 0.62;
            c = mix(zinc, vitre ? VERRE : vec3(0.88, 0.85, 0.80), detail);
            if (vitre) emis += LUMIERE * 0.85 * step(0.62, h21(vec2(floor(u / 3.1), v_style.w + 3.0)));
        }
    } else if (part < 6.5) {                              // terrasson en zinc clair
        c = vec3(0.58, 0.64, 0.70) * (0.96 + 0.05 * step(0.5, fract(u * 1.4)) * detail);
    } else {
        c = vec3(0.44, 0.50, 0.57);
    }
    vec3 col = eclairer(c, normalize(v_n)) + emis * u_params.z;
    o = vec4(brume(col, v_monde), 1.0);
}"#;

/// Version lointaine (8 sommets) : horizon Grand Paris rapide et cohérent.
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
    vec3 c = n.z > 0.6 ? vec3(0.52, 0.58, 0.66) : vec3(0.84, 0.79, 0.69);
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

// ------------------------------------------------------------------ arbres 3D (tronc + feuillage)

pub const ARBRE_VS: &str = r#"
layout(location=0) in vec4 a_gabarit;   // x, y, z, mat (0 tronc, 1 feuillage)
layout(location=1) in vec3 a_pos_r;
layout(location=2) in vec4 a_couleur;
out vec3 v_monde;
out vec3 v_n;
out vec3 v_couleur;
void main() {
    float r = a_pos_r.z;
    float est_tronc = step(a_gabarit.w, 0.5);
    vec3 p = vec3(
        a_pos_r.xy + a_gabarit.xy * r,
        mix(a_gabarit.z * r * 1.15 + 2.4 + r * 0.75, a_gabarit.z * (2.6 + r * 0.45), est_tronc)
    );
    v_n = normalize(est_tronc > 0.5 ? vec3(a_gabarit.xy, 0.15) : vec3(a_gabarit.xy, a_gabarit.z * 0.9 + 0.35));
    v_couleur = mix(a_couleur.rgb, vec3(0.36, 0.25, 0.17), est_tronc);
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
    vec3 c = v_couleur * (0.90 + 0.16 * h21(floor(v_monde.xy * 0.9 + v_monde.z)));
    o = vec4(brume(eclairer(c, normalize(v_n)), v_monde), 1.0);
}"#;

// ------------------------------------------------------------------ monuments & unités 3D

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
    if (dot(n, u_oeil.xyz - v_monde) < 0.0) n = -n;
    o = vec4(brume(eclairer(v_couleur, n), v_monde), 1.0);
}"#;

// ------------------------------------------------------------------ agents : figurines 3D animées

pub const AGENT_VS: &str = r#"
layout(location=0) in vec4 a_fig;       // x, y, z (mètres figurine), part (0 jambeG, 1 jambeD, 2 torse, 3 tête, 4 pancarte)
layout(location=1) in vec2 a_pos;
layout(location=2) in vec4 a_couleur;
layout(location=3) in vec3 a_n_fig;
uniform float u_rayon;
out vec3 v_n;
out vec3 v_couleur;
out vec3 v_monde;
void main() {
    // Orientation et phase de marche déterministes par individu
    float phase = float(gl_InstanceID) * 1.6180339;
    float ang = mod(phase * 3.1, 6.283185);
    float ca = cos(ang), sa = sin(ang);
    float pas = sin(u_params.w * 7.0 + phase) * 0.22;
    float part = a_fig.w;

    // 1 manifestant sur 5 brandit une petite pancarte au-dessus de la foule
    bool a_pancarte = mod(float(gl_InstanceID), 5.0) < 0.5;
    if (part > 3.5 && !a_pancarte) {
        v_monde = vec3(a_pos, 0.0);
        v_n = vec3(0.0, 0.0, 1.0);
        v_couleur = a_couleur.rgb;
        gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
        return;
    }

    vec3 l = a_fig.xyz;
    if (part < 0.5) l.y += pas * (1.0 - clamp(l.z / 0.85, 0.0, 1.0));
    else if (part < 1.5) l.y -= pas * (1.0 - clamp(l.z / 0.85, 0.0, 1.0));
    else if (part > 3.5) l.z += abs(pas) * 0.35;
    l.z += abs(pas) * 0.14;

    // Échelle adaptée à la distance caméra pour rester lisible de près comme de loin
    float ech = max(1.0, u_rayon * 0.92);
    vec2 rot = vec2(ca * l.x - sa * l.y, sa * l.x + ca * l.y) * ech;
    v_monde = vec3(a_pos + rot, l.z * ech);
    v_n = normalize(vec3(ca * a_n_fig.x - sa * a_n_fig.y, sa * a_n_fig.x + ca * a_n_fig.y, a_n_fig.z));

    if (part < 1.5) {
        v_couleur = vec3(0.16, 0.19, 0.25);              // pantalon / jean
    } else if (part < 2.5) {
        v_couleur = a_couleur.rgb;                       // veste / couleur du groupe
    } else if (part < 3.5) {
        float teint = fract(phase * 0.37);
        v_couleur = mix(vec3(0.92, 0.76, 0.64), vec3(0.46, 0.30, 0.20), teint);
    } else {
        v_couleur = mix(vec3(0.96, 0.94, 0.88), a_couleur.rgb, 0.25); // pancarte
    }
    gl_Position = u_vp * vec4(v_monde, 1.0);
}"#;

pub const AGENT_FS: &str = r#"
in vec3 v_n;
in vec3 v_couleur;
in vec3 v_monde;
out vec4 o;
void main() {
    o = vec4(brume(eclairer(v_couleur, normalize(v_n)), v_monde), 1.0);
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
    vec3 c = v_couleur.rgb;
    float a = v_couleur.a;
    if (v_anim > 0.5) {
        // Chevrons animés le long du ruban de parcours pour montrer le sens de marche.
        float motif = fract(v_u * 0.045 - u_params.w * 0.75);
        float bande = smoothstep(0.0, 0.14, motif) * (1.0 - smoothstep(0.28, 0.44, motif));
        c = mix(c, vec3(1.0, 0.97, 0.86), bande * 0.55);
    }
    o = vec4(brume(c, v_monde), a);
}"#;
