pub const SOLID_VS: &str = r#"#version 150
in vec3 a_pos;
in vec3 a_normal;
in vec3 a_color;
uniform mat4 u_mvp;
out vec3 v_normal;
out vec3 v_color;
void main() {
    v_normal = a_normal;
    v_color = a_color;
    gl_Position = u_mvp * vec4(a_pos, 1.0);
}
"#;

pub const SOLID_FS: &str = r#"#version 150
in vec3 v_normal;
in vec3 v_color;
uniform vec3 u_light;
uniform float u_alpha;
out vec4 out_color;
void main() {
    float ndl = max(dot(normalize(v_normal), normalize(u_light)), 0.0);
    float ambient = 0.28;
    float shade = ambient + (1.0 - ambient) * ndl;
    float a = u_alpha;
    if (a <= 0.0) a = 1.0;
    out_color = vec4(v_color * shade, a);
}
"#;

pub const LINE_VS: &str = r#"#version 150
in vec3 a_pos;
uniform mat4 u_mvp;
void main() {
    gl_Position = u_mvp * vec4(a_pos, 1.0);
}
"#;

pub const LINE_FS: &str = r#"#version 150
uniform vec3 u_color;
out vec4 out_color;
void main() {
    out_color = vec4(u_color, 1.0);
}
"#;
