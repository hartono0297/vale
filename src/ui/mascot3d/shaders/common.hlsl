// Shared by every shader that sees the mascot: its placement, its coat and
// what the ears do. Ported from GL_COMMON in docs/design/maskot-3d.html.
// Prepended to mesh, blade and stage before compiling.

cbuffer Figure : register(b0) {
  float4x4 uVP;
  float4x4 uLVP;
  float4x4 uIVP;
  float4 uC[6];
  float4 uEar;
  float3 uCam;  float uFloor;
  float3 uKeyP; float uTime;
  float3 uKeyC; float uFlush;
  float3 uRimA; float uSmall;
  float3 uRimB; float uGlow;
  int uKind;    // 0 cat, 1 falk, 2 octopus, 3 corgi
  int uLook;    // 0 fur, 2 lamp
  int uPat;
  float uWide;  // 1 lights the whole width of a story
  float uMirror;
  float uTailL;
  float2 uPad0;
};

cbuffer Part : register(b1) {
  float4x4 uHead;
  float4x4 uLocal;
  float4 uMP;   // roughness, clear coat, light through, sheen
  float3 uTint; float uPill;
  int uMat;     // 0 head, 1 eye, 3 paw, 5 six arms, 6 their suckers, 7 hard part, 8 screen, 9 tail, 10 long arm, 11 its suckers
  int uPart;    // 0 head, 1 body, 2 tail
  float uFade;
  float uFur;
  float uProf;  // 0 hair, 1 feather, 2 crest
  float uLenK;
  float uWidK;
  float uSolid;
  float4 uEyeG;
  float uEyeCut;
  float3 uPad1;
  float4 uSuck; // first, step (both 0 to 1 along), angle, size
};

cbuffer Path : register(b2) {
  float4 uArm[112];
};

float modp(float a, float b) { return a - b * floor(a / b); }
float h31(float3 p) { p = frac(p * float3(.1031, .1030, .0973)); p += dot(p, p.yxz + 33.33); return frac((p.x + p.y) * p.z); }
float3 h33(float3 p) { p = frac(p * float3(.1031, .1030, .0973)); p += dot(p, p.yxz + 33.33); return frac((p.xxy + p.yxx) * p.zyx); }
float vn(float3 p) {
  float3 i = floor(p), f = frac(p); f = f * f * (3. - 2. * f);
  return lerp(lerp(lerp(h31(i), h31(i + float3(1, 0, 0)), f.x), lerp(h31(i + float3(0, 1, 0)), h31(i + float3(1, 1, 0)), f.x), f.y),
              lerp(lerp(h31(i + float3(0, 0, 1)), h31(i + float3(1, 0, 1)), f.x), lerp(h31(i + float3(0, 1, 1)), h31(i + float3(1, 1, 1)), f.x), f.y), f.z);
}

// Turned by b about x, then by a about z.
float3 turn(float3 v, float a, float b) {
  float sa, ca, sb, cb; sincos(a, sa, ca); sincos(b, sb, cb);
  v = float3(v.x, cb * v.y - sb * v.z, sb * v.y + cb * v.z);
  return float3(ca * v.x - sa * v.y, sa * v.x + ca * v.y, v.z);
}

// Ears turn at their root, the crest lies back.
void deform(inout float3 p, inout float3 n, inout float3 d, float4 w) {
  if (uPart > 0) return;
  if (uKind == 1) {
    if (w.x > .5) { float3 pv = float3(0., .40, -.02); p = pv + turn(p - pv, uEar.x, uEar.w); n = turn(n, uEar.x, uEar.w); d = turn(d, uEar.x, uEar.w) * uEar.z; }
    return;
  }
  float s = w.x > 0. ? 1. : -1., k = max(w.x, w.y); if (k <= 0. || uKind == 2) return;
  float3 pv = float3(-s * .44, .24, 0.); float a = s * (w.x > 0. ? uEar.x : uEar.y) * k, b = uEar.w * k;
  p.y += (p.y - pv.y) * (uEar.z - 1.) * k; p = pv + turn(p - pv, a, b); n = turn(n, a, b); d = turn(d, a, b);
}

struct Coat { float3 a; float emi; };
float ring(float d, float r, float e) { return 1. - smoothstep(r - e, r + e, d); }

