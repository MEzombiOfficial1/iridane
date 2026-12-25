uniform vec4 V[15];
uniform sampler2D backdrop;
in vec2 at;
layout(location = 0, index = 0) out vec4 color;
layout(location = 0, index = 1) out vec4 cover;

#define g_bounds V[0]
#define g_tint V[1]
#define g_inner_amount V[2].x
#define g_inner_height V[2].y
#define g_outer_amount V[2].z
#define g_outer_height V[2].w
#define g_dispersion V[3].x
#define g_blur V[3].y
#define g_magnify V[3].z
#define g_opacity V[3].w
#define g_face_lo V[4].x
#define g_face_hi V[4].y
#define g_saturation V[4].z
#define g_light_bend V[4].w
#define g_rim V[5].x
#define g_rim_width V[5].y
#define g_dark_edge V[5].z
#define g_light_spill V[5].w
#define g_inner_glow V[6].x
#define g_inner_shadow V[6].y
#define g_brightness V[6].z
#define g_rim_base V[6].w
#define g_pinch V[7].x
#define g_pinch_width V[7].y
#define g_origin V[7].zw
#define g_shadow V[8].x
#define g_shadow_radius V[8].y
#define g_shadow_y V[8].z
#define g_shadow_tint V[8].w
#define g_glow_pos V[9].xy
#define g_glow V[9].z
#define g_glow_radius V[9].w
#define g_center V[10].xy
#define g_half V[10].zw
#define g_radius V[11].xy
#define g_power V[11].z
#define g_ppp V[11].w
#define g_color V[12]
#define g_region V[13]
#define g_sheet V[14].xy
#define g_mode V[14].z
#define g_solid V[14].w

vec2 place(vec2 p) {
    vec2 q = clamp(p - g_region.xy, vec2(0.5), g_region.zw - 0.5);
    return vec2(q.x, g_region.w - q.y) / g_sheet;
}

vec2 hold(vec2 uv, vec2 dim) {
    return clamp(uv, 0.5 / dim, g_region.zw / g_sheet - 0.5 / dim);
}

vec3 sd_squircle(vec2 p, vec2 extent, vec2 r_in, float n) {
    vec2 r = max(min(r_in, extent), vec2(0.001));
    vec2 s = mix(vec2(-1.0), vec2(1.0), greaterThanEqual(p, vec2(0.0)));
    vec2 q = abs(p) - (extent - r);
    if (q.x > 0.0 && q.y > 0.0) {
        vec2 u = q / r;
        float l = pow(pow(u.x, n) + pow(u.y, n), 1.0 / n);
        float k = pow(l, 1.0 - n);
        vec2 g = vec2(pow(u.x, n - 1.0), pow(u.y, n - 1.0)) * k / r;
        float gl = max(length(g), 1e-5);
        return vec3((l - 1.0) / gl, s * g / gl);
    }
    vec2 e = q - r;
    if (e.x > e.y) {
        return vec3(e.x, s.x, 0.0);
    }
    return vec3(e.y, 0.0, s.y);
}

float edge_aa(float d) {
    return 1.0 - smoothstep(-0.72, 0.72, d);
}

float luma(vec3 c) {
    return dot(c, vec3(0.299, 0.587, 0.114));
}

float bevel(float t) {
    float u = 1.0 - clamp(t, 0.0, 1.0);
    return 1.0 - sqrt(max(1.0 - u * u, 0.0));
}

float lens(float depth, float side, float w) {
    float wide = clamp(1.0 + 1.5 * w, 0.4, 3.0);
    float d = g_outer_amount * bevel(depth / max(g_outer_height, 0.5))
        - g_inner_amount * mix(1.0, side, g_tint.x) * bevel(depth / max(g_inner_height * wide, 0.5));
    if (g_pinch > 0.0) {
        float h = sin(3.14159265 * clamp(depth / max(g_pinch_width, 1.0), 0.0, 1.0));
        d += g_pinch * (1.0 + 0.3 * w) * mix(1.0, 1.0 - side, g_tint.x) * h * h;
    }
    return d;
}

