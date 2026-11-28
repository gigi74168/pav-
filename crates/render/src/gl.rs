use js_sys::{Object, Reflect, Uint32Array};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlBuffer, WebGlProgram,
    WebGlUniformLocation, WebGlVertexArrayObject,
};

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

/// Un lot d'instances : programme, VAO, tampon GPU et copie CPU pré-allouée.
struct Lot {
    prog: WebGlProgram,
    vao: WebGlVertexArrayObject,
    buf: WebGlBuffer,
    u_vue: Option<WebGlUniformLocation>,
    /// Données d'instances (u32 : flottants en bits + couleurs empaquetées).
    data: Vec<u32>,
    mots_par_instance: usize,
    count: usize,
}

pub struct Renderer {
    gl: Gl,
    agents: Lot,
    rects: Lot,
    u_rayon: Option<WebGlUniformLocation>,
    width: u32,
    height: u32,
    fond: [f32; 3],
}

fn compile(gl: &Gl, vs: &str, fs: &str) -> Result<WebGlProgram, ErreurRendu> {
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
    gl.attach_shader(&p, &shader(Gl::VERTEX_SHADER, vs)?);
    gl.attach_shader(&p, &shader(Gl::FRAGMENT_SHADER, fs)?);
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
    Ok(p)
}

/// Attribut d'instance : (location, nombre de composantes, type GL, normalisé, décalage en octets).
type Attr = (u32, i32, u32, bool, i32);

fn lot(
    gl: &Gl,
    quad: &WebGlBuffer,
    vs: &str,
    fs: &str,
    attrs: &[Attr],
    mots_par_instance: usize,
    capacite: usize,
) -> Result<Lot, ErreurRendu> {
    let prog = compile(gl, vs, fs)?;
    let vao = gl
        .create_vertex_array()
        .ok_or(ErreurRendu::Ressource("VAO"))?;
    gl.bind_vertex_array(Some(&vao));
    gl.bind_buffer(Gl::ARRAY_BUFFER, Some(quad));
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_with_i32(0, 2, Gl::FLOAT, false, 0, 0);
    let buf = gl.create_buffer().ok_or(ErreurRendu::Ressource("tampon"))?;
    gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&buf));
    let stride = (mots_par_instance * 4) as i32;
    gl.buffer_data_with_i32(Gl::ARRAY_BUFFER, stride * capacite as i32, Gl::DYNAMIC_DRAW);
    for &(loc, n, ty, norm, off) in attrs {
        gl.enable_vertex_attrib_array(loc);
        gl.vertex_attrib_pointer_with_i32(loc, n, ty, norm, stride, off);
        gl.vertex_attrib_divisor(loc, 1);
    }
    gl.bind_vertex_array(None);
    let u_vue = gl.get_uniform_location(&prog, "u_vue");
    Ok(Lot {
        prog,
        vao,
        buf,
        u_vue,
        data: vec![0; capacite * mots_par_instance],
        mots_par_instance,
        count: 0,
    })
}

impl Lot {
    fn upload(&self, gl: &Gl) {
        if self.count == 0 {
            return;
        }
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.buf));
        let len = self.count * self.mots_par_instance;
        // SAFETY : la vue sur la mémoire wasm est utilisée immédiatement, sans allocation
        // entre sa création et l'appel (la mémoire ne peut donc pas être déplacée).
        unsafe {
            let view = Uint32Array::view(&self.data[..len]);
            gl.buffer_sub_data_with_i32_and_array_buffer_view(Gl::ARRAY_BUFFER, 0, &view);
        }
    }
}

impl Renderer {
    /// Crée le moteur de rendu sur un `<canvas>`. `max_agents` dimensionne les tampons.
    pub fn new(canvas: &HtmlCanvasElement, max_agents: usize) -> Result<Self, ErreurRendu> {
        let opts = Object::new();
        for (k, v) in [
            ("alpha", false),
            ("antialias", false),
            ("depth", false),
            ("stencil", false),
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

        let quad = gl.create_buffer().ok_or(ErreurRendu::Ressource("quad"))?;
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&quad));
        let coins: [f32; 8] = [-1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0];
        // SAFETY : vue utilisée immédiatement (voir `Lot::upload`).
        unsafe {
            gl.buffer_data_with_array_buffer_view(
                Gl::ARRAY_BUFFER,
                &js_sys::Float32Array::view(&coins),
                Gl::STATIC_DRAW,
            );
        }

        let agents = lot(
            &gl,
            &quad,
            AGENT_VS,
            AGENT_FS,
            &[
                (1, 2, Gl::FLOAT, false, 0),
                (2, 4, Gl::UNSIGNED_BYTE, true, 8),
            ],
            3,
            max_agents.max(1),
        )?;
        let rects = lot(
            &gl,
            &quad,
            RECT_VS,
            RECT_FS,
            &[
                (1, 4, Gl::FLOAT, false, 0),
                (2, 4, Gl::UNSIGNED_BYTE, true, 16),
            ],
            5,
            1024,
        )?;
        let u_rayon = gl.get_uniform_location(&agents.prog, "u_rayon");
        Ok(Renderer {
            gl,
            agents,
            rects,
            u_rayon,
            width: canvas.width(),
            height: canvas.height(),
            fond: [0.93, 0.90, 0.83],
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.width = width.max(1);
        self.height = height.max(1);
    }

    pub fn aspect(&self) -> f32 {
        self.width as f32 / self.height as f32
    }

    pub fn set_fond(&mut self, r: f32, g: f32, b: f32) {
        self.fond = [r, g, b];
    }

    /// Vide la liste des rectangles statiques.
    pub fn clear_rects(&mut self) {
        self.rects.count = 0;
    }

    /// Ajoute un rectangle (coin haut-gauche `x, y`, taille `w × h`, en mètres).
    pub fn push_rect(&mut self, x: f32, y: f32, w: f32, h: f32, couleur: u32) {
        let cap = self.rects.data.len() / 5;
        if self.rects.count >= cap {
            return;
        }
        let o = self.rects.count * 5;
        let d = &mut self.rects.data[o..o + 5];
        d[0] = x.to_bits();
        d[1] = y.to_bits();
        d[2] = w.to_bits();
        d[3] = h.to_bits();
        d[4] = couleur;
        self.rects.count += 1;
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

    /// Dessine une image complète.
    pub fn draw(&self, vue: [f32; 4], rayon_agent: f32) {
        let gl = &self.gl;
        gl.viewport(0, 0, self.width as i32, self.height as i32);
        let [r, g, b] = self.fond;
        gl.clear_color(r, g, b, 1.0);
        gl.clear(Gl::COLOR_BUFFER_BIT);

        for (lot, est_agent) in [(&self.rects, false), (&self.agents, true)] {
            if lot.count == 0 {
                continue;
            }
            gl.use_program(Some(&lot.prog));
            gl.uniform4f(lot.u_vue.as_ref(), vue[0], vue[1], vue[2], vue[3]);
            if est_agent {
                gl.uniform1f(self.u_rayon.as_ref(), rayon_agent);
            }
            gl.bind_vertex_array(Some(&lot.vao));
            lot.upload(gl);
            gl.draw_arrays_instanced(Gl::TRIANGLE_STRIP, 0, 4, lot.count as i32);
        }
        gl.bind_vertex_array(None);
    }
}
