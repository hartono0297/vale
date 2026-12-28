// Fur, feathers and whiskers: one strip per instance. Ported from VS_BLADE and
// FS_BLADE. Compiled with BLADE defined, so the coat leaves the octopus out.

struct VsIn {
  float2 aV : CORNER;
  float3 iP : SPOT;
  float3 iN : NORMAL;
  float3 iD : ALONG;
  float4 iT : TAG;
  float4 iA : SIZE; // length, width, random, openness
};
struct Vary {
  float4 pos : SV_Position;
  float3 vR : R;
  float3 vN : N;
  float3 vW : W;
  float3 vG : G;
  float3 vC : C;
  float4 vT : T;
  float4 vS : S;
  float2 vK : K;
};

Vary place(VsIn i) {
  float3 p = i.iP, n = i.iN, d = i.iD; deform(p, n, d, i.iT); float s = i.aV.x, len = i.iA.x * uLenK, r = i.iA.z; float3x3 H = (float3x3)uHead; n = normalize(mul(H, n)); d = mul(H, d); float3 R = mul(uHead, float4(p, 1.)).xyz;
  if (uPart == 2) { float3 c, o; float rr; tailFrame(i.iP.x, i.iP.y, c, rr, d, o); R = c + o * rr * .72; n = o; len *= rr / .12; }
  // A story feather is round at its end: its last four steps go round it.
  float e = 1. - clamp(i.iA.y * uWidK * .55 / len, .05, .5), k = s * 7., cap = 0.; if (uProf > 2.5) { cap = k > 3. ? sin((k - 3.) * .3927) : 0.; s = k > 3. ? lerp(e, 1., cap) : e * k / 3.; }
  float sway = sin(uTime * 1.7 + i.iP.x * 5. + i.iP.y * 3. + r * 2.) * .05 * s * s; float3 sd = normalize(cross(n, d) + 1e-4), P, T;
  float a = uProf < .5 ? .85 : (uProf < 1.5 || uProf > 2.5 ? .24 : .30), b = uProf < .5 ? .42 : .16;
  P = R + len * (n * (a * s - b * s * s) + d * (uProf > 2.5 ? s : s * (.45 + .55 * s)) + sd * (sway + (r - .5) * .25 * s * (uProf < .5 ? 1. : .2)));
  T = normalize(n * (a - 2. * b * s) + d * (uProf > 2.5 ? 1. : .45 + 1.1 * s));
  float w = i.iA.y * uWidK; if (uProf < 1.5 && uEyeCut > 0. && i.iP.z > 0.) { float2 e = float2(min(abs(i.iP.x - uEyeG.x + uEyeG.z), abs(i.iP.x + uEyeG.x + uEyeG.z)), i.iP.y - uEyeG.y) / float2(uEyeG.w, uEyeG.w * uEyeCut); w *= smoothstep(1.0, 1.25, length(e)); }
  float3 V = normalize(uCam - P); Vary v;
  if (uProf < .5) { w *= pow(max(1. - s, 0.), .75) * .5 + .02 * (1. - s); float3 q = normalize(cross(T, V) + 1e-4); P += q * i.aV.y * w; v.vN = normalize(lerp(n, normalize(cross(q, T)), .28)); }
  else if (uProf > 2.5) { w *= .5 * (cap > 0. ? sqrt(max(1. - cap * cap, 0.)) : lerp(.55, 1., smoothstep(0., 1., s / e))); P += sd * i.aV.y * w - n * abs(i.aV.y) * w * .14; v.vN = normalize(n + sd * i.aV.y * .45 + T * .10); }
  else { w *= pow(max(sin(3.1416 * pow(clamp(s * .985 + .008, 0., 1.), uProf < 1.5 ? .78 : .92)), 0.), .62) * .5; P += sd * i.aV.y * w - n * abs(i.aV.y) * w * .38; v.vN = normalize(n + sd * i.aV.y * .55 - T * (uProf < 1.5 ? -.10 : .0)); }
  v.vR = i.iP; v.vG = T; v.vT = i.iT; if (uProf > 2.5) v.vT.z = max(abs(i.aV.y), cap); v.vS = float4(s, i.aV.y, r, i.iA.w); v.vW = P; v.vC = 0.; v.vK = 0.; v.pos = 0.; return v;
}

