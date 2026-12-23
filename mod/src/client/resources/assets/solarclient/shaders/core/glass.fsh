#version 330
#extension GL_ARB_separate_shader_objects : require

layout(std140) uniform DynamicTransforms {
    mat4 ModelViewMat;
    mat4 TextureMat;
    vec4 ColorModulator;
    vec3 ModelOffset;
};

uniform sampler2D Sampler0;

layout(location = 0) in vec2 texCoord0;
layout(location = 1) in vec4 vertexColor;

layout(location = 0) out vec4 fragColor;

// Solar Client "liquid glass" button. The quad is the button plus PAD units on every side; the vertex
// colour carries: r,g = quad size in GUI units, b = state (0 normal, 128 hover, 255 disabled), a = opacity.
const float PAD = 3.0;

float sdRoundBox(vec2 p, vec2 half_size, float r) {
    vec2 q = abs(p) - half_size + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

void main() {
    int m = int(vertexColor.b * 255.0 + 0.5);
    bool solid = m >= 10 && m < 128;
    vec2 quad = vertexColor.rg * 255.0 * (m == 10 ? 2.0 : 1.0);
    vec2 size = quad - 2.0 * PAD;
    float st = vertexColor.b;
    float hover = (st > 0.25 && st < 0.75) ? 1.0 : 0.0;
    float disabled = st >= 0.75 ? 1.0 : 0.0;
    float opacity = vertexColor.a;

    vec2 p = (texCoord0 - 0.5) * quad;
    float r = 2.5;
    float d = sdRoundBox(p, size * 0.5, r);
    float px = max(fwidth(d), 1e-4);
    float shape = 1.0 - smoothstep(-px, px, d);
    if (shape <= 0.001) {
        discard;
    }

    float inside = max(-d, 0.0);
    if (solid) {
        vec3 top = vec3(0.07); vec3 bot = vec3(0.07); vec3 bc = vec3(0.17, 0.19, 0.23);
        float fa = 0.8; float ba = 1.0; float rr = 3.0;
        if (m == 10) { top = bot = vec3(0.063, 0.071, 0.094); fa = 0.80; rr = 7.0; }
        else if (m == 20) { top = vec3(0.14, 0.15, 0.18); bot = vec3(0.085, 0.094, 0.12); fa = 0.55; bc = vec3(0.18, 0.2, 0.24); rr = 4.0; }
        else if (m == 30 || m == 31) { top = bot = vec3(0.18, 0.65, 0.39); bc = vec3(0.30, 0.77, 0.52); fa = 1.0; rr = 2.5; if (m == 31) { top = bot = vec3(0.23, 0.72, 0.45); } }
        else if (m == 40 || m == 41) { top = bot = vec3(0.79, 0.21, 0.31); bc = vec3(0.88, 0.34, 0.43); fa = 1.0; rr = 2.5; if (m == 41) { top = bot = vec3(0.86, 0.27, 0.37); } }
        else if (m == 50 || m == 51) { top = bot = vec3(0.23, 0.51, 0.96); bc = vec3(0.42, 0.64, 1.0); fa = 1.0; rr = 3.0; if (m == 51) { top = bot = vec3(0.36, 0.59, 0.97); } }
        else if (m == 60 || m == 61) { top = bot = vec3(0.17, 0.18, 0.22); bc = vec3(0.17, 0.18, 0.22); fa = 1.0; rr = 2.5; if (m == 61) { top = bot = vec3(0.23, 0.24, 0.29); bc = top; } }
        else if (m == 70 || m == 71) { top = bot = vec3(0.17, 0.21, 0.31); bc = vec3(0.29, 0.35, 0.50); fa = 1.0; rr = 3.0; if (m == 71) { top = bot = vec3(0.23, 0.28, 0.40); } }
        else if (m == 90) { top = bot = vec3(0.12, 0.125, 0.14); bc = top; fa = 0.78; ba = 0.78; rr = 3.0; }
        else if (m == 80) { top = bot = vec3(0.09, 0.10, 0.13); bc = vec3(0.17, 0.19, 0.23); fa = 1.0; rr = 3.0; }
        else if (m == 81) { top = bot = vec3(0.09, 0.10, 0.13); bc = vec3(1.0, 0.67, 0.18); fa = 1.0; rr = 3.0; }
        float ds = sdRoundBox(p, size * 0.5, rr);
        float sh = 1.0 - smoothstep(-px, px, ds);
        if (sh <= 0.001) {
            discard;
        }
        float ins = max(-ds, 0.0);
        float bd = 1.0 - smoothstep(0.55, 0.55 + 2.0 * px + 0.3, ins);
        vec3 fc = mix(top, bot, texCoord0.y);
        float al = mix(fa, ba, bd);
        fragColor = vec4(mix(fc, bc, bd), al * sh * opacity) * ColorModulator;
        return;
    }
    // flat dark translucent panel with a thin light border
    vec3 fill = mix(vec3(0.04, 0.06, 0.09), vec3(0.12, 0.16, 0.20), hover);
    float fill_a = mix(0.74, 0.84, hover);
    float border = 1.0 - smoothstep(0.55, 0.55 + 2.0 * px + 0.3, inside);
    vec3 border_col = mix(vec3(0.62, 0.80, 0.86), vec3(0.85, 0.95, 1.0), hover);
    float border_a = mix(0.32, 0.65, hover);

    float a = mix(fill_a, border_a, border);
    vec3 rgb = mix(fill, border_col, border);
    float k = 1.0 - disabled * 0.5;
    fragColor = vec4(rgb, a * shape * k * opacity) * ColorModulator;
}
