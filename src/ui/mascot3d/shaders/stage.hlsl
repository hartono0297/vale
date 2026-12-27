// The Settings stage: the floor with its reflection, the light in the air and
// the dust in it. Ported from FS_FLOOR, FS_VOL and FS_DUST. A pixel's row
// counts down from the top here, up from the bottom on the page.

cbuffer Stage : register(b3) {
  float3 uBg;    float uFootR;
  float3 uLampC; float uContactY;
  float2 uRes;   float uPx; float uAsp;
};
Texture2D uRefl : register(t2);
Texture2DMS<float> uDepth : register(t3);

struct Floor { float4 pos : SV_Position; float3 vW : W; };
Floor vs_floor(uint id : SV_VertexID) { float2 q = float2(id & 1, id >> 1) * 2. - 1.; Floor v; v.vW = float3(q.x * 7., uFloor, q.y * 7. - 1.); v.pos = mul(uVP, float4(v.vW, 1.)); return v; }
float4 ps_floor(Floor i) : SV_Target {
  float3 vW = i.vW, V = normalize(uCam - vW), N = float3(0., 1., 0.); float4 t = uTile.Sample(sWrap, float3(vW.xz * .55, 2.)); float4 t2 = uTile.Sample(sWrap, float3(vW.xz * .16 + .3, 1.));
  N = normalize(N + float3(t.x - .5, 0., t.y - .5) * .05); float r = length(vW.xz * float2(1., 1.15)), at = spot(vW), sh = at > .001 ? shadow(vW, N, i.pos.xy) : 0.; if (length(vW.xz * float2(.8, 1.)) > 3.6) return float4(uBg * .8, 1.);
  float3 a = uBg * (.8 + .4 * t2.w); float foot = 1. - .72 * exp(-pow(max(r - uFootR * .72, 0.) / .16, 1.3));
  float3 c = uBg * .6 + a * uKeyC * at * sh * 1.25 * foot + a * irr(N) * foot * .5;
  c += uLampC * .55 * exp(-pow(r / .95, 1.6)) * lerp(.25, 1., foot);
  if (abs(vW.x) < 1.5 && vW.z > -.6) {
    float2 u = i.pos.xy / uRes; float fr = .13 + .87 * pow(1. - max(dot(N, V), 0.), 4.); float dist = max(u.y - uContactY, 0.); float rad = .0015 + dist * .05 * (.7 + .6 * t2.z); float4 s = 0.; u += float2(N.x, -N.z) * .12; float lod = clamp(log2(max(rad * uRes.y * .5, 1.)), 0., 5.);
    [unroll] for (int k = 0; k < 9; k++) { float g = float(k) * 2.4, q = sqrt((float(k) + .5) / 9.) * rad; s += uRefl.SampleLevel(sClamp, u + float2(cos(g), sin(g)) * q * float2(uRes.y / uRes.x, 1.), lod); } s /= 9.;
    c = lerp(c, c * .75 + s.rgb * 1.25, clamp(fr * 1.5, 0., 1.) * s.a * exp(-dist * 2.6)); }
  float fade = smoothstep(3.6, 1.3, length(vW.xz * float2(.8, 1.))); return float4(lerp(uBg * .8, c, fade), 1.);
}

struct Full { float4 pos : SV_Position; float2 vU : U; };
float4 ps_vol(Full i) : SV_Target {
  float w, h, n; uDepth.GetDimensions(w, h, n); float z = uDepth.Load(int2(i.vU * float2(w, h)), 0); float4 q = mul(uIVP, float4(i.vU.x * 2. - 1., 1. - i.vU.y * 2., z, 1.)); float3 P = q.xyz / q.w, d = P - uCam; float L = length(d); d /= L; L = min(L, 8.6);
  float a = 3.6, st = (L - a) / 16., j = h31(float3(i.pos.xy, 5.)); float3 s = 0.; if (st > 0.) for (int k = 0; k < 16; k++) {
    float3 x = uCam + d * (a + (float(k) + j) * st); float on = spot(x); if (on <= 0.) continue; float v = lit(lightAt(x));
    float den = .55 + .9 * vn(x * float3(1.6, 1.1, 1.6) + float3(uTime * .05, -uTime * .03, 0.)); float3 l = normalize(uKeyP - x); float g = .45, cs = dot(l, -d), ph = (1. - g * g) / pow(1. + g * g - 2. * g * cs, 1.5); s += uKeyC * on * v * den * ph * st; }
  return float4(s * .028, 1.);
}

float h11(float n) { return frac(sin(n) * 43758.5453); }
struct Dust { float4 pos : SV_Position; float2 vQ : Q; float vA : A; };
Dust vs_dust(uint id : SV_VertexID, uint inst : SV_InstanceID) {
  float i = float(inst); float2 q = float2(id & 1, id >> 1) * 2. - 1.; float t = uTime * (.018 + .03 * h11(i * 3.1)); float3 c = float3(h11(i) * 2.6 - 1.3, frac(h11(i * 1.7) - t) * 2.4 - .6, h11(i * 2.3) * 2. - .7); c.x += sin(uTime * .35 + i) * .07;
  Dust v; float3 l = normalize(c - uKeyP); v.vA = smoothstep(.95, .985, dot(l, normalize(float3(0., .02, .05) - uKeyP))) * (.35 + .65 * h11(i * 5.)); v.vQ = q; v.pos = mul(uVP, float4(c, 1.)); v.pos.xy += q * float2(uPx * uAsp, uPx) * (.6 + h11(i * 7.)) * v.pos.w; return v;
}
float4 ps_dust(Dust i) : SV_Target { float a = smoothstep(1., .1, length(i.vQ)); return float4(uKeyC * a * i.vA * .16, 0.); }