float gauss(float x) {
    return exp(-x * x);
}

vec3 bicubic(vec2 uv, float lod) {
    vec2 dim = vec2(textureSize(backdrop, int(lod)));
    vec2 x = uv * dim - 0.5;
    vec2 f = fract(x);
    vec2 i = floor(x);
    vec2 w0 = (1.0 - f) * (1.0 - f) * (1.0 - f) / 6.0;
    vec2 w1 = (4.0 - 6.0 * f * f + 3.0 * f * f * f) / 6.0;
    vec2 w3 = f * f * f / 6.0;
    vec2 w2 = 1.0 - w0 - w1 - w3;
    vec2 g0 = w0 + w1;
    vec2 g1 = w2 + w3;
    vec2 h0 = hold((i - 0.5 + w1 / g0) / dim, dim);
    vec2 h1 = hold((i + 1.5 + w3 / g1) / dim, dim);
    vec3 a = textureLod(backdrop, vec2(h0.x, h0.y), lod).rgb;
    vec3 b = textureLod(backdrop, vec2(h1.x, h0.y), lod).rgb;
    vec3 c = textureLod(backdrop, vec2(h0.x, h1.y), lod).rgb;
    vec3 d = textureLod(backdrop, vec2(h1.x, h1.y), lod).rgb;
    return mix(mix(d, c, g0.x), mix(b, a, g0.x), g0.y);
}

vec3 sample_bg(vec2 p, float r) {
        vec2 uv = place(p);
    if (r < 0.35) {
        return textureLod(backdrop, uv, 0.0).rgb;
    }
    float lod = clamp(log2(1.0 + r * 0.75), 0.0, 5.0);
    float l0 = floor(lod);
    vec3 a = bicubic(uv, l0);
    if (lod - l0 < 0.02) {
        return a;
    }
    vec3 first = a;
    if (l0 < 0.5) {
        first = textureLod(backdrop, uv, 0.0).rgb;
    }
    return mix(first, bicubic(uv, min(l0 + 1.0, 5.0)), lod - l0);
}

vec3 sample_wide(vec2 p, float r) {
        float lod = clamp(round(log2(1.0 + r * 0.75)), 0.0, 5.0);
    return bicubic(place(p), lod);
}

float seen(vec2 p, float r) {
    return textureLod(backdrop, place(p), clamp(log2(1.0 + r * 0.75), 0.0, 5.0)).a;
}

vec3 vibrance(vec3 c, float s) {
    return max(mix(vec3(luma(c)), c, s), vec3(0.0));
}

