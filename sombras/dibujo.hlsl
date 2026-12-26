// Un solo programa dibuja toda la interfaz: rectángulos, textos, portadas, sombras y vidrio.
cbuffer Frame : register(b0) {
    float2 size; float2 mouse;
    float light; float sat; float bright; float wash;
};
Texture2D<float4> atlas : register(t0);
Texture2DArray<float4> small : register(t1);
Texture2DArray<float4> medium : register(t2);
Texture2DArray<float4> large : register(t3);
Texture2DArray<float4> wall : register(t4);
Texture2D<float4> behind : register(t5);
Texture2D<float4> before : register(t6);
SamplerState soft : register(s0);

struct In {
    float4 rect : A; float4 clip : B; float4 uv : C; float4 c1 : D; float4 c2 : E;
    float4 p : F;   // radio, borde o difuminado, tipo, capa
    float4 g : G;   // radio del recorte, brillo, dirección del degradado, luz del mouse
    float4 h : H;   // desvanecido: eje, desde, hasta, mínimo
    uint id : SV_VertexID;
};
struct Mid {
    float4 pos : SV_Position; float2 uv : UV;
    nointerpolation float4 rect : A; nointerpolation float4 clip : B;
    nointerpolation float4 c1 : D; nointerpolation float4 c2 : E;
    nointerpolation float4 p : F; nointerpolation float4 g : G; nointerpolation float4 h : H;
};

Mid vs(In i) {
    Mid o;
    float2 k = float2(i.id & 1, i.id >> 1);
    // Un píxel de más para suavizar el borde; una sombra necesita todo su difuminado.
    float out_ = i.p.z == 5 ? i.p.y + 1 : i.p.z == 1 ? 0 : 1;
    float2 at = i.rect.xy - out_ + k * (i.rect.zw + 2 * out_);
    float2 t = (at - i.rect.xy) / max(i.rect.zw, .001);
    o.pos = float4(at / size * float2(2, -2) + float2(-1, 1), 0, 1);
    o.uv = lerp(i.uv.xy, i.uv.zw, t);
    o.rect = i.rect; o.clip = i.clip; o.c1 = i.c1; o.c2 = i.c2; o.p = i.p; o.g = i.g; o.h = i.h;
    return o;
}

float edge(float2 q, float4 r, float rad) {
    float2 half_ = r.zw * .5, d = abs(q - r.xy - half_) - half_ + min(rad, min(half_.x, half_.y));
    return length(max(d, 0)) + min(max(d.x, d.y), 0) - min(rad, min(half_.x, half_.y));
}
float3 vivid(float3 c, float s) { return lerp(dot(c, float3(.299, .587, .114)).xxx, c, s); }