Vary vs_blade(VsIn i) {
  Vary v = place(i); Coat c = coat(i.iP, i.iT); v.vC = c.a; v.vK.x = c.emi; float3 l = normalize(v.vW - uKeyP), a0 = normalize(float3(0., .02, .05) - uKeyP); v.vK.y = uWide > .5 ? 1. : smoothstep(.945, .985, dot(l, a0));
  float4 W = float4(v.vW, 1.); if (uMirror > .5) W.y = 2. * uFloor - W.y; v.pos = mul(uVP, W); return v;
}
float4 vs_blade_depth(VsIn i) : SV_Position { return mul(uLVP, float4(place(i).vW, 1.)); }

// A strand is lit simply: colour, shade and highlight come from its corners.
float4 ps_blade(Vary i) : SV_Target {
  float3 vW = i.vW; if (uMirror > .5 && vW.y < uFloor + .002) discard;
  float3 own = i.vC; if (uProf > 2.5) own = lerp(own, uC[3].rgb, max(i.vT.y, .9 * smoothstep(.62, .90, i.vT.z))); // on a darker rim
  float3 N = normalize(i.vN), V = normalize(uCam - vW), T = normalize(i.vG), a = uSolid > .5 ? uTint : own; float s = i.vS.x, ao = i.vS.w, thin = max(i.vT.x, i.vT.y) * .35, sheen; a *= .84 + .32 * i.vS.z;
  if (uProf < .5) { a *= lerp(.66, 1.12, smoothstep(0., .75, s)); sheen = .55; }
  else { float q = i.vS.y * i.vS.y; a *= lerp(.74, 1.06, smoothstep(.0, .55, s)); a *= 1. - .10 * step(.5, frac(s * 14. - abs(i.vS.y) * 2.6)) * (1. - uSmall); a = lerp(a, a * 1.18 + .03, exp(-q * 90.) * (1. - uSmall)); a *= 1. - .22 * smoothstep(.75, 1., abs(i.vS.y)); sheen = .6; }
  float3 e = a * i.vK.x * uGlow; float nv = max(dot(N, V), .04);
  if (uLook == 2) { e += lampGlow(i.vR, own * own * 1.05 + own * .12, nv) * lerp(.8, 1.1, s); a *= .55; }
  float3 L = normalize(uKeyP - vW), H = normalize(L + V); float3 z = lightAt(vW + N * .03); z.z -= .0015; const float3 o = float3(.0018, -.0012, 0.);
  float d = clamp((dot(N, L) + .3) / 1.3, 0., 1.), sh = i.vK.y * .5 * (lit(z + o) + lit(z - o)); sh = lerp(sh, i.vK.y, uWide * .42);
  float3 c = a * (irr(N) * ao * (1.25 + uSmall) + uKeyC * lerp((float3)d, pow((float3)d, float3(.75, 1.05, 1.15)), .5) * sh + max(0., -N.y * .7 + .3) * lerp(ao, 1., uSmall * .7) * float3(.16, .13, .12) * (1. + 2.6 * uSmall));
  float3 la = normalize(float3(1.6, .95, -.75)), lb = normalize(float3(-1.7, .55, -1.)); float oc = lerp(.5, 1., ao);
  c += uRimA * a * (clamp((dot(N, la) + .25) / 1.25, 0., 1.) * oc + thin * pow(max(dot(V, -normalize(la + N * .35)), 0.), 2.) * 1.3); c += uRimB * a * (clamp((dot(N, lb) + .25) / 1.25, 0., 1.) * oc + thin * pow(max(dot(V, -normalize(lb + N * .35)), 0.), 2.) * 1.3);
  c += sheen * (a * .6 + .10) * pow(max(1. - nv, 0.), 2.6) * (irr(N) * 2.2 + uKeyC * sh * .12);
  if (uProf < .5) { if (uLook == 0) { float th = dot(T, H); c += uKeyC * sh * pow(sqrt(max(0., 1. - th * th)), 38.) * .085 * (a + .06) * smoothstep(.2, .9, s); } } else c += uKeyC * sh * pow(max(dot(N, H), 0.), 14.) * .05;
  return float4(min(c + e, 9.), 1.) * uFade;
}