// The coat's colours and marks, read from where a point sits on the mascot.
Coat coat(float3 p, float4 t) {
  Coat c; c.a = uC[0].rgb; c.emi = 0.; float ax = abs(p.x), front = smoothstep(-.05, .18, p.z), nz = (vn(p * 9.) - .5);
  if (uPart == 2) { // tail: stripes and a dark tip, measured from the tip in dip
    float d = (1. - p.x) * uTailL, m = abs(modp(d - 3.3, 4.4) - 2.2); c.a = lerp(c.a, uC[2].rgb, .8 * max(ring(m, .9, .28) * step(3.6, d) * step(4.8, uTailL - d), ring(d, 3.4, .35))); return c; }
  if (uPart == 1) {
    float s = ring(abs(frac((p.y + ax * .35) * 4.4) - .5), .15 * smoothstep(.22, .40, ax), .05) * smoothstep(-1.36, -1.24, p.y) * (uPat == 0 ? 1. : 0.); c.a = lerp(c.a, uC[2].rgb, s * .7);
    if (uPat == 1) { // Calico: orange up on the left flank, dark low on the right haunch
      c.a = lerp(c.a, uC[2].rgb, ring(length(p.xy - float2(-.375, -.8125)) + nz * .05, .28, .025)); c.a = lerp(c.a, uC[4].rgb, ring(length(p.xy - float2(.4375, -1.3125)) + nz * .05, .28, .025)); }
    float b = ring(length((p - float3(0., -.66, .24)) * float3(1.45, 1., 1.)) + nz * .05, .30, .05); b = max(b, ring(p.y + nz * .05, -1.315, .025) * smoothstep(.05, .20, p.z)); c.a = lerp(c.a, uC[1].rgb, b * (uPat == 3 ? .35 : 1.)); return c; }
  if (uKind == 0) {
    if (uPat == 1) {
      float o = max(ring(length(p.xy - float2(-.47, .36)) + nz * .05, .43, .025), t.x), k = max(ring(length(p.xy - float2(.60, -.34)) + nz * .05, .34, .025), t.y);
      c.a = lerp(c.a, uC[2].rgb, o * step(p.x, .2)); c.a = lerp(c.a, uC[4].rgb, k * step(.05, p.x));
    } else if (uPat == 0) {
      float s = ring(ax + nz * .02, .034 * smoothstep(.62, .34, p.y) + .004, .012) * smoothstep(.16, .24, p.y);
      float x1 = ax - .145 - (p.y - .2) * .10; s = max(s, ring(abs(x1) + nz * .02, .030 * smoothstep(.60, .30, p.y), .012) * smoothstep(.20, .27, p.y));
      float q = abs(frac((p.y + .03 + ax * .16) * 6.2) - .5); s = max(s, ring(q, .17 * smoothstep(.52, .70, ax), .05) * smoothstep(-.34, -.26, p.y) * smoothstep(.17, .10, p.y));
      c.a = lerp(c.a, uC[2].rgb, s * .75 * (1. - max(t.x, t.y)));
      c.a = lerp(c.a, uC[2].rgb, .35 * smoothstep(.62, .86, p.y));
    }
    c.a = lerp(c.a, uC[1].rgb, ring(length((p - float3(0., -.24, .56)) * float3(.92, 1.2, 1.)) + nz * .05, .235, .05) * (uPat == 3 ? .35 : 1.));
    c.a = lerp(c.a, uC[3].rgb, t.z);
  } else if (uKind == 3) {
    if (uPat == 4) { float m = max(ring(length((p.xy - float2(-.55, .20)) * float2(1., 1.35)) + nz * .10, .22, .02), max(ring(length(p.xy - float2(.54, .06)) + nz * .08, .12, .02), t.y)); m = max(m, smoothstep(.66, .70, vn(p * 5. + 3.)) * .6); c.a = lerp(c.a, uC[2].rgb, m); }
    c.a = lerp(c.a, uC[4].rgb, .75 * ring(length((p.xy - float2(sign(p.x) * .565, -.26)) * float2(1., 1.5)), .11, .05) * front);
    float w = lerp(.24, .072, smoothstep(-.14, .24, p.y)) + .02 * smoothstep(.36, .5, p.y);
    float b = ring(ax + nz * .03, w, .02) * front; b = max(b, ring(length((p.xy - float2(sign(p.x) * .225, -.43)) * float2(1., 1.05)) + nz * .04, .265, .025) * front);
    b = max(b, smoothstep(-.40, -.48, p.y + nz * .04));
    c.a = lerp(c.a, uC[1].rgb, b * (1. - max(t.x, t.y))); c.a = lerp(c.a, uC[3].rgb, t.z); c.a *= 1. - .16 * t.w;
  } else if (uKind == 1) {
    float m = ring(length((p.xy - float2(0., .10)) * float2(1., 1.18)) + nz * .07, .56, .20) * smoothstep(-.20, .30, p.z); c.a = lerp(c.a, uC[1].rgb, max(m, t.x));
    float k = ring(length(p - float3(sign(p.x) * .47, -.135, .40)) + nz * .02, .150, .018); c.a = lerp(c.a, uC[2].rgb, k * uC[5].x); c.emi = k * .34 * uC[5].x;
  }
#ifndef BLADE
  else {
    c.a = lerp(uC[0].rgb, uC[1].rgb, .75 * smoothstep(.02, -.34, p.y) * (1. - .75 * uSmall)); c.a = lerp(c.a, uC[2].rgb, .35 * smoothstep(.45, 1.0, p.y));
    float3 g = floor(p * 5.2 - .5), f = p * 5.2 - g; float d = 9., id = 0.;
    for (int n = 0; n < 8; n++) { float3 o = float3(n & 1, (n >> 1) & 1, n >> 2), h = h33(g + o); float l = length(o + h - f) / (.35 + .65 * h.y); if (l < d) { d = l; id = h.x; } }
    float s = (1. - smoothstep(.34, .42, d)) * smoothstep(.12, .42, p.y + p.z * -.25) * step(.35, id); c.a = lerp(c.a, uC[2].rgb, s * .8); c.emi = s * step(.72, id) * .55;
    c.a = lerp(c.a, float3(.46, .006, .026), uFlush * .94);
  }
#endif
  return c;
}

// A limb along the 112 points of uArm (xyz, radius).
float4 tailAt(float s) { float x = saturate(s) * 111.; int i = int(min(floor(x), 110.)); return lerp(uArm[i], uArm[i + 1], x - float(i)); }
void tailFrame(float s, float a, out float3 c, out float r, out float3 T, out float3 o) {
  float4 q = tailAt(s); c = q.xyz; T = normalize(tailAt(s + .012).xyz - tailAt(s - .012).xyz); float3 A = normalize(float3(0., 0., 1.) - T * T.z); o = A * cos(a) + cross(T, A) * sin(a);
  float e = s > .965 ? sqrt(max(0., 1. - pow((s - .965) / .035, 2.))) : 1.; r = q.w * e; }
