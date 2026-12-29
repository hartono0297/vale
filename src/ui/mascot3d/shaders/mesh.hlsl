// Solid parts: the head, eyes, paws, arms and what they hold. Ported from
// VS_MESH and FS_MESH.

struct VsIn {
  float3 aP : POSITION;
  float3 aN : NORMAL;
  float4 aT : TAG;
  float aO : AO;
  float4 iS : SPOT; // arm, along, round, size (suckers only)
  uint id : SV_InstanceID;
};
struct Vary {
  float4 pos : SV_Position;
  float3 vP : P;
  float3 vN : N;
  float3 vW : W;
  float3 vL : L;
  float4 vT : T;
  float vO : O;
};

float4 armAt(int a, float s) {
  float x = saturate(s) * 13.; int i = int(min(floor(x), 12.)); float f = x - float(i);
  float4 p0 = uArm[a * 14 + max(i - 1, 0)], p1 = uArm[a * 14 + i], p2 = uArm[a * 14 + i + 1], p3 = uArm[a * 14 + min(i + 2, 13)];
  return .5 * ((2. * p1) + (-p0 + p2) * f + (2. * p0 - 5. * p1 + 4. * p2 - p3) * f * f + (-p0 + 3. * p1 - 3. * p2 + p3) * f * f * f); }
void armFrame(int a, float s, out float3 c, out float r, out float3 T, out float3 A, out float3 B) {
  float4 q = armAt(a, s); c = q.xyz; r = q.w; T = normalize(armAt(a, min(s + .02, 1.)).xyz - armAt(a, max(s - .02, 0.)).xyz);
  float3 o = uArm[a * 14 + 6].xyz - uArm[a * 14].xyz; float3 Q = normalize(float3(-o.z, 0., o.x)); A = normalize(Q - T * dot(Q, T)); B = cross(T, A); }

Vary place(VsIn i) {
  Vary v; float3 p = i.aP, n = i.aN, d = 0.; v.vT = i.aT; v.vO = i.aO; v.vL = i.aP; v.vP = i.aP; float4 W; float3 Nw;
  float3 c, T, A, B, o; float r;
  if (uMat == 5) {
    armFrame(int(i.id), p.x, c, r, T, A, B); float e = p.x > .93 ? sqrt(max(0., 1. - pow((p.x - .93) / .07, 2.))) : 1.; o = A * cos(p.y) + B * sin(p.y);
    Nw = normalize(o + T * (1. - e)); v.vP = float3(p.x, p.y, float(i.id)); v.vT = float4(o, p.x); v.vO = lerp(.55, 1., smoothstep(.0, .3, p.x)); W = float4(c + o * r * e, 1.);
  } else if (uMat == 6) {
    armFrame(int(i.iS.x), i.iS.y, c, r, T, A, B); o = A * cos(i.iS.z) + B * sin(i.iS.z); float3 u = cross(T, o);
    Nw = normalize(T * n.x + u * n.y + o * n.z); W = float4(c + o * r * .93 + (T * p.x + u * p.y + o * p.z * .8) * r * i.iS.w, 1.);
  } else if (uMat == 9 || uMat == 10) {
    tailFrame(p.x, p.y, c, r, T, o); float k = uMat == 10 ? 1. : (uFur > .5 ? .76 : .96);
    Nw = normalize(o + T * smoothstep(.95, 1., p.x)); v.vP = float3(p.x, p.y, 0.); v.vT = 0.; v.vO = lerp(.55, 1., smoothstep(.0, .16, p.x)); W = float4(c + o * r * k, 1.);
  } else if (uMat == 11) {
    tailFrame(uSuck.x + uSuck.y * float(i.id), uSuck.z, c, r, T, o); float3 u = cross(T, o);
    Nw = normalize(T * n.x + u * n.y + o * n.z); W = float4(c + o * r * .93 + (T * p.x + u * p.y + o * p.z * .8) * r * uSuck.w, 1.);
  } else {
    if (uMat == 1) p.y += sign(p.y) * uPill * smoothstep(0., .05, abs(p.y));
    if (uMat == 0) { deform(p, n, d, i.aT); W = mul(uHead, float4(p, 1.)); Nw = normalize(mul((float3x3)uHead, n)); }
    else {
      v.vP = p; W = mul(uHead, mul(uLocal, float4(p, 1.))); float3x3 m3 = (float3x3)uLocal, mt = transpose(m3);
      float3 sc = float3(dot(mt[0], mt[0]), dot(mt[1], mt[1]), dot(mt[2], mt[2])); Nw = normalize(mul((float3x3)uHead, mul(m3, n / sc))); }
  }
  if (uSolid > .5) W.xyz += Nw * uPill;
  v.vN = Nw; v.vW = W.xyz; if (uMirror > .5) W.y = 2. * uFloor - W.y; v.pos = mul(uVP, W);
  if (uSolid > .5) v.pos.z += uPill * .16 * v.pos.w; // a rim lies behind its shape, also in a fold
  return v;
}

