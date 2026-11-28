//! Shaders GLSL ES 3.00 (WebGL2). Précision `mediump` dans les fragments : rapide sur mobile.

/// Agents : petits disques instanciés (un quad par agent, découpé en cercle).
pub const AGENT_VS: &str = r#"#version 300 es
layout(location=0) in vec2 a_coin;
layout(location=1) in vec2 a_pos;
layout(location=2) in vec4 a_couleur;
uniform vec4 u_vue;
uniform float u_rayon;
out vec2 v_uv;
out vec4 v_couleur;
void main() {
    v_uv = a_coin;
    v_couleur = a_couleur;
    vec2 w = a_pos + a_coin * u_rayon;
    gl_Position = vec4(w * u_vue.xy + u_vue.zw, 0.0, 1.0);
}"#;

pub const AGENT_FS: &str = r#"#version 300 es
precision mediump float;
in vec2 v_uv;
in vec4 v_couleur;
out vec4 o;
void main() {
    float d = dot(v_uv, v_uv);
    if (d > 1.0) discard;
    // Petit relief « maquette » : plus clair en haut à gauche.
    float l = 1.0 - 0.35 * d + 0.12 * (-v_uv.x - v_uv.y);
    o = vec4(v_couleur.rgb * l, 1.0);
}"#;

/// Rectangles pleins instanciés (sol, rues, zones) : x, y, largeur, hauteur, couleur.
pub const RECT_VS: &str = r#"#version 300 es
layout(location=0) in vec2 a_coin;
layout(location=1) in vec4 a_rect;
layout(location=2) in vec4 a_couleur;
uniform vec4 u_vue;
out vec4 v_couleur;
void main() {
    v_couleur = a_couleur;
    vec2 w = a_rect.xy + (a_coin * 0.5 + 0.5) * a_rect.zw;
    gl_Position = vec4(w * u_vue.xy + u_vue.zw, 0.0, 1.0);
}"#;

pub const RECT_FS: &str = r#"#version 300 es
precision mediump float;
in vec4 v_couleur;
out vec4 o;
void main() { o = v_couleur; }"#;
