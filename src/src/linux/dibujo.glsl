// Lo mismo que `sombras/dibujo.hlsl`, para OpenGL. Si se cambia uno, hay que cambiar el otro.
// Antes de cada parte se agrega la versión y `#define` con su nombre: VS, PS, FLAT, DOWN o UP.
precision highp float;
precision highp int;
precision highp sampler2D;
precision highp sampler2DArray;

uniform vec4 screen; // tamaño de la ventana y mouse
uniform vec4 tone;   // sin uso, saturación, brillo y blanco del fondo de vidrio
uniform sampler2D atlas;
uniform sampler2DArray small_;
uniform sampler2DArray medium_;
uniform sampler2DArray large_;
uniform sampler2DArray wall;
uniform sampler2D behind;
uniform sampler2D before;

#define saturate(x) clamp(x, 0., 1.)

#ifdef VS
layout(location = 0) in vec4 a_rect;
layout(location = 1) in vec4 a_clip;
layout(location = 2) in vec4 a_uv;
layout(location = 3) in vec4 a_c1;
layout(location = 4) in vec4 a_c2;
layout(location = 5) in vec4 a_p; // radio, borde o difuminado, tipo, capa
layout(location = 6) in vec4 a_g; // radio del recorte, brillo, dirección del degradado, luz del mouse
layout(location = 7) in vec4 a_h; // desvanecido: eje, desde, hasta, mínimo
out vec2 uv;
flat out vec4 rect; flat out vec4 clip_; flat out vec4 c1; flat out vec4 c2;
flat out vec4 p; flat out vec4 g; flat out vec4 h;

void main() {
    vec2 k = vec2(gl_VertexID & 1, gl_VertexID >> 1);
    // Un píxel de más para suavizar el borde; una sombra necesita todo su difuminado.
    float more = a_p.z == 5. ? a_p.y + 1. : a_p.z == 1. ? 0. : 1.;
    vec2 at = a_rect.xy - more + k * (a_rect.zw + 2. * more);
    vec2 t = (at - a_rect.xy) / max(a_rect.zw, .001);
    gl_Position = vec4(at / screen.xy * vec2(2, -2) + vec2(-1, 1), 0, 1);
    uv = mix(a_uv.xy, a_uv.zw, t);
    rect = a_rect; clip_ = a_clip; c1 = a_c1; c2 = a_c2; p = a_p; g = a_g; h = a_h;
}
#endif

#ifdef PS
in vec2 uv;
flat in vec4 rect; flat in vec4 clip_; flat in vec4 c1; flat in vec4 c2;
flat in vec4 p; flat in vec4 g; flat in vec4 h;
out vec4 color;

float edge(vec2 q, vec4 r, float rad) {
    vec2 mid = r.zw * .5;
    float round_ = min(rad, min(mid.x, mid.y));
    vec2 d = abs(q - r.xy - mid) - mid + round_;
    return length(max(d, 0.)) + min(max(d.x, d.y), 0.) - round_;
}
vec3 vivid(vec3 c, float s) { return mix(vec3(dot(c, vec3(.299, .587, .114))), c, s); }