vec4 shade(vec2 p) {
    vec3 f = sd_squircle(p - g_center, g_half, g_radius, g_power);
    float f_half = min(g_half.x, g_half.y);
    float d = f.x;
    vec2 n = f.yz / max(length(f.yz), 1e-4);
    float cov = edge_aa(d);
    vec4 below = vec4(0.0);
    if (cov < 1.0 && g_shadow > 0.001) {
        float ds = sd_squircle(p - vec2(0.0, g_shadow_y) - g_center, g_half, g_radius, g_power).x;
        float soft = 1.0 / (1.0 + exp(ds / (g_shadow_radius * 0.38)));
        float contact = exp(-max(d, 0.0) / (1.2 * g_ppp)) * min(g_dark_edge, 0.3) * 0.30;
        float a = clamp(g_shadow * soft + contact * g_opacity, 0.0, 1.0);
        vec3 rgb = vec3(0.0);
        if (g_shadow_tint > 0.0 && a > 0.004) {
            vec2 q = p - n * (max(d, 0.0) + f_half * 0.95);
            float spread_px = max(f_half * 1.6, 10.0 * g_ppp);
            vec3 bg = vibrance(sample_wide(mix(q, g_origin, 0.55), spread_px), 2.4);
            rgb = min(bg * bg * 1.05, vec3(1.0)) * g_shadow_tint;
        }
        below = vec4(rgb * a, a);
    }

    vec4 result = below;
    cover = vec4(below.a);
    if (cov > 0.0) {
        float depth = max(-d, 0.0);
        float op = g_opacity;
        float cb = cos(g_light_bend);
        float sb = sin(g_light_bend);
        vec2 light = vec2(vec2(0.0, -1.0).x * cb - vec2(0.0, -1.0).y * sb, vec2(0.0, -1.0).x * sb + vec2(0.0, -1.0).y * cb);
        float facing = dot(n, light);
        float toward_light = max(facing, 0.0);
        float away = max(-facing, 0.0);
        float even = mix(1.0, -0.55, smoothstep(0.0, 0.5, away));
        float dispersion = g_dispersion * even * (1.0 - g_tint.y);
        float corner = g_dispersion * 2.0 * n.x * n.y * g_tint.y;
        vec2 base = g_origin + (p - g_origin) / max(g_magnify, 0.05);
        float side = n.x * n.x * n.x * n.x;
        vec3 c = g_color.rgb;
        float through = 0.0;
        if (g_solid < 0.5) {
            float shift = lens(depth, side, 0.0);
            float foot = abs(1.0 - lens(depth + 0.5, side, 0.0) + lens(max(depth - 0.5, 0.0), side, 0.0));
            float blur = g_blur * mix(0.45, 1.0, smoothstep(0.0, max(g_inner_height, 1.0), depth));

            float spread = abs(shift * dispersion) + abs(corner) * 4.0 * step(depth, max(g_pinch_width, g_inner_height));
            if (blur < 3.0 && (spread > 0.35 || foot > 1.3)) {
                vec3 sum = vec3(0.0);
                vec3 wsum = vec3(0.0);
                float rr = max((blur < 1.2 ? 0.0 : blur), min(foot * 0.09, 2.0));
                int steps = (abs(corner) > 0.1 ? 16 : 8);
                for (int i = 0; i < steps; i++) {
                    float t = (float(i) + 0.5) / float(steps);
                    float sub = (float((i * 5 + 2) % steps) + 0.5) / float(steps) - 0.5;
                    vec3 w = max(vec3(1.0) - abs(vec3(t) - vec3(0.0, 0.5, 1.0)) * 1.9, vec3(0.0));
                    float hue = 1.0 - 2.0 * t;
                    float k = lens(max(depth + sub, 0.0), side, corner * hue) * (1.0 + dispersion * hue) - sub;
                    sum += sample_bg(base + n * k, rr) * w;
                    wsum += w;
                }
                c = sum / wsum;
            } else {
                blur = max(blur, min((foot - 1.0) * 0.4, 6.0));
                if (spread > 0.35) {
                    c.r = sample_bg(base + n * shift * (1.0 + dispersion), blur).r;
                    c.g = sample_bg(base + n * shift, blur).g;
                    c.b = sample_bg(base + n * shift * (1.0 - dispersion), blur).b;
                } else {
                    c = sample_bg(base + n * shift, blur);
                }
            }
            if (g_light_spill > 0.0) {
                float e = g_light_spill * (1.0 - 0.5 * g_tint.z) * exp(-depth / max(g_inner_height * 0.8, 1.0));
                if (e > 0.008) {
                    vec2 q = p + n * (g_inner_height * 0.8 + 6.0 * g_ppp);
                    c = mix(c, vibrance(sample_wide(q, 14.0 * g_ppp), 1.5), e);
                }
            }
            c = vibrance(c, mix(1.0, g_saturation, op));
            float lum = luma(c);
            float lo = mix(0.0, g_face_lo, op);
            float hi = mix(1.0, g_face_hi, op);
            c = vec3(lo) + c * (hi - lo);
            through = (1.0 - seen(base + n * shift, blur)) * (hi - lo);

            float ta = g_color.a * op;
            if (ta > 0.0) {
                vec3 toned = g_color.rgb * (0.86 + 0.26 * lum) + vec3(0.05 * lum);
                c = mix(c, mix(g_color.rgb, toned, g_tint.a), ta);
                through *= 1.0 - ta;
            }
        }
        float body = max(min(f_half * 0.95, 34.0 * g_ppp), 1.0);
        float e = 1.0 - smoothstep(0.0, body, depth);
        c = c * (1.0 - g_inner_shadow * e * e * toward_light * op);
        c = mix(c, vec3(1.0), g_inner_glow * e * e * away * op);
        through *= 1.0 - g_inner_glow * e * e * away * op;
        float sd = -d;
        float edge = gauss(max(sd - 0.18 * g_ppp, 0.0) / max(0.40 * g_ppp, 0.7));
        if (edge > 0.01 && g_dark_edge > 0.0) {
            vec2 q = mix(p - n * f_half, g_origin, 0.8);
            vec3 body_c = vibrance(sample_wide(q, max(f_half * 0.85, 6.0 * g_ppp)), 10.0);
            float k = g_dark_edge * edge * op * (1.0 - 0.92 * smoothstep(0.1, 0.8, away));
            c = mix(c, body_c * 0.5, k);
            through *= 1.0 - k;
        }
        float band_w = max(min(g_inner_height * 0.55, f_half * 0.5), 2.0 * g_ppp);
        float band = 1.0 - smoothstep(0.0, band_w, depth);
        vec3 toward = mix(vec3(0.0), vec3(1.0), g_tint.z);
        c = mix(c, toward, band * band * mix(0.05, 0.0, g_tint.z) * op);
        float rw = max(g_rim_width, 0.9);
        float line = gauss((sd - rw * 0.55) / (rw * 0.68));
        float soft = exp(-max(sd, 0.0) / (rw * 3.2));
        float profile = 0.55 * line + 0.45 * soft * (1.0 - 0.5 * g_tint.z);
        float halo = exp(-depth / max(2.0 * g_ppp, 0.8)) * min(g_inner_glow * 2.4, 0.6) * smoothstep(0.0, 0.5, away);
        float dir = (1.0 - 0.9 * g_dark_edge) * pow(toward_light, 1.6) + pow(away, 1.2);
        float key = g_rim_base + (1.0 - g_rim_base) * min(dir, 1.0);
        vec3 rim_rgb = mix(vec3(1.0), min(vibrance(c, 1.4) * 1.5 + 0.15, vec3(1.0)), 0.25);
        float rim_a = clamp(g_rim * (key * profile + dir * halo), 0.0, 1.0) * op;
        c = mix(c, rim_rgb, rim_a);
        through *= 1.0 - rim_a;

        c = mix(c, vec3(1.0), g_brightness * op);
        through *= 1.0 - g_brightness * op;
        if (g_glow > 0.001) {
            vec2 q = (p - g_glow_pos) / max(g_glow_radius, 1.0);
            float w = g_glow * exp(-dot(q, q) * 1.6);
            c = mix(c, vec3(1.0), clamp(w * mix(0.42, 0.30, g_tint.z) + w * profile * 0.6, 0.0, 1.0) * op);
        }

        float fade = smoothstep(0.0, 0.25, op);
        float a = cov * fade;
        result = vec4(clamp(c, vec3(0.0), vec3(1.0)) * a, a * (1.0 - through)) + below * (1.0 - a);
        cover = vec4(a + below.a * (1.0 - a));
    }

    return result;
}

void main() {
    if (g_mode > 0.5) {
        float a = g_color.a * edge_aa(sd_squircle(at - g_center, g_half, g_radius, g_power).x);
        color = vec4(g_color.rgb * a, a);
        cover = vec4(a);
    } else {
        color = shade(at);
    }
}
