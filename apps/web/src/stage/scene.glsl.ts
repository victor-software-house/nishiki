export const LIGHTS = 12;

export const VERTEX = `#version 300 es
in vec2 at; void main() { gl_Position = vec4(at, 0., 1.); }`;

/**
 * The place, the fire that lights it and the glass that stands in it.
 *
 * Each place is one photograph at two hours. The day picture is also what the rock really looks like,
 * so firelight is the day picture lit from where the sparks are. All positions are in CSS pixels.
 */
export const FRAGMENT = `#version 300 es
precision highp float;
uniform sampler2D nightA, dayA, nightB, dayB;
uniform vec4 mapA, mapB;
uniform vec3 rockA, rockB;
uniform vec2 view;
uniform float px, blend, hour, inner, time, lod, round_, tint;
uniform vec4 pane;
uniform vec3 ground, fire;
uniform vec4 light[${LIGHTS}];
out vec4 colour;

const vec3 LUM = vec3(.299, .587, .114);
float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}
/** How far the day has come at a height on the page: the sky first, the ground last. */
float turned;
float dawn(vec2 p) { return smoothstep(0., 1., clamp(turned * 1.4 - .4 * p.y / view.y, 0., 1.)); }
vec3 rich(vec3 c, float k) { return max(vec3(0.), mix(vec3(dot(c, LUM)), c, k)); }
vec3 dusk(vec3 c) { return rich(c * c * .42 + c * .6, 1.18); }
/** Morning: warm where the light falls, cool in the shade. */
vec3 morning(vec3 c) {
  float l = dot(c, LUM);
  return rich(c, 1.4) * mix(vec3(.94, .98, 1.06), vec3(1.035, 1., .955), smoothstep(.35, .85, l));
}

vec3 place(vec2 p, float l) {
  float h = dawn(p);
  vec2 a = p * mapA.xy + mapA.zw;
  vec3 c = mix(dusk(textureLod(nightA, a, l).rgb), morning(textureLod(dayA, a, l).rgb), h);
  if (blend > 0.) {
    vec2 b = p * mapB.xy + mapB.zw;
    c = mix(c, mix(dusk(textureLod(nightB, b, l).rgb), morning(textureLod(dayB, b, l).rgb), h), blend);
  }
  // The sun stands low in the mist, between the heading and the glass.
  vec2 s = (p - view * vec2(.34, .2)) / view.y;
  return c + h * vec3(.16, .085, .0) * exp(-dot(s, s) * 3.2);
}
vec3 rock(vec2 p, float l) {
  vec3 c = textureLod(dayA, p * mapA.xy + mapA.zw, l).rgb;
  return blend > 0. ? mix(c, textureLod(dayB, p * mapB.xy + mapB.zw, l).rgb, blend) : c;
}
vec3 frosted(vec2 p, float r, float l) {
  vec3 sum = vec3(0.);
  for (int i = 0; i < 12; i++) {
    float t = (float(i) + .5) / 12.;
    float a = float(i) * 2.39996;
    sum += place(p + vec2(cos(a), sin(a)) * sqrt(t) * r, l);
  }
  return sum / 12.;
}
float box(vec2 p, vec4 b, float r) {
  vec2 q = abs(p - b.xy - b.zw * .5) - b.zw * .5 + r;
  return min(max(q.x, q.y), 0.) + length(max(q, 0.)) - r;
}

void main() {
  vec2 p = vec2(gl_FragCoord.x, view.y * px - gl_FragCoord.y) / px;
  float d = box(p, pane, round_);
  // The glass turns first: it holds what the visitor just changed.
  turned = d < 0. ? inner : hour;
  float day = dawn(p);
  vec3 c;
  if (d < 0.) {
    vec2 e = vec2(.5, 0.);
    vec2 n = normalize(
      vec2(
        box(p + e, pane, round_) - box(p - e, pane, round_),
        box(p + e.yx, pane, round_) - box(p - e.yx, pane, round_)
      ) + 1e-5
    );
    // The rim is a rounded edge: it bends what stands behind it, and stays clear where the face is frosted.
    float rim = smoothstep(-9., 0., d);
    vec2 bent = p + n * 30. * rim * rim;
    c = mix(frosted(bent, 24., lod + 3.), place(bent, lod + 1.2), rim * rim * .6);
    c = mix(c, ground, tint * (1. - .45 * rim * rim));
    float edge = smoothstep(-1.4, -.5, d);
    float lit = .3 + .7 * max(0., dot(n, normalize(vec2(-.55, -1.))));
    c += edge * lit * mix(.17, .55, day);
    float glint = 0.;
    for (int i = 0; i < ${LIGHTS}; i++) {
      vec2 v = light[i].xy - p;
      float r = light[i].w * .42;
      glint += light[i].z * exp(-dot(v, v) / (r * r));
    }
    c += fire * glint * (edge * 1.2 + rim * rim * .16) * (1. - .5 * day);
  } else {
    c = place(p, lod);
    float mass = dot(rock(p, 5.), LUM);
    vec3 bounds = mix(rockA, rockB, blend);
    float solid = 1. - smoothstep(bounds.x, bounds.y, mass);
    float drift = noise(p / 340. + vec2(time * .035, 0.)) * .65 + noise(p / 130. - vec2(time * .05, time * .012)) * .35 - .5;
    c *= 1. + drift * mix(.2, .06, day) * (1. - .7 * solid);
    if (solid > .01) {
      vec3 skin = rock(p, lod);
      float s = 1.6;
      vec2 g = vec2(
        dot(rock(p + vec2(s, 0.), lod + .5) - rock(p - vec2(s, 0.), lod + .5), LUM),
        dot(rock(p + vec2(0., s), lod + .5) - rock(p - vec2(0., s), lod + .5), LUM)
      );
      vec3 n = normalize(vec3(-g * 7., 1.));
      float glow = 0., wet = 0.;
      for (int i = 0; i < ${LIGHTS}; i++) {
        if (light[i].z < .004) continue;
        vec3 v = vec3(light[i].xy - p, light[i].w * .5);
        float r2 = dot(v.xy, v.xy) / (light[i].w * light[i].w);
        float a = light[i].z * pow(1. + r2, -1.7);
        vec3 l = normalize(v);
        glow += a * max(0., dot(n, l));
        wet += a * pow(max(0., dot(n, normalize(l + vec3(0., 0., 1.)))), 26.) * smoothstep(.0, .12, length(g));
      }
      vec3 thrown = skin * skin * glow * 2.6 * bounds.z + wet * .22;
      // It never burns out to one flat patch: the stone stays readable where the light is strongest.
      c += solid * fire * 1.25 * thrown / (1. + thrown * 1.1) * mix(1., .3, day);
    }
    // The pane stands on the ground, so it throws one soft shadow down and to the right.
    float shade = box(p - vec2(6., 34.), pane, round_);
    c *= 1. - mix(.3, .15, day) * (1. - smoothstep(-30., 96., shade));
  }
  c += (hash(gl_FragCoord.xy + fract(time)) - .5) / 140.;
  colour = vec4(c, 1.);
}`;
