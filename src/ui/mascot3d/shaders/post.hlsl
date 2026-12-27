// What happens to the finished picture: bloom, colour grading, output. Ported
// from FS_DOWN, FS_UP and FS_FINAL. Stands alone, without common.

cbuffer Post : register(b0) {
  float2 uPx; float uFirst; float uBloomK;
  float2 uOut; float uVolK; float uAlpha;
  int uSS; float3 uPad;
};
Texture2D uSrc : register(t0);
Texture2D uBloom : register(t1);
Texture2D uVol : register(t2);
SamplerState sClamp : register(s1);

struct Full { float4 pos : SV_Position; float2 vU : U; };
Full vs_full(uint id : SV_VertexID) { float2 p = float2((id << 1) & 2, id & 2); Full v; v.vU = p; v.pos = float4(p.x * 2. - 1., 1. - p.y * 2., 0., 1.); return v; }

float4 g(float2 u) { float4 c = uSrc.Sample(sClamp, u); if (uFirst > .5) { float l = max(c.r, max(c.g, c.b)); c.rgb *= smoothstep(1.05, 2.4, l); c.rgb /= 1. + l * .12; } return c; }
float4 ps_down(Full i) : SV_Target {
  float2 u = i.vU; float4 c = g(u) * .25; c += (g(u + uPx) + g(u - uPx) + g(u + float2(1., -1.) * uPx) + g(u + float2(-1., 1.) * uPx)) * .125;
  c += (g(u + float2(2., 0.) * uPx) + g(u - float2(2., 0.) * uPx) + g(u + float2(0., 2.) * uPx) + g(u - float2(0., 2.) * uPx)) * .0625; return c; }
float4 ps_up(Full i) : SV_Target {
  float4 c = uSrc.Sample(sClamp, i.vU) * .25;
  [unroll] for (int k = 0; k < 4; k++) { float a = float(k) * 1.5708; float2 d = float2(cos(a), sin(a)); c += uSrc.Sample(sClamp, i.vU + d * uPx) * .125; c += uSrc.Sample(sClamp, i.vU + (d + float2(-d.y, d.x)) * uPx) * .0625; } return c; }

float3 aces(float3 x) { return clamp((x * (2.51 * x + .03)) / (x * (2.43 * x + .59) + .14), 0., 1.); }
float3 look(float3 c) {
  c *= 1.12; float3 x = c * .82; float y = dot(x, float3(.2126, .7152, .0722)); float3 t = lerp(aces(x), clamp(x * (aces((float3)y).x / max(y, 1e-4)), 0., 1.), .55); float l = dot(t, float3(.2126, .7152, .0722));
  t = lerp((float3)l, t, 1.08); t = pow(max(t, 0.), 1. / 2.2); l = dot(t, float3(.3, .59, .11)); t += lerp(float3(-.012, -.002, .022), float3(.020, .006, -.018), smoothstep(.1, .8, l)); t = lerp(t, t * t * (3. - 2. * t), .22); return clamp(t, 0., 1.); }
float4 ps_final(Full i) : SV_Target {
  int2 o = int2(i.pos.xy); float4 r = 0.; float3 b = uBloom.SampleLevel(sClamp, i.vU, 0.).rgb * uBloomK, v = 0.; float2 px = 1. / uOut;
  if (uVolK > 0.) { [unroll] for (int k = 0; k < 4; k++) v += uVol.SampleLevel(sClamp, i.vU + (float2(k & 1, k >> 1) * 2. - 1.) * px * 1.6, 0.).rgb * .25; v *= uVolK; }
  float3 h = look(b) * smoothstep(.0, .06, max(b.r, max(b.g, b.b)));
  [loop] for (int y = 0; y < uSS; y++) [loop] for (int x = 0; x < uSS; x++) {
    float4 s = uSrc.Load(int3(o * uSS + int2(x, y), 0));
    if (uAlpha > .5) { float3 c = s.a > .001 ? s.rgb / s.a : 0.; r += float4(look(c + b) * s.a + h * (1. - s.a), s.a + (1. - s.a) * max(h.r, max(h.g, h.b))); } else r += float4(look(s.rgb + b + v), 1.); }
  r /= float(uSS * uSS); if (uAlpha < .5) { float2 q = i.vU - .5; r.rgb *= 1. - dot(q, q) * .9; r.rgb += (frac(sin(dot(i.pos.xy, float2(12.9898, 78.233))) * 43758.5) - .5) / 255.; } return r;
}
