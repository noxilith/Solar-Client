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
    vec2 quad = vertexColor.rg * 255.0;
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