float4 ps(Mid i) : SV_Target {
    float2 q = i.pos.xy, gx = ddx(i.uv), gy = ddy(i.uv);
    float a = i.g.x < 0 ? 1 : saturate(.5 - edge(q, float4(i.clip.xy, i.clip.zw - i.clip.xy), i.g.x));
    if (i.h.x > 0) {
        float at = i.h.x < 1.5 ? q.y : q.x;
        a *= lerp(i.h.w, 1, smoothstep(0, 1, saturate((at - i.h.y) / (i.h.z - i.h.y))));
    }
    float kind = i.p.z;
    float4 c = i.c1;
    [branch] if (kind == 1) {
        a *= atlas.SampleLevel(soft, i.uv, 0).r;
        // El logo lleva un degradado en diagonal.
        if (i.g.z > 3.5) {
            // El corazón se llena de abajo hacia arriba, con la superficie en movimiento.
            float2 t = saturate((q - i.rect.xy) / i.rect.zw);
            float top = 1 - i.c2.x + i.c2.z * sin(t.x * 9 + i.c2.y);
            a *= saturate((t.y - top) * i.rect.w + .5);
        } else if (i.g.z > 2.5) { float2 t = saturate((q - i.rect.xy) / i.rect.zw); c = lerp(i.c1, i.c2, (t.x + t.y) * .5); }
    } else {
        float d = edge(q, i.rect, i.p.x);
        float in_ = saturate(.5 - d);
        [branch] if (kind == 0) {
            float2 t = saturate((q - i.rect.xy) / i.rect.zw);
            c = lerp(i.c1, i.c2, i.g.z == 0 ? 0 : i.g.z < 1.5 ? t.y : t.x);
            a *= in_ * (i.p.y > 0 ? saturate(d + i.p.y + .5) : 1);
        } else if (kind == 5) {
            float s = saturate((i.p.y - d) / (2 * i.p.y)); a *= s * s * (3 - 2 * s);
        } else if (kind == 6) {
            float2 m = i.rect.xy + i.rect.zw * .5;
            float t = saturate(length((q - m) / (i.rect.zw * .5)));
            a *= lerp(1, .35, saturate(t / .6)) * (1 - smoothstep(.3, 1, t));
        } else if (kind == 7) {
            // Fondo de los temas de vidrio: la portada ya viene difuminada.
            float3 w = wall.SampleLevel(soft, float3(i.uv, i.p.w), 0).rgb;
            c = float4(saturate(lerp(vivid(w, sat) * bright, 1, wash)), i.c1.a);
        } else if (kind == 8) {
            // Cambio de tema: lo anterior queda afuera del círculo que crece.
            c = float4(before.Load(int3(q, 0)).rgb, 1);
            a *= saturate(length(q - i.c2.xy) - i.c2.z + .5);
        } else if (kind == 11) {
            // Botón líquido: un círculo que ondula y se estira hacia el mouse.
            float2 v = q - i.rect.xy - i.rect.zw * .5;
            float n = length(v), t = atan2(v.y, v.x);
            float wave = .6 * sin(3 * t + i.c2.y) + .4 * sin(2 * t - 1.3 * i.c2.y);
            float pull = dot(v / max(n, .001), i.h.yz);
            float r = i.p.x * (1 + i.c2.x * wave + pull * abs(pull) * 6);
            a *= saturate(.5 - (n - r));
        } else if (kind >= 9) {
            // Vidrio. 9: apoyado en el fondo. 10: flotante, con lo de atrás difuminado.
            float2 half_ = i.rect.zw * .5, v = q - i.rect.xy - half_;
            float r = min(i.p.x, min(half_.x, half_.y));
            float2 k = max(abs(v) - half_ + r, 0) * sign(v);
            float2 n = dot(k, k) > .01 ? normalize(k) : (half_.x - abs(v.x) < half_.y - abs(v.y) ? float2(sign(v.x), 0) : float2(0, sign(v.y)));
            float in2 = -d;
            float base = i.c1.a;
            float3 under = i.c1.rgb;
            if (kind == 10) {
                // Cerca del borde la imagen se curva, como en un vidrio grueso.
                float bend = pow(saturate(1 - in2 / 18), 2) * 26;
                float3 b = vivid(behind.SampleLevel(soft, (q - n * bend) / size, 0).rgb, 1.6);
                under = lerp(b, i.c1.rgb, i.c1.a);
                base = i.g.y;
            }
            float line_ = saturate(1.5 - in2) * i.c2.a;
            float shine = line_ * lerp(.28, 1, saturate(-n.y)) + saturate(1 - in2 / 14) * .16 * saturate(-n.y) * i.c2.a;
            float glare = i.g.w * .20 * pow(saturate(1 - length(q - mouse) / (i.g.w * 340 + 1)), 2);
            shine = saturate(shine + glare);
            float whole = shine + base * (1 - shine);
            c = float4((i.c2.rgb * shine + under * base * (1 - shine)) / max(whole, .001), whole);
            a *= in_;
        } else {
            float3 at = float3(i.uv, i.p.w);
            float4 t;
            if (kind == 2) t = small.SampleGrad(soft, at, gx, gy);
            else if (kind == 3) t = medium.SampleGrad(soft, at, gx, gy);
            else t = large.SampleGrad(soft, at, gx, gy);
            c = float4(t.rgb * i.g.y, i.c1.a);
            // Una tira: las esquinas son las de la tarjeta entera, que viene en c2.
            if (i.p.y > 0) in_ = saturate(.5 - edge(q, i.c2, i.p.x)) * saturate(.5 - edge(q, i.rect, 0));
            a *= in_;
        }
    }
    // Un ruido mínimo evita las franjas en los degradados oscuros.
    if (kind == 6 || kind == 7) c.rgb += (frac(52.9829 * frac(dot(q, float2(.06711, .00584)))) - .5) / 128;
    return float4(c.rgb, c.a * a);
}

// Copias a menor tamaño para difuminar lo que queda detrás del vidrio.
struct Flat { float4 pos : SV_Position; float2 uv : UV; };
Flat vs_flat(uint id : SV_VertexID) {
    Flat o; o.uv = float2((id << 1) & 2, id & 2);
    o.pos = float4(o.uv * float2(2, -2) + float2(-1, 1), 0, 1); return o;
}
float4 ps_down(Flat i) : SV_Target {
    float w, h; before.GetDimensions(w, h); float2 e = 1 / float2(w, h);
    float3 c = before.SampleLevel(soft, i.uv, 0).rgb * 4;
    c += before.SampleLevel(soft, i.uv + e * float2(-1, -1), 0).rgb + before.SampleLevel(soft, i.uv + e * float2(1, -1), 0).rgb;
    c += before.SampleLevel(soft, i.uv + e * float2(-1, 1), 0).rgb + before.SampleLevel(soft, i.uv + e * float2(1, 1), 0).rgb;
    return float4(c / 8, 1);
}
float4 ps_up(Flat i) : SV_Target {
    float w, h; before.GetDimensions(w, h); float2 e = .5 / float2(w, h);
    float3 c = 0;
    c += before.SampleLevel(soft, i.uv + e * float2(-2, 0), 0).rgb + before.SampleLevel(soft, i.uv + e * float2(2, 0), 0).rgb;
    c += before.SampleLevel(soft, i.uv + e * float2(0, -2), 0).rgb + before.SampleLevel(soft, i.uv + e * float2(0, 2), 0).rgb;
    c += 2 * (before.SampleLevel(soft, i.uv + e * float2(-1, 1), 0).rgb + before.SampleLevel(soft, i.uv + e * float2(1, 1), 0).rgb);
    c += 2 * (before.SampleLevel(soft, i.uv + e * float2(-1, -1), 0).rgb + before.SampleLevel(soft, i.uv + e * float2(1, -1), 0).rgb);
    return float4(c / 12, 1);
}
