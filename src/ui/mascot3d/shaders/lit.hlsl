// The studio's light. Ported from GL_LIT; prepended after common.
// Direct3D's depth is 0 to 1 already and its textures start at the top, so a
// shadow lookup flips y and leaves z alone.

Texture2DArray uTile : register(t0);
Texture2D<float> uShadow : register(t1);
SamplerState sWrap : register(s0);
SamplerState sClamp : register(s1);
SamplerComparisonState sCmp : register(s2);

float3 lightAt(float3 P) { float4 q = mul(uLVP, float4(P, 1.)); q.xyz /= q.w; return float3(q.x * .5 + .5, .5 - q.y * .5, q.z); }
float lit(float3 s) { return uShadow.SampleCmpLevelZero(sCmp, s.xy, s.z); }
float spot(float3 P) { if (uWide > .5) return 1.; float3 l = normalize(P - uKeyP), a = normalize(float3(0., .02, .05) - uKeyP); return smoothstep(.945, .985, dot(l, a)); }
float shadow(float3 P, float3 N, float2 frag) {
  float3 s = lightAt(P + N * .025);
  if (uWide > .5) return .42 + .58 * lit(float3(s.xy, s.z - .002));
  s.z -= .0012; float r = 0., a = h31(float3(frag, 1.)) * 6.28;
  [unroll] for (int i = 0; i < 5; i++) { float t = a + float(i) * 2.4, d = sqrt((float(i) + .5) / 5.) * .0065; r += lit(float3(s.xy + float2(cos(t), sin(t)) * d, s.z)); }
  return r / 5.;
}
float box(float3 d, float3 c, float2 s, float r) { float3 u = normalize(cross(float3(0., 1., .01), c)), v = cross(c, u); float z = dot(d, c); float2 q = abs(float2(dot(d, u), dot(d, v)) / max(z, .05)); float2 e = smoothstep(s + r, s - r, q); return z > 0. ? e.x * e.y : 0.; }
// A made-up studio: three box lights, a soft sky and the floor's bounce.
float3 env(float3 d, float r) {
  float b = .03 + r * .55; float3 c = lerp(float3(.035, .030, .034), float3(.20, .19, .22), smoothstep(-.7, 1., d.y));
  c += uKeyC * .30 * box(d, normalize(float3(-.55, .75, .62)), float2(.42, .28), b) * (1. - r * .55) * 2.;
  c += uRimA * .55 * box(d, normalize(float3(1., .30, .12)), float2(.16, .62), b) * (1. - r * .5);
  c += uRimB * .55 * box(d, normalize(float3(-1., .12, -.20)), float2(.16, .62), b) * (1. - r * .5);
  return c + float3(.05, .045, .04) * smoothstep(.0, -.9, d.y);
}
float3 irr(float3 n) { return lerp(float3(.052, .044, .044), float3(.23, .215, .225), n.y * .5 + .5) + uKeyC * .045 * max(0., dot(n, normalize(float3(-.5, .6, .65)))); }
float ggx(float nh, float a) { float a2 = a * a, d = nh * nh * (a2 - 1.) + 1.; return a2 / (3.14159 * d * d); }
struct Mat { float3 a; float3 e; float rough, clear, sss, sheen, ao, thin; };
float3 light(float3 P, float3 N, float3 Nc, float3 V, Mat m, float2 frag) {
  float3 Lk = normalize(uKeyP - P); float at = spot(P), sh = shadow(P, N, frag), nv = max(dot(N, V), .04), al = m.rough * m.rough;
  float3 c = 0.; float3 F0 = .04; float occ = m.ao;
  // The key light, bleeding a little past the edge of the shade.
  float nl = dot(N, Lk), w = m.sss; float3 dif = saturate((nl + w * .6) / (1. + w * .6)); dif = lerp(dif, pow(dif, float3(.75, 1.05, 1.15)), w);
  float3 H = normalize(Lk + V); float nh = max(dot(N, H), 0.), vh = max(dot(V, H), 0.);
  float sp = ggx(nh, al) * .25 / max(.1, lerp(nv, 1., .5)); float3 F = F0 + (1. - F0) * pow(max(1. - vh, 0.), 5.);
  float shs = lerp(sh, 1., max(w * .22, uSmall * .45));
  c += uKeyC * at * (m.a * dif * shs + F * sp * max(nl, 0.) * sh);
  // Two rim lights.
  [unroll] for (int i = 0; i < 2; i++) {
    float3 L = normalize(i == 0 ? float3(1.6, .95, -.75) : float3(-1.7, .55, -1.0)), C = i == 0 ? uRimA : uRimB; float n2 = dot(N, L); float3 h = normalize(L + V);
    c += C * (m.a * clamp((n2 + w * .5) / (1. + w * .5), 0., 1.) + ggx(max(dot(N, h), 0.), al) * .12 * max(n2, 0.)) * lerp(.5, 1., occ);
    c += C * m.a * m.thin * pow(max(dot(V, -normalize(L + N * .35)), 0.), 2.) * 1.3; }
  float fr = pow(max(1. - nv, 0.), 5.); c += m.a * irr(N) * occ * (1.25 + 1.0 * uSmall);
  c += m.a * max(0., -N.y * .7 + .3) * lerp(occ, 1., uSmall * .7) * float3(.16, .13, .12) * (1. + 2.6 * uSmall);
  float3 fe = (F0 + (max((float3)(1. - m.rough), F0) - F0) * fr) * occ; if (m.clear < .5) c += env(reflect(-V, N), m.rough) * fe; else c += irr(reflect(-V, N)) * 1.6 * fe;
  c += m.sheen * (m.a * .6 + .10) * pow(max(1. - nv, 0.), 2.6) * (irr(N) * 2.2 + uKeyC * at * sh * .12);
  if (m.clear > 0.) {
    float n3 = max(dot(Nc, V), .04), f3 = .04 + .96 * pow(max(1. - n3, 0.), 5.); c *= 1. - f3 * m.clear * .6; c += m.clear * f3 * env(reflect(-V, Nc), .04) * 2.1 * lerp(.35, 1., occ);
    c += uKeyC * at * sh * m.clear * ggx(max(dot(Nc, H), 0.), .010) * .012 * max(dot(Nc, Lk), 0.); }
  return c + m.e;
}
float4 tri(float3 p, float3 n, float s, float layer, out float3 dn) {
  float3 w = pow(abs(n), 4.); w /= w.x + w.y + w.z;
  float4 a = uTile.Sample(sWrap, float3(p.zy * s, layer)), b = uTile.Sample(sWrap, float3(p.xz * s, layer)), c = uTile.Sample(sWrap, float3(p.xy * s, layer));
  float2 x = a.xy * 2. - 1., y = b.xy * 2. - 1., z = c.xy * 2. - 1.; dn = float3(0., x.y, x.x) * w.x + float3(y.x, 0., y.y) * w.y + float3(z.x, z.y, 0.) * w.z; return a * w.x + b * w.y + c * w.z; }
float3 lampGlow(float3 p, float3 a, float nv) { float d = length((p - float3(0., -.08, .05)) * float3(1., .95, 1.)); float i = 1.9 / (1. + pow(d / .62, 2.6)); float3 h = lerp(a, float3(1., .93, .78), (.42 - .36 * uFlush) * smoothstep(1.0, .2, d)); return h * i * (1. + .5 * uFlush) * lerp(.55, 1.12, pow(nv, .8)) * uGlow; }