void main() {
    // OpenGL cuenta desde abajo, y Fluify desde arriba.
    vec2 q = vec2(gl_FragCoord.x, screen.y - gl_FragCoord.y);
    // Un poco más nítido que lo normal: 2 elevado a -0,4.
    vec2 gx = dFdx(uv) * .758, gy = dFdy(uv) * .758;
    float a = g.x < 0. ? 1. : saturate(.5 - edge(q, vec4(clip_.xy, clip_.zw - clip_.xy), g.x));
    if (h.x > 0.) {
        float at = h.x < 1.5 ? q.y : q.x;
        float t = saturate((at - h.y) / (h.z - h.y));
        a *= mix(h.w, 1., t * t * (3. - 2. * t));
    }
    int kind = int(p.z + .5);
    vec4 c = c1;
    if (kind == 1) {
        a *= textureLod(atlas, uv, 0.).r;
        if (g.z > 3.5) {
            // El corazón se llena de abajo hacia arriba, con la superficie en movimiento.
            vec2 t = saturate((q - rect.xy) / rect.zw);
            float top = 1. - c2.x + c2.z * sin(t.x * 9. + c2.y);
            a *= saturate((t.y - top) * rect.w + .5);
        } else if (g.z > 2.5) {
            // El logo lleva un degradado en diagonal.
            vec2 t = saturate((q - rect.xy) / rect.zw);
            c = mix(c1, c2, (t.x + t.y) * .5);
        }
    } else {
        float d = edge(q, rect, p.x);
        float in_ = saturate(.5 - d);
        if (kind == 0) {
            vec2 t = saturate((q - rect.xy) / rect.zw);
            c = mix(c1, c2, g.z == 0. ? 0. : g.z < 1.5 ? t.y : t.x);
            a *= in_ * (p.y > 0. ? saturate(d + p.y + .5) : 1.);
        } else if (kind == 5) {
            float s = saturate((p.y - d) / (2. * p.y));
            a *= s * s * (3. - 2. * s);
        } else if (kind == 6) {
            vec2 m = rect.xy + rect.zw * .5;
            float t = saturate(length((q - m) / (rect.zw * .5)));
            a *= mix(1., .35, saturate(t / .6)) * (1. - smoothstep(.3, 1., t));
        } else if (kind == 7) {
            // Fondo de los temas de vidrio: la portada ya viene difuminada.
            vec3 w = textureLod(wall, vec3(uv, p.w), 0.).rgb;
            c = vec4(saturate(mix(vivid(w, tone.y) * tone.z, vec3(1), tone.w)), c1.a);
        } else if (kind == 8) {
            // Cambio de tema: lo anterior queda afuera del círculo que crece.
            c = vec4(texelFetch(before, ivec2(gl_FragCoord.xy), 0).rgb, 1);
            a *= saturate(length(q - c2.xy) - c2.z + .5);
        } else if (kind == 11) {
            // Botón líquido: un círculo que ondula y se estira hacia el mouse.
            vec2 v = q - rect.xy - rect.zw * .5;
            float n = length(v), t = n > 0. ? atan(v.y, v.x) : 0.;
            float wave = .6 * sin(3. * t + c2.y) + .4 * sin(2. * t - 1.3 * c2.y);
            float pull = dot(v / max(n, .001), h.yz);
            float r = p.x * (1. + c2.x * wave + pull * abs(pull) * 6.);
            a *= saturate(.5 - (n - r));
        } else if (kind >= 9) {
            // Vidrio. 9: apoyado en el fondo. 10: flotante, con lo de atrás difuminado.
            vec2 mid = rect.zw * .5, v = q - rect.xy - mid;
            float r = min(p.x, min(mid.x, mid.y));
            vec2 k = max(abs(v) - mid + r, 0.) * sign(v);
            vec2 n = dot(k, k) > .01 ? normalize(k) : (mid.x - abs(v.x) < mid.y - abs(v.y) ? vec2(sign(v.x), 0) : vec2(0, sign(v.y)));
            float deep = -d;
            float base = c1.a;
            vec3 under = c1.rgb;
            if (kind == 10) {
                // Cerca del borde la imagen se curva, como en un vidrio grueso.
                float near = saturate(1. - deep / 18.);
                vec2 at = (q - n * near * near * 26.) / screen.xy;
                vec3 b = vivid(textureLod(behind, vec2(at.x, 1. - at.y), 0.).rgb, 1.6);
                under = mix(b, c1.rgb, c1.a);
                base = g.y;
            }
            float line_ = saturate(1.5 - deep) * c2.a;
            float shine = line_ * mix(.28, 1., saturate(-n.y)) + saturate(1. - deep / 14.) * .16 * saturate(-n.y) * c2.a;
            float close = saturate(1. - length(q - screen.zw) / (g.w * 340. + 1.));
            shine = saturate(shine + g.w * .20 * close * close);
            float whole = shine + base * (1. - shine);
            c = vec4((c2.rgb * shine + under * base * (1. - shine)) / max(whole, .001), whole);
            a *= in_;
        } else {
            vec3 at = vec3(uv, p.w);
            vec4 t;
            if (kind == 2) t = textureGrad(small_, at, gx, gy);
            else if (kind == 3) t = textureGrad(medium_, at, gx, gy);
            else t = textureGrad(large_, at, gx, gy);
            c = vec4(t.rgb * g.y, c1.a);
            // Una tira: las esquinas son las de la tarjeta entera, que viene en c2.
            if (p.y > 0.) in_ = saturate(.5 - edge(q, c2, p.x)) * saturate(.5 - edge(q, rect, 0.));
            a *= in_;
        }
    }
    // Un ruido mínimo evita las franjas en los degradados oscuros.
    if (kind == 6 || kind == 7) c.rgb += (fract(52.9829 * fract(dot(q, vec2(.06711, .00584)))) - .5) / 128.;
    color = vec4(c.rgb, c.a * a);
}
#endif

// Copias a menor tamaño para difuminar lo que queda detrás del vidrio.
#ifdef FLAT
out vec2 uv;
void main() {
    uv = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
    gl_Position = vec4(uv * 2. - 1., 0, 1);
}
#endif

#ifdef DOWN
in vec2 uv;
out vec4 color;
vec3 see(float x, float y) { return textureLod(before, uv + vec2(x, y) / vec2(textureSize(before, 0)), 0.).rgb; }
void main() {
    color = vec4((see(0., 0.) * 4. + see(-1., -1.) + see(1., -1.) + see(-1., 1.) + see(1., 1.)) / 8., 1);
}
#endif

#ifdef UP
in vec2 uv;
out vec4 color;
vec3 see(float x, float y) { return textureLod(before, uv + .5 * vec2(x, y) / vec2(textureSize(before, 0)), 0.).rgb; }
void main() {
    vec3 c = see(-2., 0.) + see(2., 0.) + see(0., -2.) + see(0., 2.);
    c += 2. * (see(-1., 1.) + see(1., 1.) + see(-1., -1.) + see(1., -1.));
    color = vec4(c / 12., 1);
}
#endif