Vary vs_mesh(VsIn i) { return place(i); }
float4 vs_mesh_depth(VsIn i) : SV_Position { return mul(uLVP, float4(place(i).vW, 1.)); }

float4 ps_mesh(Vary i) : SV_Target {
  if (uMirror > .5 && i.vW.y < uFloor + .002) discard;
  if (uSolid > .5) return float4(uTint, 1.) * uFade; // unlit: the rim, a bright eye line
  float3 vP = i.vP, vW = i.vW, vL = i.vL; float4 vT = i.vT; float vO = i.vO; float2 frag = i.pos.xy;
  float3 N = normalize(i.vN), V = normalize(uCam - vW), Nc = N; if (uMirror > .5) V = normalize(float3(uCam.x, 2. * uFloor - uCam.y, uCam.z) - vW); if (dot(N, V) < 0. && uMat == 7) N = -N;
  Mat m; m.a = uTint; m.e = 0.; m.rough = uMP.x; m.clear = uMP.y; m.sss = uMP.z; m.sheen = uMP.w; m.ao = vO; m.thin = 0.; float3 dn = 0.; float4 tx = .5; float nv = max(dot(N, V), 0.);
  [branch] if (uMat == 1) { // the eye: black glass, lit from inside
    float y = clamp(vP.y / (1. + uPill), -1., 1.); float rr = length(float2(vL.x, y));
    if (uSmall > .5) { float c0 = 1. - smoothstep(.30, .46, max(abs(vL.x + .34), abs(y - .60) * 1.7)); return float4(lerp(float3(.010, .008, .008) + uMP.xyz, float3(1.5, 1.45, 1.4), c0 * step(0., vL.z)), 1.) * uFade; }
    m.a = float3(.012, .010, .010); m.rough = .10; m.clear = 1.; m.sss = 0.;
    float ir = smoothstep(-.05, -.95, y) * smoothstep(1.02, .70, rr) * smoothstep(.0, .5, vL.z); m.e = uTint * ir * .42;
    float c1 = 1. - smoothstep(.26, .34, length(float2(vL.x + .30, (y - .46) * 1.25))), c2 = 1. - smoothstep(.10, .17, length(float2(vL.x - .34, (y + .40) * 1.3))); m.e += float3(1., .97, .92) * (c1 * 2.6 + c2 * 1.1) * step(0., vL.z);
    return float4(min(light(vW, N, N, V, m, frag), 9.), 1.) * uFade;
  }
  bool arm = uMat == 5 || uMat == 10, sucker = uMat == 6 || uMat == 11, skin = uMat == 0 || uMat == 9;
  [branch] if (skin || uMat == 3 || arm || sucker) {
    Coat c; c.emi = 0.;
    [branch] if (skin) c = coat(vP, vT);
    else if (uMat == 3) { c.a = lerp(uC[0].rgb, uTint, smoothstep(-.10, .02, vP.z)); c.emi = uLook == 0 ? uMP.w : 0.; }
    else if (arm) { float un = uMat == 10 ? 0. : smoothstep(.15, .75, sin(vP.y)); c.a = lerp(lerp(uC[0].rgb, uC[2].rgb, .12 * sin(vP.x * 34. + vP.z)), uC[1].rgb, un * .85 * (1. - .7 * uSmall)); c.a = lerp(c.a, float3(.46, .006, .026), uFlush * .9); }
    else { c.a = lerp(uC[1].rgb, float3(1., .93, .90), .35); c.a *= lerp(.55, 1., smoothstep(.0, .45, length(vL.xy))); c.emi = .10; }
    if (uFur > .5 && skin && uLook == 0) { float3 Lq = normalize(uKeyP - vW); return float4(c.a * lerp(.6, 1., vO) * (irr(N) * 1.25 + uKeyC * spot(vW) * clamp((dot(N, Lq) + .3) / 1.3, 0., 1.) * .62 + (uRimA + uRimB) * .10), 1.) * uFade; }
    bool wet = uKind == 2; m.a = c.a; float layer = wet ? 1. : 0., sc = wet ? 2.6 : 3.4;
    float3 q = arm || uMat == 9 ? vW : vP; tx = tri(q, N, sc, layer, dn); if (uMirror > .5) { tx = .5; dn = 0.; }
    if (uLook == 0) { m.rough = wet ? .34 : .88; m.clear = wet ? 1. : 0.; m.sss = wet ? .75 : .45; m.sheen = wet ? .25 : .9; }
    else { m.rough = .52; m.clear = .30; m.sss = .8; m.sheen = .35; }
    float k = uLook == 0 ? (wet ? .24 : .9) : .22; k *= 1. - .8 * uSmall; if (uMat == 3) k *= .4;
    float3 bump = mul((float3x3)uHead, dn) * k; N = normalize(N + bump); Nc = normalize(Nc + bump * .4);
    m.rough = clamp(m.rough + (tx.z - .5) * .38, .08, 1.); m.a *= lerp(1., .62 + .76 * tx.w, (uMat == 3 ? .18 : .7) * (1. - .7 * uSmall));
    if (uMat == 0) m.thin = max(vT.x, vT.y) * .7; if (uFur > .5) { m.a *= .62; m.ao *= .8; }
    if (uMat == 0 && uFur < .5) m.a *= lerp(1., .82, vT.z);
    m.e = c.a * c.emi * uGlow; m.e += float3(1., .03, .06) * uFlush * .10; if (uFlush > 0.) m.sss *= 1. - .6 * uFlush;
    if (uLook == 2) {
      float3 q2 = uMat == 9 ? float3(.74 + .10 * vP.x, -.08, .05) : uPart == 1 ? float3(.46 + .8 * length(vP + float3(0., .80, 0.)), -.08, .05) : uMat == 0 ? vP : uMat == 3 ? float3(vP.x * .3, -.35, .5) : uMat == 10 || uMat == 11 ? float3(.62 + .3 * vP.x, -.08, .05) : vW * float3(1., 1.1, 1.);
      m.e += lampGlow(q2, c.a * c.a * 1.05 + c.a * .12, nv) + c.a * c.emi * 1.4 * uGlow; m.a *= .55; }
  } else if (uMat == 7) { tx = tri(vP * 1.3, normalize(vP + .001), 3., 2., dn); N = normalize(N + mul((float3x3)uHead, dn) * .06); m.rough = clamp(m.rough + (tx.z - .5) * .2, .05, 1.); }
  else if (uMat == 8) { m.e = uTint * uMP.w; m.sheen = 0.; }
  if (uMirror > .5) { float3 Lq = normalize(uKeyP - vW); return float4(min(m.a * (irr(N) * 1.3 * m.ao + uKeyC * spot(vW) * max(dot(N, Lq), 0.) + uRimA * .35 * max(dot(N, normalize(float3(1.6, .95, -.75))), 0.)) + env(reflect(-V, N), .25) * .05 * m.clear + m.e, 9.), 1.) * uFade; }
  return float4(min(light(vW, N, Nc, V, m, frag), 9.), 1.) * uFade;
}
