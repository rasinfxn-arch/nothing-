// The picture effects of the in-game layer, for Direct3D 9 (shader model 3). `tools/shaders.py` compiles every function that
// starts with "ps_" or "vs_" into a file of its own beside this one.
//
// The game's picture arrives as it would be shown, so light is worked out on squared colours, which is near enough.
sampler2D Picture : register(s0);   // the game's picture, or what the step before made of it
sampler2D Depth : register(s1);     // how far away everything is, as the graphics card keeps it
sampler2D Shade : register(s2);     // light that comes back from things (rgb), and how open a place is (a)
sampler2D Glow : register(s3);
sampler2D Above : register(s5);     // a sky as one sees it lying on one's back, out of the player's own game (`dome`)
sampler2D Houses : register(s4);    // where houses stand (`tools/houses.py`): its number, how high the roof is, where its lowest floor begins

float4 Size : register(c0);         // 1/width, 1/height, width, height of what is written
float4 View : register(c1);         // nearest distance, share of the depth that is used, slope of the view sideways and up
float4 Part : register(c2);         // which part of the depth picture the game drew on: scale and offset
float4 Shading : register(c3);      // reach in the game's units, strength, bounced light, turn of the pattern
float4 Mix : register(c4);          // glow, colour, contrast, ink
float4 Edge : register(c5);         // sharpness, dark corners, blur far away, distance that is sharp
float4 Way : register(c6);          // the direction of a blur
float4 Fast : register(c8);         // how fast, the ring of a boost, how far the streaks have come, whether there is a depth
float4 Shake : register(c9);        // the picture's shake: sideways, up, and its turn as cosine and sine
float4 Right : register(c10);       // the camera in the world: sideways, up, ahead, and where it is. Last: time,
float4 Up : register(c11);          // how hard it rains,
float4 Ahead : register(c12);       // how wet everything is,
float4 At : register(c13);          // and how much things reflect
float4 Wind : register(c14);        // which way rain is blown, lightning, whether this is outside
float4 Sky : register(c15);         // the colour of the sky, as light
float4 Jump : register(c7);         // how much has gathered, the burst, time, whether there is a depth
float4 Bolt : register(c16);        // lightning: which way it strikes, its shape, and how bright it is
float4 Move : register(c17);        // how the camera moves through the world in a sixtieth of a second
float4 Blown : register(c18);       // how far the wind has carried things by now
float4 Doom : register(c20);        // the end of the world: its colour, and how near it is
float4 Omen : register(c21);        // what brings it (0 fire, 1 storm, 2 a hole in the sky, 3 falling stars, 4 poison, 5 ash, 6 blood), time, the light of a blow
float4 Hero : register(c19);        // where the hero is in the picture, how far away, and how large (0: nobody knows)

float4 House : register(c27);       // where the camera is on the map of houses, and how large that is
float4 Vault : register(c29);       // whether there is such a sky
float4 Stand : register(c28);       // where the camera is in the world, and whether there is that map

struct Corner { float4 at : POSITION; float2 uv : TEXCOORD0; };

Corner vs_whole(float4 at : POSITION, float2 uv : TEXCOORD0) {
    Corner o;
    // Direct3D 9 puts the middle of a pixel on whole numbers.
    o.at = float4(at.x - Size.x, at.y + Size.y, 0, 1);
    o.uv = uv;
    return o;
}

float light(float3 c) { return dot(c, float3(0.299, 0.587, 0.114)); }

// Distance from the eye in the game's units. The sky is as far as it gets.
float far(float2 uv) {
    float d = tex2Dlod(Depth, float4(uv * Part.xy + Part.zw, 0, 0)).x;
    return View.x * View.y / max(View.y - d, 1e-6);
}

float3 spot(float2 uv, float z) { return float3((uv * 2 - 1) * float2(View.z, -View.w) * z, z); }
float3 there(float2 uv) { return spot(uv, far(uv)); }

static const float SKY = 200000;

// What is drawn into the picture by us is also put into a depth of our own, in the way the game keeps its: then all that comes after takes it for a part
// of the world.
struct Both { float4 lit : COLOR0; float4 deep : COLOR1; };
float4 ps_deep(float2 uv : TEXCOORD0) : COLOR { return tex2Dlod(Depth, float4(uv * Part.xy + Part.zw, 0, 0)).x; }
Both both(float4 lit, float z) {
    Both o;
    o.lit = lit;
    o.deep = View.y - View.x * View.y / max(z, View.x + 0.01);
    return o;
}

// How much of a light a surface throws back to the eye: `v` and `l` point to the eye and to the light.
float shines(float3 n, float3 l, float3 v, float rough) {
    float3 h = normalize(l + v);
    float nh = saturate(dot(n, h)), lh = saturate(dot(l, h)), a = rough * rough, a2 = a * a, d = nh * nh * (a2 - 1) + 1;
    return saturate(dot(n, l)) * a2 / (d * d * max(0.1, lh * lh) * (4 * a + 2));
}

// DCUO lets the sun shine off flat ground: a pale patch that lies where one looks, and slides over the street with every turn of
// the camera. Glow and contrast made a spotlight of it. So what is that bright on flat ground is held back; fire and the light of
// powers have a strong colour and stay as they are. `lit`: light, not what is stored in a picture.
float3 calm(float3 lit, float2 uv, float2 pixel) {
    float most = max(lit.r, max(lit.g, lit.b)), least = min(lit.r, min(lit.g, lit.b));
    float z = far(uv);
    if (most < 0.38 || z > 40000) return lit;
    float2 x = float2(pixel.x * 2, 0), y = float2(0, pixel.y * 2);
    float3 n = normalize(cross(there(uv + x) - there(uv - x), there(uv + y) - there(uv - y)));
    float level = smoothstep(0.90, 0.985, abs(dot(n, float3(Right.z, Up.z, Ahead.z)))) * (1 - smoothstep(0.60, 0.88, (most - least) / most));
    float over = most - 0.38;
    return lit * lerp(1, (0.38 + 0.30 * over / (1 + 1.2 * over)) / most, level);
}

float4 ps_depth(float2 uv : TEXCOORD0) : COLOR { return tex2Dlod(Picture, float4(uv, 0, 0)).x; }

// For a look at whether the depth is really there: the distance in a few places.
float4 ps_probe(float2 uv : TEXCOORD0) : COLOR { return far(uv); }

// Light and distance together in one smaller picture, so that looking around takes one step instead of two.
float4 ps_gather(float2 uv : TEXCOORD0) : COLOR {
    float3 c = tex2D(Picture, uv).rgb;
    return float4(c * c, min(far(uv - 0.5 * Way.xy), 60000));
}
float4 ps_smaller(float2 uv : TEXCOORD0) : COLOR {
    return float4(tex2D(Picture, uv).rgb, tex2D(Picture, uv - 0.5 * Way.xy).a);
}

// How open every place is: light doesn't get into corners. What stands close also throws some of its colour back.
float4 shade(float2 uv, float2 pixel, const int COUNT) {
    float3 p = there(uv);
    if (p.z > SKY) return float4(0, 0, 0, 1);
    // The way a surface faces, from the nearer of its neighbours on both sides.
    float3 l = there(uv - float2(Size.x, 0)), r = there(uv + float2(Size.x, 0)), u = there(uv - float2(0, Size.y)), d = there(uv + float2(0, Size.y));
    float3 across = abs(r.z - p.z) < abs(p.z - l.z) ? r - p : p - l;
    float3 down = abs(d.z - p.z) < abs(p.z - u.z) ? d - p : p - u;
    float3 n = normalize(cross(across, down));
    n *= dot(n, p) > 0 ? -1 : 1;
    // Things far away get a smaller circle, down to nothing.
    float scale = 1 / (p.z * View.z * 2);
    float turn = frac(52.9829189 * frac(dot(floor(pixel), float2(0.06711056, 0.00583715)))) * 6.2831853 + Shading.w;
    float closed = 0;
    float3 back = 0;
    [loop] for (int i = 0; i < COUNT; i++) {
        float share = (i + 0.5) / COUNT;
        float angle = turn + i * 2.3999632;
        // Half of them look close by, where things touch; the others wide, for streets and rooms.
        float wide = Shading.x * (i % 2 ? 3.6 : 1);
        float2 at = uv + float2(cos(angle), sin(angle) * Size.z * Size.y) * clamp(wide * scale, 2 * Size.x, 0.16) * share;
        float4 seen = i % 2 ? tex2Dlod(Glow, float4(at, 0, 0)) : tex2Dlod(Shade, float4(at, 0, 0));
        float3 v = spot(at, seen.a) - p;
        float away = dot(v, v);
        float near = saturate(1 - away / (wide * wide));
        float facing = max(0, dot(v, n) - 0.0015 * p.z - 0.5) / sqrt(away + 1);
        closed += facing * near;
        back += seen.rgb * (facing * near);
    }
    float open = saturate(1 - 3.4 * closed / COUNT);
    open *= open;
    // Fog and haze hide it far away.
    float fades = saturate(1 - p.z / 26000);
    return float4(back * 2.2 / COUNT * fades, lerp(1, open, fades));
}

float4 ps_shade_high(float2 uv : TEXCOORD0, float2 pixel : VPOS) : COLOR { return shade(uv, pixel, 18); }
float4 ps_shade_low(float2 uv : TEXCOORD0, float2 pixel : VPOS) : COLOR { return shade(uv, pixel, 12); }

// Takes the grain out of the shading, without going over the edge of a thing.
float4 ps_even(float2 uv : TEXCOORD0) : COLOR {
    float z = far(uv);
    float4 sum = tex2Dlod(Shade, float4(uv, 0, 0));
    float all = 1;
    [loop] for (int i = -4; i <= 4; i++) {
        float2 at = uv + Way.xy * i;
        float w = (i == 0 ? 0 : exp(-0.09 * i * i)) * saturate(1 - abs(far(at) - z) / (0.02 * z + 4));
        sum += tex2Dlod(Shade, float4(at, 0, 0)) * w;
        all += w;
    }
    return sum / all;
}

// What is bright enough to glow.
float4 ps_bright(float2 uv : TEXCOORD0) : COLOR {
    float3 sum = 0;
    float all = 0;
    for (int i = 0; i < 4; i++) {
        float3 c = tex2D(Picture, uv + float2(i % 2 ? 0.5 : -0.5, i / 2 ? 0.5 : -0.5) * Size.xy).rgb;
        c *= c;
        // One bright pixel alone would flicker.
        float w = 1 / (1 + light(c));
        sum += c * w;
        all += w;
    }
    sum /= all;
    if (Way.z > 0) sum = calm(sum, uv, Size.xy);
    float bright = max(sum.r, max(sum.g, sum.b)), least = min(sum.r, min(sum.g, sum.b));
    // Neon, screens, lamps and powers have a strong colour, and need less to glow than a white wall in the sun.
    float own = smoothstep(0.45, 0.85, (bright - least) / max(bright, 0.01)) * smoothstep(0.16, 0.50, bright);
    return float4(sum * max(saturate((bright - 0.5) / 0.6), 0.75 * own), 1);
}

float4 ps_down(float2 uv : TEXCOORD0) : COLOR {
    float2 s = Way.xy;
    float3 c = tex2D(Picture, uv).rgb * 4;
    c += tex2D(Picture, uv + s).rgb + tex2D(Picture, uv - s).rgb;
    c += tex2D(Picture, uv + float2(s.x, -s.y)).rgb + tex2D(Picture, uv + float2(-s.x, s.y)).rgb;
    return float4(c / 8, 1);
}

// Back up again: this size, and the smaller one spread out over it.
float4 ps_up(float2 uv : TEXCOORD0) : COLOR {
    float2 s = Way.xy;
    float3 c = tex2D(Glow, uv + float2(-2 * s.x, 0)).rgb + tex2D(Glow, uv + float2(2 * s.x, 0)).rgb;
    c += tex2D(Glow, uv + float2(0, -2 * s.y)).rgb + tex2D(Glow, uv + float2(0, 2 * s.y)).rgb;
    c += 2 * (tex2D(Glow, uv + s).rgb + tex2D(Glow, uv - s).rgb + tex2D(Glow, uv + float2(s.x, -s.y)).rgb + tex2D(Glow, uv + float2(-s.x, s.y)).rgb);
    return float4(lerp(tex2D(Picture, uv).rgb, c / 12, Way.z), 1);
}

// What is behind the hero gets soft, like in a photo.
float4 ps_soft(float2 uv : TEXCOORD0, float2 pixel : VPOS) : COLOR {
    float z = far(uv);
    float size = saturate((z - Edge.w) / (Edge.w * 3)) * Edge.z;
    float3 sum = tex2D(Picture, uv).rgb;
    if (size * Size.z < 0.6) return float4(sum, 1);
    float all = 1;
    float turn = frac(52.9829189 * frac(dot(floor(pixel), float2(0.06711056, 0.00583715)))) * 6.2831853;
    [loop] for (int i = 0; i < 24; i++) {
        float angle = turn + i * 2.3999632;
        float2 at = uv + float2(cos(angle), sin(angle) * Size.z * Size.y) * size * sqrt((i + 0.5) / 24);
        float w = far(at) > Edge.w * 1.1 ? 1 : 0;
        float3 c = tex2Dlod(Picture, float4(at, 0, 0)).rgb;
        // Lights in the distance stay round and bright.
        w *= 1 + 3 * light(c * c);
        sum += c * w;
        all += w;
    }
    return float4(sum / all, 1);
}

// Everything together.
float4 mixed(float2 uv, uniform bool deep) {
    float3 c = tex2D(Picture, uv).rgb;
    float3 lit = c * c;
    if (deep) {
        lit = calm(lit, uv, Size.xy);
        float4 s = tex2D(Shade, uv);
        // Where it is bright, a corner is lit from all sides and stays brighter.
        float open = lerp(1, s.a, Shading.y * (1 - 0.55 * saturate(light(lit))));
        lit *= open;
        lit += lit * s.rgb * Shading.z * 6 + s.rgb * Shading.z * 0.12;
        if (Mix.w > 0) {
            // Drawn lines, like in a comic: where something ends in front of something else.
            float z = far(uv);
            float2 s1 = Size.xy * 1.2;
            float ends = far(uv + float2(s1.x, 0)) + far(uv - float2(s1.x, 0)) + far(uv + float2(0, s1.y)) + far(uv - float2(0, s1.y)) - 4 * z;
            float mark = saturate((ends / z - 0.02) * 14) * saturate(1 - z / 30000);
            float3 steps = floor(sqrt(lit) * 7 + 0.5) / 7;
            lit = lerp(lit, steps * steps, 0.45 * Mix.w) * (1 - mark * Mix.w);
        }
    }
    // Dark things around a light show its glow; what is bright already stays as it is.
    lit += tex2D(Glow, uv).rgb * Mix.x * 1.8 * saturate(1 - lit * 0.9);
    // A little more room at the bright end, so light doesn't turn into white patches.
    lit = lit * (1 + lit * 0.12) / (1 + lit * 0.12 + max(0, lit - 0.8) * 0.5);
    float3 o = sqrt(max(lit, 0));
    // Contrast around the middle, then colour: the pale ones gain most, and skin is left nearly alone.
    float3 curve = o * o * (3 - 2 * o);
    o = lerp(o, curve, Mix.z);
    float grey = light(o);
    float strongest = max(o.r, max(o.g, o.b)), weakest = min(o.r, min(o.g, o.b));
    float skin = saturate((o.r - o.g) * 4) * saturate((o.g - o.b) * 5);
    o = lerp(grey.xxx, o, 1 + Mix.y * (1 - (strongest - weakest)) * (1 - 0.6 * skin));
    return float4(saturate(o), 1);
}

float4 ps_mix_deep(float2 uv : TEXCOORD0) : COLOR { return mixed(uv, true); }
float4 ps_mix_flat(float2 uv : TEXCOORD0) : COLOR { return mixed(uv, false); }

// The whole number below, also where the graphics card works `floor` out together with what stands inside it, a hair
// different from pixel to pixel.
float whole(float x) { return floor(floor(x) + 0.5); }
float2 whole2(float2 x) { return floor(floor(x) + 0.5); }

// Chance made of whole numbers only, below 289: the same for every pixel. (With the usual `frac(sin(n) * 43758)` the last bit
// of a sine moves whole drops and streaks.)
float4 within(float4 x) { return floor(x + 0.5) - 289 * floor((floor(x + 0.5) + 0.5) / 289); }
float4 mixed(float4 x) { return within((34 * x + 1) * x); }
float hash(float n) { return (mixed(mixed(within(n.xxxx)) + 3).x + 0.5) / 289; }

// Lines of light on their way to the middle. `many` of them in the circle; x: the bright core, y: the glow around it.
float2 lines(float2 p, float many, float seed, float speed, float grown) {
    float r = length(p), turn = atan2(p.y, p.x) / 6.2831853 + 0.5;
    float at = turn * many, one = whole(at), h = hash(one + seed);
    // How far beside its line this place is, in shares of the picture's height.
    float beside = abs(frac(at) - 0.3 - 0.4 * hash(one + seed + 7)) / many * 6.2831853 * r;
    // Each starts far out, gets faster, and is gone before it reaches the hero.
    float way = frac(h * 13 + Jump.z * speed * (0.7 + 0.6 * h));
    float head = lerp(1.25, 0.13, way * way), tail = head + (0.10 + 0.30 * way) * (0.5 + 0.5 * grown);
    float on = smoothstep(head, head + 0.015, r) * saturate((tail - r) / (tail - head)) * smoothstep(0, 0.18, way) * step(0.35 - 0.3 * grown, hash(one + seed + 3));
    float thin = (0.0007 + 0.0011 * h * grown) * (0.35 + 0.65 * saturate((tail - r) / (tail - head))) * (0.6 + 0.5 * r);
    return on * float2(saturate(1.6 - beside / thin), exp(-beside * beside / (thin * thin * 60)));
}

// Small, for the processor: the colours of the picture, and how far away things are.
float4 ps_eye(float2 uv : TEXCOORD0) : COLOR { return float4(tex2D(Picture, uv).rgb, saturate(far(uv) / 25000)); }

float2 hash2(float2 p) {
    float4 both = within(p.xyxy), one = mixed(mixed(both.xxxx) + both.y);
    return (float2(one.x, mixed(one + 5).x) + 0.5) / 289;
}

float noise(float2 p) {
    float2 i = whole2(p), f = p - i;
    f *= f * (3 - 2 * f);
    float4 four = within(float4(i, i + 1));
    four = (mixed(mixed(four.xzxz) + four.yyww) + 0.5) / 289;
    return lerp(lerp(four.x, four.y, f.x), lerp(four.z, four.w, f.x), f.y);
}

// The world, with the camera in its middle.
float3 world(float2 uv, float z) {
    float3 v = spot(uv, z);
    return Right.xyz * v.x + Up.xyz * v.y + Ahead.xyz * v.z;
}

// Where in the picture a place of the world is, and how far ahead.
float3 onto(float3 p) {
    float z = dot(p, Ahead.xyz);
    float2 at = float2(dot(p, Right.xyz) / View.z, -dot(p, Up.xyz) / View.w) / max(z, 1);
    return float3(at * 0.5 + 0.5, z);
}

// Rings that drops make in standing water: how they tilt its surface, and how bright their tops are.
float3 rings(float2 p, float seed) {
    float2 cell = whole2(p), f = p - cell - 0.5;
    float2 h = hash2(cell + seed);
    float t = frac(Right.w * (0.9 + 0.5 * h.x) + h.y);
    // Each drop falls somewhere else.
    float2 off = f - (hash2(cell + seed + whole(Right.w * (0.9 + 0.5 * h.x) + h.y)) - 0.5) * 0.5;
    float r = length(off), wave = r - t * 0.42;
    float strength = exp(-wave * wave * 900) * (1 - t) * step(h.x, 0.25 + 0.75 * Up.w);
    return float3(off / (r + 1e-3) * strength * sin(wave * 70), strength);
}

// What is seen in a mirror at `p` that looks along `ray`: colour, and how sure that is. Nothing there: the sky. `dull`: a
// surface that is no clean mirror draws what it shows out, down the picture, instead of shaking it.
float4 mirrored(float3 p, float3 ray, float start, float dull, const int COUNT) {
    // Small steps that grow slowly: with large ones it depends on the camera what a ray meets, and all of it swims when that turns.
    float way = 10 + 0.010 * start, before = 0;
    float4 found = 0;
    [loop] for (int i = 0; i < COUNT; i++) {
        float t = before + way;
        float3 at = onto(p + ray * t);
        if (at.z < View.x || any(at.xy < 0.002) || any(at.xy > 0.998)) break;
        float z = far(at.xy), behind = at.z - z;
        if (behind > 0) {
            if (behind < way * 1.1 + 0.012 * z) {
                // Between the last two steps, more exactly.
                found.xy = float2(before, t);
                found.w = 1;
            }
            break;
        }
        before = t;
        way *= 1.17;
    }
    if (found.w > 0) {
        [loop] for (int k = 0; k < 6; k++) {
            float middle = (found.x + found.y) * 0.5;
            float3 m = onto(p + ray * middle);
            if (m.z > far(m.xy)) found.y = middle; else found.x = middle;
        }
        float2 hit = onto(p + ray * found.y).xy, edge = smoothstep(0, 0.30, hit) * smoothstep(0, 0.30, 1 - hit);
        found = float4(0, 0, 0, edge.x * edge.y);
        [loop] for (int n = 0; n < 5; n++) {
            float3 one = tex2Dlod(Picture, float4(hit.x, hit.y + (n - 2) * (0.0012 + dull * 0.011), 0, 0)).rgb;
            found.rgb += one * one * 0.2;
        }
    }
    return found;
}

// What stands around a mirror, as far as anybody can tell: the sky, and houses against it, by which way of the world a ray goes and
// nothing else. So it stays where it is however the camera turns. (What is in the picture can't do that: as soon as something leaves
// it, its mirror image goes too, and every window changed with every look aside.)
float3 surroundings(float3 ray, float3 from, float3 sky, float fine) {
    float2 q = ray.xy / (abs(ray.x) + abs(ray.y) + 1e-3);
    // Somebody who walks past sees the houses move, slowly.
    q += from.xy / 90000;
    float roof = 0.05 + 0.42 * noise(q * 6.5 + 3) * noise(q * 2.1 + 17);
    float house = smoothstep(roof + 0.03, roof - 0.03, ray.z);
    float floors = lerp(0.5, noise(float2(q.x * 38 + q.y * 31, ray.z * 70)), fine);
    float3 above = sky * lerp(0.62, 1.30, saturate(ray.z * 1.7)), wall = sky * (0.17 + 0.16 * floors);
    return lerp(above, wall, house) * lerp(1, 0.55, saturate(-ray.z * 3));
}

// One curtain of rain at a distance around the camera: how much of a drop is here. Near ones are large and few, far ones
// small and many; `slant`: how far the wind drives them aside while they fall.
float curtain(float3 ray, float flat, float turn, float slant, float z, float around, float seed, float rain) {
    float away = around / flat;
    // Behind what stands there it isn't seen.
    if (away * dot(ray, Ahead.xyz) > z) return 0;
    float height = ray.z * away, wide = 11 + around * 0.011, tall = 230 + around * 0.10;
    float2 cell = float2((turn * around + slant * height) / wide + seed * 7.3, (height + At.z) / tall + Right.w * (9.5 + seed * 0.6));
    float column = whole(cell.x), h = hash2(float2(column, seed)).x;
    cell.y += h * 31;
    float2 dice = hash2(float2(column, whole(cell.y) + seed)), f = frac(cell);
    float beside = (f.x - 0.25 - 0.5 * dice.x) * wide, half_long = 0.17 + 0.26 * dice.y;
    float drop = saturate(1 - abs(f.y - 0.5) / half_long) * exp(-beside * beside / (0.16 + around * 0.0009));
    // Gusts: now it pours here, now there.
    float gust = 0.35 + 1.1 * noise(float2(turn * 2.2 + seed * 3 - Blown.z * 0.9, Right.w * 0.55 + seed));
    return drop * step(dice.y, (0.10 + 0.62 * rain) * gust);
}

// Rain so far away that no drop is seen: a grey sheet that hangs from the clouds, streaked and driven by the wind.
float sheet(float3 ray, float flat, float turn, float slant, float z, float around, float seed) {
    float away = around / flat;
    if (away * dot(ray, Ahead.xyz) > z) return 0;
    float height = ray.z * away, along = turn * around + slant * height;
    float thick = noise(float2(along / 5200 - Blown.z * 2.2 + seed * 9, height / 9000 + seed));
    float streaks = noise(float2(along / (90 + around * 0.012), height / 2600 + Right.w * 1.9 + seed * 5));
    return smoothstep(0.28, 0.85, thick) * (0.45 + 0.75 * streaks);
}

// How far a bolt of lightning is beside its line at a height: straight pieces with corners, and smaller ones on them.
float path(float y, float seed) {
    float x = 0, much = 0.20, many = 2.6;
    [unroll] for (int k = 0; k < 5; k++) {
        float at = y * many + seed * (3.1 + k), one = whole(at);
        x += (lerp(hash(one + k * 17), hash(one + 1 + k * 17), at - one) - 0.5) * much;
        much *= 0.50;
        many *= 2.2;
    }
    return x;
}

// A bolt from the clouds down to the horizon, with branches.
float3 bolt(float3 ray) {
    float ahead = dot(ray.xy, Bolt.xy);
    if (ahead < 0.2) return 0;
    float2 at = float2(dot(ray.xy, float2(-Bolt.y, Bolt.x)), ray.z) / ahead;
    float y = at.y, seed = Bolt.z, beside = abs(at.x - path(y, seed)), thin = 0.0021;
    float core = saturate(1.6 - beside / thin), glow = 0.0034 / (beside + 0.0035) * exp(-beside * 6);
    [unroll] for (int k = 0; k < 4; k++) {
        float from = 0.22 + 0.72 * hash(seed + k * 5.3), size = 0.16 + 0.26 * hash(seed + k * 9.1), lean = (hash(seed + k * 2.7) - 0.5) * 2.2;
        float down = (from - y) / size, fades = saturate(1 - down) * step(0, down);
        float x = path(from, seed) + lean * (from - y) + 0.7 * (path(y * 1.7 + k * 3, seed + 11 + k) - path(from * 1.7 + k * 3, seed + 11 + k));
        float b = abs(at.x - x);
        core += saturate(1.4 - b / (thin * 0.55 * fades + 0.0003)) * fades * 0.8;
        glow += 0.0014 / (b + 0.0035) * exp(-b * 9) * fades;
    }
    // It comes out of the clouds, and lights them.
    float clouds = exp(-(at.x * at.x * 2.2 + (y - 0.95) * (y - 0.95) * 2.6)) * (0.35 + 0.9 * noise(at * 3 + seed));
    return smoothstep(1.15, 0.80, y) * step(-0.03, y) * (core * float3(2.4, 2.7, 3.4) + glow * float3(0.75, 0.95, 1.7)) + clouds * float3(0.26, 0.31, 0.46);
}

// Water that really moves (`ps_waves`, pond.rs): where its middle is, seen from the camera; one over how large it is; whether there is any.
float4 Pond : register(c56);
float4 Body[12] : register(c60);    // who stands in the rain: where, as seen from the camera, and which way it looks (w > 100: nobody)
float4 Near[4] : register(c72);     // the nearest lamps, as seen from the camera; how bright
float4 Ink[4] : register(c76);      // and their color
float4 Falls[8] : register(c80);    // drops that run off somebody: nothing yet

// How that water stands at a place of the ground: its slope, and how high it is.
float3 pond(float2 at, float away) {
    float2 uv = (at - Pond.xy) * Pond.z + 0.5;
    float2 in_ = saturate((0.5 - abs(uv - 0.5)) * 14);
    float there_ = Pond.w * in_.x * in_.y;
    if (there_ < 0.01) return 0;
    // Farther away single waves are smaller than a dot of the picture.
    float e = max(1.0 / 512, away * View.w * Size.y * 1.5 * Pond.z);
    float l = tex2Dlod(Shade, float4(uv - float2(e, 0), 0, 0)).x, r = tex2Dlod(Shade, float4(uv + float2(e, 0), 0, 0)).x, u = tex2Dlod(Shade, float4(uv - float2(0, e), 0, 0)).x, d = tex2Dlod(Shade, float4(uv + float2(0, e), 0, 0)).x;
    return float3(float2(l - r, u - d) / (e * 1024), (l + r + u + d) * 0.25) * there_;
}

// Whoever stands in the rain. `m`: how a wet surface faces, with what runs down on it; `beads`: the drops themselves; back: whose it is.
float soaked(float3 p, float3 n, float away, out float3 m, out float beads) {
    m = n;
    beads = 0;
    float much = 0;
    float3 q = 0;
    [loop] for (int i = 0; i < 12; i++) {
        float3 off = p - Body[i].xyz;
        if (Body[i].w < 100 && dot(off.xy, off.xy) < 9000 && off.z > 7 && off.z < 275) {
            float s, c;
            sincos(-Body[i].w, s, c);
            q = float3(off.x * c - off.y * s, off.x * s + off.y * c, off.z);
            much = saturate((off.z - 7) / 12);
            // And so does how it faces: then the drops turn along with the body.
            n = float3(n.x * c - n.y * s, n.x * s + n.y * c, n.z);
            break;
        }
    }
    if (much < 0.01) return 0;
    float close = saturate(1.35 - away / 1500);
    if (close > 0.01) {
        // Water runs down the skin and the cloth in a few thin, long streaks that wander: no drops, which look like dots.
        float2 flat = normalize(n.xy + 1e-4);
        float along = dot(q.xy, float2(-flat.y, flat.x)) + 31 * floor(atan2(flat.y, flat.x) * 1.2732);
        float wander = noise(float2(along * 0.05, q.z * 0.035)) * 7 + noise(float2(along * 0.16 + 9, q.z * 0.10)) * 2;
        float a = noise(float2((along + wander) * 0.30, q.z * 0.018 + Right.w * 0.35 * lerp(0.15, 1, Up.w))), a1 = noise(float2((along + 0.8 + wander) * 0.30, q.z * 0.018 + Right.w * 0.35 * lerp(0.15, 1, Up.w)));
        beads = smoothstep(0.62, 0.86, a) * Ahead.w * (1 - 0.8 * saturate(n.z * 1.4 - 0.5)) * close;
        m = normalize(m + float3(-m.y, m.x, 0) * (a - a1) * 0.55 * beads);
    }
    return much;
}

// One step of it, looked down on from above: how high the water stands (x), and how fast that changes (y).
float4 Stir[12] : register(c32);    // feet and wheels in it: where, one over how large they are, how hard they push
float4 Sway : register(c25);        // how far the hero has gone since the last step, how hard it rains, a number that is another one each time
float4 ps_waves(float2 uv : TEXCOORD0, float2 pixel : VPOS) : COLOR {
    float2 at = uv + Sway.xy, e = Size.xy;
    float2 was = tex2Dlod(Picture, float4(at, 0, 0)).xy;
    if (any(abs(at - 0.5) > 0.499)) was = 0;
    float beside = tex2Dlod(Picture, float4(at + float2(e.x, 0), 0, 0)).x + tex2Dlod(Picture, float4(at - float2(e.x, 0), 0, 0)).x + tex2Dlod(Picture, float4(at + float2(0, e.y), 0, 0)).x + tex2Dlod(Picture, float4(at - float2(0, e.y), 0, 0)).x;
    float corners = tex2Dlod(Picture, float4(at + e, 0, 0)).x + tex2Dlod(Picture, float4(at - e, 0, 0)).x + tex2Dlod(Picture, float4(at + float2(e.x, -e.y), 0, 0)).x + tex2Dlod(Picture, float4(at + float2(-e.x, e.y), 0, 0)).x;
    float speed = (was.y + (beside * 0.2 + corners * 0.05 - was.x) * 0.47) * 0.982, high = (was.x + speed) * 0.997;
    // Drops of rain, each somewhere else.
    if (Sway.z > 0.01) {
        float2 dot_ = floor(pixel), cell = floor(dot_ / 16), h = hash2(cell + Sway.w), to = dot_ - (cell + 0.2 + 0.6 * hash2(cell + Sway.w * 3 + 40)) * 16;
        high -= step(h.x, 0.055 * Sway.z) * exp(-dot(to, to) / 2.2) * (0.35 + 0.5 * h.y);
    }
    [loop] for (int i = 0; i < 12; i++) {
        float2 off = uv - Stir[i].xy;
        high += Stir[i].w * exp(-dot(off, off) * Stir[i].z);
    }
    return float4(clamp(high, -3, 3), clamp(speed, -2, 2), 0, 1);
}

float3 facing(float2 uv, float3 p);

// What the weather does to things: wet ground, puddles that mirror the street, glass, clouds, and the light of lightning.
float4 weathered(float2 uv, const int STEPS) {
    float3 c = tex2Dlod(Picture, float4(uv, 0, 0)).rgb, lit = c * c;
    float z = far(uv), rain = Up.w, wet = Ahead.w, time = Right.w;
    float3 ray = normalize(world(uv, 1));
    float3 p = world(uv, min(z, 150000));
    float away = length(p);
    float most = max(c.r, max(c.g, c.b)), least = min(c.r, min(c.g, c.b));
    float3 flash = Wind.z * float3(0.85, 0.95, 1.2);
    // A storm takes a little light out of everything that does not shine by itself, and none of its color.
    float3 storm = lerp(1, float3(0.80, 0.86, 0.95), 0.50 * rain * (1 - smoothstep(0.40, 0.85, most)));
    if (z < 40000) {
        float3 n = facing(uv, p);
        float level = smoothstep(0.90, 0.985, n.z);
        // Fire, beams and the glow of powers are drawn over the ground without a depth of their own. What shines or is of one
        // strong colour near the hero is taken for one: it stays in front of what the ground mirrors.
        float strong = (most - least) / max(most, 0.02);
        float power = saturate(smoothstep(0.62, 0.92, most) + smoothstep(0.55, 0.85, strong) * smoothstep(0.22, 0.45, most)) * (1 - smoothstep(1800, 3600, away));
        float2 ground = p.xy + At.xy;
        float fades = saturate(1 - away / 16000);
        // Water stays in hollows; between them the street is only damp.
        float hollow = noise(ground / 420) * 0.6 + noise(ground / 130 + 7) * 0.28 + noise(ground / 37) * 0.12;
        float pool = level * smoothstep(0.60 - 0.17 * wet - 0.05 * rain, 0.70 - 0.21 * wet - 0.05 * rain, hollow) * saturate(wet * 1.6 - 0.25);
        // Waves that whoever walks there makes, and every drop: they bend what one sees in the water and below it.
        float3 moves = level > 0.05 && wet > 0.05 ? pond(p.xy, away) : 0;
        float film = level * max(pool, 0.34 * wet * saturate(rain * 2));
        if (dot(moves.xy, moves.xy) * film > 1e-7) {
            float2 at = onto(p + float3(moves.xy * film * 26, 0)).xy;
            if (abs(far(at) - z) < 0.02 * z + 12) { float3 c2 = tex2Dlod(Picture, float4(at, 0, 0)).rgb; lit = lerp(lit, c2 * c2, saturate(film * 2)); }
        }
        float damp = wet * (0.35 + 0.65 * saturate(n.z * 1.4)) * saturate(0.55 + 0.9 * hollow) * (1 - power);
        // Wet things are darker and stronger in colour.
        float grey = light(lit);
        lit = max(lerp(grey.xxx, lit, 1 + 0.55 * damp), 0) * (1 - 0.42 * damp * level - 0.14 * damp * (1 - level)) * lerp(storm, 1, power);
        float mirror = n.z > 0.5 ? max(pool, max(damp * level * 0.34, level * At.w * 0.13)) * fades * (1 - power) : 0;
        // Glass: nothing says what is made of it, so it is taken for what stands upright, is even, and is as blue or as dark
        // as DCUO paints its windows. The hero is too near to count.
        float upright = 1 - smoothstep(0.10, 0.30, abs(n.z)), glass = 0;
        if (upright > 0.05 && away > 900) {
            float pane = saturate((c.b - 0.92 * c.r) * 7) * smoothstep(0.05, 0.14, most) + 0.45 * saturate(1 - most * 9);
            // On an edge the way a surface faces is a guess.
            float even = saturate(1 - abs(far(uv + float2(Size.x * 2, 0)) + far(uv - float2(Size.x * 2, 0)) - 2 * z) / (0.004 * z + 3));
            glass = upright * even * saturate(1 - away / 22000) * saturate(saturate(pane) * At.w + 0.16 * wet) * (1 - power);
        }
        bool down_there = mirror > 0.015;
        float close = saturate(1 - away / 2600);
        if (down_there || glass > 0.02) {
            float3 tilt = 0, m;
            if (down_there) {
                if (rain > 0.01 && close > 0) tilt = (rings(ground / 46, 0) + rings(ground / 33 + 11, 3)) * close * rain;
                // Standing water lies flat: the wind only moves it in long, low waves.
                float2 waves = (float2(noise(ground / 150 - Blown.xy / 260), noise(ground / 150 + 31 - Blown.xy / 260)) - 0.5) * 0.012 * rain * close;
                m = normalize(float3(waves + tilt.xy * 0.075 * max(pool, 0.4 * rain) + moves.xy * (0.35 + 0.65 * pool) * 1.6, 1));
            } else {
                // Seen from farther apart a wall is as straight as it was built, and a pane hangs upright.
                float2 s4 = float2(Size.x * 4, 0);
                float3 a4 = world(uv + s4, far(uv + s4)) - world(uv - s4, far(uv - s4));
                m = dot(a4.xy, a4.xy) > 1e-3 ? normalize(float3(-a4.y, a4.x, 0)) : normalize(float3(n.xy, 0));
                m *= dot(m, p) > 0 ? -1 : 1;
            }
            float3 back = reflect(ray, m);
            if (down_there) back.z = max(back.z, 0.01);
            float side = saturate(1 - dot(-ray, m));
            float3 sky = Sky.rgb * lerp(0.35, 1, Wind.w) * (1 + 1.6 * Wind.z);
            float3 around = surroundings(back, p + At.xyz, sky, saturate(1 - away / 9000));
            if (down_there) {
                // Standing water shows what is really there; dry ground hardly does, and what comes and goes on it would only be seen to move.
                float4 seen = mirrored(p + m * (2 + 0.003 * away), back, away, 1 - 0.85 * pool, STEPS);
                float3 there_is = lerp(around, seen.rgb, seen.a * lerp(0.25, 0.92, saturate(pool * 1.4)));
                float shine = 0.05 + 0.95 * side * side * side * side;
                float much = saturate(shine * (0.55 + 0.75 * pool) + 0.34 * pool + 0.07 * damp) * mirror * lerp(1, max(At.w, 0.35), 0.8);
                lit = lerp(lit, there_is, saturate(much * lerp(0.55 + 0.4 * side * side, 1, seen.a * pool)));
                lit += (sky + 0.05) * tilt.z * pool * 0.60 * close;
                // The tops of the waves catch the light of the sky, and of every lamp around.
                float crest = saturate(dot(moves.xy, moves.xy) * 9);
                lit += (sky * 0.9 + 0.02) * crest * film * 0.55;
                [unroll] for (int k = 0; k < 4; k++) {
                    float3 to = Near[k].xyz - p;
                    float d2 = dot(to, to);
                    lit += Ink[k].rgb * Near[k].w * min(shines(m, to / sqrt(d2 + 1), -ray, lerp(0.30, 0.12, pool)), 30) * film * 0.10 / (1 + d2 / 160000);
                }
            } else {
                float shine = 0.16 + 0.84 * side * side * side;
                lit = lerp(lit, around, saturate(glass * shine));
                // Light that catches on it.
                lit += glass * Sky.rgb * pow(saturate(back.z + 0.25), 6) * 0.7;
            }
        }
        // People and whatever else stands near are wet too: darker, glossy, and water runs down on them.
        float3 skin;
        float beads, body = wet > 0.02 && away < 4500 ? soaked(p, n, away, skin, beads) : 0;
        if (body > 0.01) {
            float soak = body * wet * (1 - power), faces = saturate(-dot(skin, ray)), edge = pow(1 - faces, 4);
            grey = light(lit);
            lit = max(lerp(grey.xxx, lit, 1 + 0.30 * soak), 0) * (1 - 0.36 * soak);
            float3 back = reflect(ray, skin), above = Sky.rgb * lerp(0.4, 1, Wind.w) * (1 + 2 * Wind.z), seen = surroundings(back, p + At.xyz, above, 0.6);
            // What the wet skin and cloth throw back: the sky, the lamps of the street, and lightning.
            lit += seen * soak * (0.075 + 0.55 * edge + 0.10 * beads);
            lit += above * soak * pow(saturate(back.z), 4) * (0.24 + 0.22 * beads);
            [unroll] for (int k = 0; k < 4; k++) {
                float3 to = Near[k].xyz - p;
                float d2 = dot(to, to);
                to /= sqrt(d2 + 1);
                lit += Ink[k].rgb * Near[k].w * soak * (min(shines(skin, to, -ray, 0.24), 14) * (0.085 + 0.05 * beads) + 0.05 * saturate(dot(n, to))) / (1 + d2 / 130000);
            }
        }
        if (rain * level > 0.02) {
            // Drops that burst on the ground, and spray that gusts sweep along it.
            float2 cell = whole2(ground / 17), h = hash2(cell + whole(time * 11 + hash2(cell).x));
            float2 f = frac(ground / 17) - 0.3 - 0.4 * h;
            lit += rain * level * close * close * step(h.x * h.y, 0.045 * rain) * exp(-dot(f, f) * 130) * (Sky.rgb + 0.05) * 0.9;
            float2 to = normalize(Wind.xy + 1e-4), on = float2(dot(ground - Blown.xy * 2.4, to) / 900, dot(ground, float2(-to.y, to.x)) / 170);
            float spray = smoothstep(0.62, 0.95, noise(on)) * noise(on * 5.3 + 3);
            lit += saturate(rain - 0.35) * level * spray * saturate(1 - away / 9000) * (Sky.rgb * 0.55 + 0.02) * (1 - power);
        }
        // Lightning lights what faces it.
        float toward = saturate(dot(n, normalize(float3(Bolt.xy, 0.6))));
        lit += lit * flash * (0.35 + 2.3 * toward) + flash * 0.012 * toward;
    } else {
        // The clouds of a storm: dark, and on their way.
        lit *= storm;
        if (ray.z > 0.02) {
            float2 at = ray.xy / (ray.z + 0.16);
            float clouds = noise(at * 0.9 - Blown.xy / 9000) * 0.6 + noise(at * 2.3 - Blown.xy / 5200 + 9) * 0.28 + noise(at * 6 - Blown.xy / 3600 + 4) * 0.12;
            lit *= lerp(1, 0.42 + 0.95 * smoothstep(0.25, 0.85, clouds), 0.8 * rain);
            lit += flash * (0.10 + 0.30 * clouds) * rain;
        }
        lit += lit * flash;
    }
    return float4(sqrt(max(lit, 0)), 1);
}

// And what is in the air: lightning, mist, and rain near and far.
float4 ps_storm(float2 uv : TEXCOORD0) : COLOR {
    float3 lit = tex2D(Picture, uv).rgb;
    lit *= lit;
    float z = far(uv), rain = Up.w;
    float3 ray = normalize(world(uv, 1));
    float3 p = world(uv, min(z, 150000));
    float away = length(p);
    if (Bolt.w > 0.003 && z > 40000) lit += bolt(ray) * Bolt.w;
    // Mist: only a breath of it, so that the city keeps its shape.
    float thick = rain * (0.000011 + 0.000020 * saturate(1 - (p.z + At.z) / 3000));
    // Gray air over everything would take the city's colors away: it is thin, and has the color of what shines in it.
    float3 own = Sky.rgb / max(light(Sky.rgb), 0.01), haze = (Sky.rgb * 0.5 + light(Sky.rgb) * max(lerp(1, own, 1.6), 0) * float3(0.34, 0.50, 0.74)) * (0.55 + 1.3 * Wind.z) + 0.001;
    lit = lerp(lit, haze + lit * 0.45, min((1 - exp(-min(away, 60000) * thick)) * 0.55, 0.22));
    if (rain > 0.01) {
        float flat = max(length(ray.xy), 0.15), turn = atan2(ray.y, ray.x);
        float slant = dot(float2(-ray.y, ray.x) / flat, Wind.xy), seen_up = smoothstep(0.18, 0.5, flat);
        // How the rain hangs over the city, one sheet behind the other.
        float3 hangs = Sky.rgb * float3(0.66, 0.84, 1.10) * (0.8 + 1.5 * Wind.z) + lit * 0.5 + 0.002;
        lit = lerp(lit, hangs, seen_up * rain * 0.20 * sheet(ray, flat, turn, slant, z, 26000, 3));
        lit = lerp(lit, hangs * 1.08, seen_up * rain * 0.16 * sheet(ray, flat, turn, slant, z, 11000, 2));
        lit = lerp(lit, hangs * 1.16, seen_up * rain * 0.12 * sheet(ray, flat, turn, slant, z, 4600, 1));
        float drops = 0.34 * curtain(ray, flat, turn, slant, z, 3000, 7, rain) + 0.40 * curtain(ray, flat, turn, slant, z, 1700, 6, rain) + 0.48 * curtain(ray, flat, turn, slant, z, 950, 5, rain)
            + 0.58 * curtain(ray, flat, turn, slant, z, 540, 4, rain) + 0.72 * curtain(ray, flat, turn, slant, z, 300, 3, rain) + 0.85 * curtain(ray, flat, turn, slant, z, 170, 2, rain) + 0.9 * curtain(ray, flat, turn, slant, z, 95, 1, rain);
        lit += seen_up * drops * (0.09 + 0.20 * rain) * (Sky.rgb * 1.5 + light(lit) * 0.55 + 0.05 + 0.5 * Wind.z);
    }
    return float4(saturate(sqrt(max(lit, 0))), 1);
}

// A stone that falls from the sky again and again, each time somewhere else before the camera; and its light where it hits.
float2 stone(float3 ray, float k, float t) {
    float at = t / (2.3 + k * 0.9) + k * 0.37, one = whole(at), way = (at - one) * 1.7;
    float2 h = hash2(float2(one, k * 7 + 3)), flat = normalize(Ahead.xy + 1e-4);
    float s, c;
    sincos((h.x - 0.5) * 2.1, s, c);
    flat = float2(flat.x * c - flat.y * s, flat.x * s + flat.y * c);
    float ahead = dot(ray.xy, flat);
    if (ahead < 0.15) return 0;
    float2 p = float2(dot(ray.xy, float2(-flat.y, flat.x)), ray.z) / ahead;
    float lean = (h.y - 0.5) * 1.6, y = lerp(1.35, 0.0, min(way, 1)), long_ = 0.42;
    // Beside its line, and how far behind its head.
    float2 to = normalize(float2(lean, 1)), from = p - float2(lean * y, y);
    float along = dot(from, to), beside = abs(dot(from, float2(to.y, -to.x)));
    float tail = saturate(1 - along / long_) * step(0, along) * step(way, 1), wide = 0.0022 + 0.004 * tail;
    float hit = step(1, way) * exp(-(way - 1) * 5.5) * exp(-dot(p, p) * 5);
    return float2(saturate(1.5 - beside / wide) * tail * tail + exp(-dot(from, from) * 2600) * step(way, 1) * 1.6, 0.02 * tail / (beside + 0.02) + hit * 2.2);
}

// The end of the world, over one boss or another: the sky boils in its colour, the air glows with it, and things fly about.
float4 ps_doom(float2 uv : TEXCOORD0) : COLOR {
    float3 lit = tex2D(Picture, uv).rgb;
    lit *= lit;
    float z = far(uv), how = Doom.w, kind = Omen.x, t = Omen.y;
    float3 ray = normalize(world(uv, 1)), tint = Doom.rgb * Doom.rgb;
    float open = smoothstep(40000, 110000, z);
    // Clouds on a low ceiling, that turn around the place straight above.
    float2 dome = ray.xy / max(ray.z + 0.20, 0.10);
    float r = length(dome), hole = kind == 2 ? 1 : 0, s, c;
    sincos((0.8 + 2.4 * hole) * how / (0.4 + r) + t * (0.03 + 0.05 * hole), s, c);
    float2 q = float2(dome.x * c - dome.y * s, dome.x * s + dome.y * c) * 1.25;
    float n = 0.52 * noise(q * 1.7 + t * 0.09) + 0.30 * noise(q * 4.1 - t * 0.15) + 0.18 * noise(q * 9.3 + t * 0.27);
    float veins = saturate(1 - abs(n - 0.5) * (15 - 6 * how));
    float3 cloud = tint * (0.03 + 0.26 * smoothstep(0.36, 0.76, n)) + tint * veins * veins * (0.65 + 0.35 * sin(t * 1.9 + n * 11)) * (0.25 + 1.2 * how);
    cloud += tint * (exp(-r * r * 5) * hole * 2.4 + 0.75 * exp(-abs(ray.z) * 6.5));
    lit = lerp(lit, cloud, open * saturate(how * 1.35) * 0.94);
    // The air between here and there, and everything in its light.
    float air = 1 - exp(-min(z, 45000) * (0.000010 + 0.000055 * how));
    lit = lerp(lit, tint * 0.26 + lit * (tint + 0.12), (1 - open) * air * how * 0.72);
    lit = lerp(lit, light(lit) * (tint * 1.7 + 0.16), 0.30 * how) * (1 - 0.20 * how);
    // Stones from the sky: always with some, and with all towards the end.
    float stones = kind == 3 ? 1 : saturate((how - 0.72) * 4);
    if (stones > 0.01 && z > 9000) {
        float2 m = stone(ray, 0, t) + stone(ray, 1, t) + (kind == 3 ? stone(ray, 2, t) + stone(ray, 3, t) : 0);
        lit += stones * (m.x * float3(3.2, 2.5, 1.7) + m.y * (tint * 1.6 + float3(0.5, 0.2, 0.05)) * (0.35 + 0.65 * open));
    }
    // What flies about: embers go up, ash comes down, poison hangs in the air. Near ones are large and fast.
    float flat = max(length(ray.xy), 0.2), turn = atan2(ray.y, ray.x), rise = kind == 5 ? -0.9 : kind == 4 ? 0.25 : 1.5, soft = kind == 5 || kind == 4 ? 1 : 0;
    [unroll] for (int k = 0; k < 4; k++) {
        float many = 7 + 6 * k;
        float2 g = float2(turn * many * 2 + t * (0.9 - 0.12 * k) * (0.6 + how) * (1 - 0.6 * soft), ray.z / flat * many - t * rise * (1 - 0.16 * k));
        g.x += 0.25 * sin(g.y * 1.7 + k * 2);
        float2 cell = whole2(g), h = hash2(cell + k * 41);
        float size = (0.028 + 0.045 * h.y) * (1 + 1.1 * soft), d = length(g - cell - 0.2 - 0.6 * h);
        float on = step(h.x * 7 - floor(h.x * 7), 0.10 + 0.42 * how) * step(260 + 420 * k, z) * smoothstep(0.12, 0.35, flat);
        float glows = saturate(1 - d / size);
        lit += on * (soft > 0 ? glows * (kind == 5 ? 0.10 + tint * 0.25 : tint * 0.9) : (glows * glows * 3.2 + 0.05 * exp(-d * 9)) * (tint * 1.4 + float3(0.35, 0.10, 0.02)) * (0.6 + 0.4 * sin(t * 9 + h.y * 40)));
    }
    // A blow lights everything up; and it closes in from the edges.
    lit += tint * Omen.z * (0.25 + 0.5 * open);
    float2 p = uv - 0.5;
    lit *= 1 - how * (0.55 + 0.12 * sin(t * 2.6)) * smoothstep(0.18, 0.62, dot(p, p) * 1.5);
    return float4(saturate(sqrt(max(lit, 0))), 1);
}

// Something flat that stands in the world (sprites.rs): fire, smoke, lightning, dust. Drawn over the picture, and hidden by whatever
// is before it; softly, so that nobody sees where it goes through the ground.
float4 High : register(c23);        // how much of it is space, the cosine and sine of how far the Earth reaches around, time
float4 Sun : register(c24);         // where the sun is; and whether there are pictures of all this
float4 Stands : register(c22);      // where the hero stands as seen from the camera, in the world's directions, and whether that is known

// Whether that part of the picture is the hero: nothing here is ever drawn over it, however near it burns.
float hero(float3 p) {
    p -= Stands.xyz;
    return Stands.w * (1 - smoothstep(95, 135, length(p.xy))) * smoothstep(5, 14, p.z) * step(p.z, 235);
}

struct Flat { float4 at : POSITION; float4 uv : TEXCOORD0; float4 colour : TEXCOORD1; float3 place : TEXCOORD2; float4 lies : TEXCOORD3; };

Flat vs_flat(float3 at : POSITION, float2 uv : TEXCOORD0, float3 how : TEXCOORD1, float4 colour : TEXCOORD2, float4 lies : TEXCOORD3) {
    Flat o;
    o.at = float4(at.x - Size.x * at.z, at.y + Size.y * at.z, at.z - 8, at.z);
    // Where on the sheet; how much it is painted, and how much it only adds light. How soft it is goes with its place.
    o.uv = float4(uv, how.yz);
    o.colour = colour;
    o.place = float3(at.xy * float2(0.5, -0.5) + 0.5 * at.z, at.z);
    // The colour's thickness carries the softness along: whole steps are the one, the rest the other.
    o.colour.a = floor(how.x) + min(colour.a, 0.98);
    o.lies = lies;
    return o;
}

// The same for what lies on the ground: it goes over kerbs and steps like paint. Where it is on the sheet are its corner and how large
// it is there; `lies`: its middle as seen from the camera, and how it is turned. How soft it is stands for how large it is.
float4 ps_lies(float4 uv : TEXCOORD0, float4 colour : TEXCOORD1, float3 place : TEXCOORD2, float4 lies : TEXCOORD3) : COLOR {
    float2 screen = place.xy / place.z;
    float half_ = max(floor(colour.a + 0.005), 1), there = saturate(colour.a - half_);
    float3 seen = world(screen, far(screen)), p = seen - lies.xyz;
    float s, c;
    sincos(lies.w, s, c);
    float2 q = float2(p.x * c - p.y * s, p.x * s + p.y * c) / half_;
    // Not up the walls, and not on who stands there.
    float on = 1 - smoothstep(0.03, 0.09, abs(p.z) / half_ * step(30, abs(p.z)));
    if (lies.w > 50) {
        // On a wall that looks that way.
        sincos(lies.w - 100, s, c);
        q = float2(p.y * c - p.x * s, -p.z) / half_;
        on = 1 - smoothstep(0.55, 0.85, abs(p.x * c + p.y * s) / half_);
    }
    on *= step(max(abs(q.x), abs(q.y)), 0.99) * (1 - hero(seen));
    float part = frac(uv.x * 1000) , side = part > 0.4 ? 0.5 : 0.25;
    float4 t = tex2Dlod(Picture, float4(floor(uv.xy * 1000 + 0.02) / 1000 + (q * 0.5 + 0.5) * side, 0, 0));
    float a = t.a * there * on, bright = light(t.rgb);
    float3 lit = lerp(t.rgb * colour.rgb, colour.rgb * bright * 1.9 + bright * bright * bright * 0.8, uv.z);
    return float4(lit * a, a * (1 - uv.w));
}

float4 ps_sprite(float4 uv : TEXCOORD0, float4 colour : TEXCOORD1, float3 place : TEXCOORD2) : COLOR {
    float4 c = tex2D(Picture, uv.xy);
    float soft = floor(colour.a + 0.005), there = saturate(colour.a - soft);
    float2 screen = place.xy / place.z;
    float z = far(screen);
    float a = c.a * there * saturate((z - place.z) / max(soft, 1)) * (1 - hero(world(screen, z)));
    float bright = light(c.rgb);
    float3 lit = lerp(c.rgb * colour.rgb, colour.rgb * bright * 1.9 + bright * bright * bright * 0.8, uv.z);
    return float4(lit * a, a * (1 - uv.w));
}

// What a Lantern makes (lantern.rs): solid, and out of light. `uv`: where on its face it is and how large that is; `lies`: which way it looks,
// and how far behind the line it is up to which the thing has appeared.
float4 Hard : register(c25);        // time, and how much of it only adds light

float4 ps_light(float4 uv : TEXCOORD0, float4 colour : TEXCOORD1, float3 place : TEXCOORD2, float4 lies : TEXCOORD3) : COLOR {
    float2 screen = place.xy / place.z;
    float z = far(screen);
    clip(min(z - place.z + 2, lies.w));
    float3 p = world(screen, place.z), ray = normalize(p), n = normalize(lies.xyz), at = p + At.xyz;
    float faces = saturate(-dot(n, ray)), rim = pow(1 - faces, 2.2);
    // Lines along its edges: bright, as wide as a finger, never thinner than a dot, and a glow beside them.
    float2 off = min(uv.xy, uv.zw - uv.xy);
    float edge = min(off.x, off.y), dot_ = 2 * place.z * View.w * Size.y, wide = max(1.3, dot_);
    float line_ = (1 - smoothstep(0.5 * wide, 1.5 * wide, edge)) * min(1, 2.2 / wide + 0.35), glows = exp(-max(edge, 0) / (5 + 2 * dot_));
    // Light runs up through it, and it is a little uneven inside, as if it were poured.
    float runs_ = pow(0.5 + 0.5 * sin(at.z * 0.085 - Hard.x * 7.5 + 1.3 * sin(at.x * 0.021 + at.y * 0.017 + Hard.x * 1.1)), 6);
    float uneven = 0.5 + 0.5 * sin(at.x * 0.061 + Hard.x * 1.7 + 2.1 * sin(at.y * 0.047 - Hard.x * 1.3)) * sin(at.z * 0.055 + at.y * 0.039 + Hard.x * 0.9);
    float shade = 0.5 + 0.5 * dot(n, normalize(float3(0.35, -0.45, 0.82)));
    float shine = pow(saturate(dot(reflect(ray, n), normalize(float3(0.35, -0.45, 0.82)))), 22);
    // Where it is just appearing it is white.
    float fresh = exp(-lies.w * 16);
    // It touches the ground, or a wall, with a line of light.
    float touches = 1 - smoothstep(0, 14, z - place.z);
    float much = 0.16 + 0.34 * shade * shade + 0.16 * uneven + 0.22 * runs_ + 0.60 * rim;
    float white = saturate(0.75 * line_ + 0.45 * shine + fresh + 0.12 * rim);
    float3 lit = colour.rgb * (much + 0.50 * glows + 1.1 * line_ + 0.7 * fresh + 0.5 * touches) + white * lerp(colour.rgb, 1, 0.72);
    float there = saturate(colour.a), a = there * saturate(0.60 + 0.25 * rim + line_ + fresh);
    return float4(lit * there, a * (1 - 0.35 * Hard.y));
}

// ---- the Speed Force (force.rs)
float4 Force : register(c25);       // how far the dome is closed, time, the light of that, how much of a blur the hero is
float4 Dome : register(c26);        // where it stands as seen from the camera, and how large it is
float4 Runs : register(c27);        // which way the hero runs, and how far it smears

// One picture of the hero further along: its colour, and how much of it is here.
float4 ghost(float2 uv, float much) {
    float3 c = tex2Dlod(Picture, float4(uv, 0, 0)).rgb;
    float2 in_ = step(0, uv) * step(uv, 1);
    float w = hero(world(uv, far(uv))) * much * in_.x * in_.y;
    return float4(c * c * w, w);
}

// The hero past the limit: drawn out behind itself, shaking sideways, and whiter the faster it is.
float4 ps_blur(float2 uv : TEXCOORD0) : COLOR {
    float3 c = tex2Dlod(Picture, float4(uv, 0, 0)).rgb, lit = c * c;
    float3 middle = Stands.xyz + float3(0, 0, 100), at = onto(middle);
    float2 back = onto(middle + Runs.xyz * Runs.w).xy - at.xy, side = float2(Right.x * Runs.y - Right.y * Runs.x, 0) * 26 / (View.z * max(at.z, 1));
    // Whoever runs straight away from the camera has nothing to be drawn out along but a little.
    back *= min(1, 0.30 / max(length(back), 1e-4));
    float shakes = sin(Force.y * 71) * 0.5 + 0.8;
    float4 sum = ghost(uv, 1.2);
    sum += ghost(uv + back * 0.09, 0.95) + ghost(uv + back * 0.19, 0.85) + ghost(uv + back * 0.30, 0.74) + ghost(uv + back * 0.42, 0.62);
    sum += ghost(uv + back * 0.55, 0.50) + ghost(uv + back * 0.69, 0.38) + ghost(uv + back * 0.84, 0.26) + ghost(uv + back, 0.15);
    sum += ghost(uv + side * shakes + back * 0.05, 0.40) + ghost(uv - side * shakes + back * 0.05, 0.40);
    float3 seen = sum.rgb / max(sum.w, 1e-3);
    float own = hero(world(uv, far(uv)));
    // Not over what stands before the hero.
    float on = saturate(sum.w * lerp(0.62, 0.30, own)) * Force.w * step(at.z - 160, far(uv));
    float white = Force.w * lerp(0.42, 0.16, own);
    lit = lerp(lit, lerp(seen, light(seen) * float3(1.5, 1.6, 1.8) + 0.10, white), on);
    return float4(saturate(sqrt(lit)), 1);
}

float4 Wide : register(c28);        // how much more the picture shows; how far the sonic boom has come (0 to 1), whether there is one
float4 From : register(c29);        // where in the picture that comes from

// The view opens: more of the world in the middle, stretched at the edges. And a sonic boom, whose air bends the light.
float4 ps_boom(float2 uv : TEXCOORD0) : COLOR {
    float2 p = uv * 2 - 1, free = 1 - p * p;
    float2 at = (p * (1 + Wide.x * free.x * free.y)) * 0.5 + 0.5;
    float2 shape = float2(Size.z * Size.y, 1), d = (uv - From.xy) * shape;
    float r = length(d), left = 1 - Wide.y, kick = Wide.z * left * left * left;
    float edge = (r - 0.06 - 1.55 * Wide.y) / (0.035 + 0.10 * Wide.y);
    float ring = Wide.z * left * exp(-edge * edge);
    float2 out_ = d / max(r, 1e-3) / shape;
    at -= out_ * ring * 0.055 * free.x * free.y;
    // For a moment everything flies outwards.
    float2 smear = (From.xy - at) * 0.13 * kick, part = out_ * ring * 0.006;
    float3 sum = 0;
    for (int i = 0; i < 7; i++) {
        float2 one = at + smear * (i / 6.0);
        float3 c = float3(tex2Dlod(Picture, float4(saturate(one + part), 0, 0)).r, tex2Dlod(Picture, float4(saturate(one), 0, 0)).g, tex2Dlod(Picture, float4(saturate(one - part), 0, 0)).b);
        sum += c * c;
    }
    float3 lit = sum / 7;
    lit += ring * ring * float3(0.20, 0.24, 0.30) + kick * kick * float3(0.30, 0.34, 0.40) * exp(-r * r * 5);
    return float4(saturate(sqrt(lit)), 1);
}

// Fire as light: from black over deep red and orange to white.
float3 heat(float h) { return h * float3(1.30, 0.085, 0.004) + h * h * float3(1.10, 0.50, 0.012) + h * h * h * float3(0.30, 0.62, 0.13); }

// Panes with ribs between them: how far the nearest rib is, and a number of its own for each.
float2 panes(float2 p) {
    float2 i = whole2(p), f = p - i;
    float one = 9, two = 9, own = 0;
    for (int n = 0; n < 9; n++) {
        float2 g = float2(n - 3 * floor(n / 3.0) - 1, floor(n / 3.0) - 1), h = hash2(i + g), d = g + 0.14 + 0.72 * h - f;
        float l = dot(d, d), nearer = step(l, one);
        two = lerp(min(two, l), one, nearer);
        own = lerp(own, h.y, nearer);
        one = min(one, l);
    }
    return float2(sqrt(two) - sqrt(one), own);
}

// Inside the Speed Force: everything but the hero goes. A dome of lightning stands around it, a net of bolts over its whole wall; behind
// that is the open cosmos, clouds of violet and ember and stars that rush past, and a white light ahead with streaks and sparks out of it.
// Below, a floor like dark glass with fire in its cracks, and the dome in it as in a mirror.
float4 ps_force(float2 uv : TEXCOORD0) : COLOR {
    float3 c = tex2Dlod(Picture, float4(uv, 0, 0)).rgb, lit = c * c;
    float t = Force.y, z = far(uv);
    float3 flat_ = world(uv, 1), ray = normalize(flat_), from = -Dome.xyz;
    from.z = max(from.z, 6);
    float2 ahead = normalize(Runs.xy + float2(1e-4, 0));
    // Out through the ball around the hero; seen from outside, into it.
    float b = dot(from, ray), d = b * b - dot(from, from) + Dome.w * Dome.w, root = sqrt(max(d, 0));
    float within_ = step(dot(from, from), Dome.w * Dome.w);
    float way = lerp(-b - root, -b + root, within_), is = step(0, d) * step(0, way);
    // Whoever looks down sees the floor, and in that the dome.
    float down = from.z / max(-ray.z, 1e-4), low = step(down, way) * within_;
    float2 g = (from + ray * min(down, 6000)).xy;
    float3 n = (from + ray * way) / Dome.w;
    float3 deepest = float3(g / Dome.w, 0) + float3(ray.xy, -ray.z) * (1 - saturate(length(g) / Dome.w));
    n = lerp(n, normalize(deepest + float3(0, 0, 0.02)), low);
    // The place on the ball: how far from the light, and which way around it; straight up is 0.
    float along = clamp(dot(n.xy, ahead), -0.9995, 0.9995), around = atan2(n.y * ahead.x - n.x * ahead.y, n.z + 1e-4);
    float off = acos(along), deep = 0.5 * log((1 + along) / (1 - along));
    float core = exp(-off * off * 24), wide = exp(-off * 2.0), end = smoothstep(0.14, 0.55, off);
    // The cosmos: great clouds that drift by, dark between them.
    float2 q = float2(around * 1.15, deep * 0.95 + t * 0.62);
    float bend = noise(q * 1.3 + 7), veil = noise(q * 1.7 + bend * 1.9 + 21), fine = noise(q * float2(5.2, 3.4) + bend * 4 + 3);
    float cloud = smoothstep(0.34, 0.86, veil * 0.72 + fine * 0.28), tone = smoothstep(0.36, 0.80, noise(q * 0.8 + 43));
    float3 space = lerp(float3(0.010, 0.005, 0.040), lerp(float3(0.20, 0.030, 0.52), float3(0.92, 0.115, 0.045), tone), cloud * cloud * 0.92);
    space += pow(saturate(1 - abs(veil - 0.62) * 7), 3) * lerp(float3(0.16, 0.22, 0.85), float3(1.0, 0.36, 0.05), tone) * 0.55;
    space += float3(0.80, 0.15, 0.05) * wide * wide * 0.62;
    // Stars, near and far ones, drawn out by the speed.
    float2 s = float2(around * 40, deep * 8 + t * 17), cell = whole2(s), chance = hash2(cell);
    float star = step(0.74, chance.x) * saturate(1 - length((s - cell - 0.25 - 0.5 * chance.yx) * float2(1, 0.5)) * 5.0) * end;
    s = float2(around * 83 + 17, deep * 21 + t * 9); cell = whole2(s); float2 other = hash2(cell);
    float dust = step(0.66, other.x) * saturate(1 - length(s - cell - 0.25 - 0.5 * other.yx) * 4.6) * end;
    space += star * star * lerp(float3(3.6, 2.4, 1.1), float3(1.9, 2.5, 4.4), step(0.5, chance.y)) + dust * dust * 1.1 * lerp(float3(1.0, 0.75, 0.7), float3(0.7, 0.8, 1.3), other.y);
    // Streaks out of the light.
    float line_ = smoothstep(0.64, 0.96, noise(float2(around * 21, deep * 0.9 + t * 7.2))) * 0.8 + smoothstep(0.72, 0.97, noise(float2(around * 57 + 9, deep * 0.6 + t * 10.1)));
    space += line_ * (0.05 + 0.85 * wide) * float3(1.30, 0.66, 0.22) * end;
    // The dome itself: a net of lightning over all of its wall, that stands around the hero and jumps from shape to shape.
    float beat = whole(t * 9);
    float2 m = float2(around * 2.3, off * 2.9);
    float2 jag = float2(noise(m * 5.0 + beat * 3.7), noise(m * 5.0 + beat * 5.3 + 50)) - 0.5, jig = float2(noise(m * 14 + beat * 7.1 + 9), noise(m * 14 + beat * 2.3 + 77)) - 0.5;
    float2 net = panes(m + jag * 0.17 + jig * 0.085 + float2(0, t * 0.35));
    float thin = saturate(1 - net.x * 22), glow = saturate(1 - net.x * 4.2);
    // Light runs along it, from the front to the back and round again.
    float runs = 0.55 + 0.45 * sin(off * 5.0 - t * 9.0 + net.y * 6.28), blinks = 0.75 + 0.25 * step(0.35, hash(beat + whole(net.y * 40)));
    float bolt = (thin * thin * 2.6 + glow * glow * 0.42) * (0.45 + runs) * blinks;
    // It is thicker where one looks along it: at its foot.
    float foot = exp(-abs(n.z) * 9);
    float3 shell = bolt * lerp(float3(1.35, 0.62, 0.16), float3(1.6, 1.35, 1.0), thin * thin) + foot * float3(0.95, 0.30, 0.05) * (0.55 + 0.45 * runs);
    float3 wall = space + shell + core * float3(3.6, 3.1, 2.3);
    // The floor: dark, with the dome in it, and cracks full of fire that stream past.
    float2 f = float2(dot(g, ahead), g.y * ahead.x - g.x * ahead.y);
    float2 u = float2(f.x * 0.0026 + t * 13.0, f.y * 0.0068);
    float drift = noise(u * float2(0.7, 0.5) + 5), stream = noise(u + float2(0, drift * 1.8)) * 0.6 + noise(u * float2(2.1, 3.6) + 17) * 0.4;
    float glint = 1 - abs(2 * noise(u * float2(0.8, 1.7) + drift * 2 + 53) - 1);
    glint *= glint; glint *= glint; glint *= glint; glint *= glint;
    float reach = saturate(length(g) / Dome.w), facing = saturate(f.x / Dome.w);
    float3 floor_ = lerp(float3(0.012, 0.003, 0.018), float3(0.16, 0.020, 0.030), smoothstep(0.25, 0.85, stream)) + heat(glint * (0.24 + 0.50 * facing));
    floor_ += min(wall, 1.6) * (0.10 + 0.34 * reach * reach);
    floor_ += exp(-abs(f.y) / (90 + 0.35 * abs(f.x))) * facing * facing * float3(1.4, 0.72, 0.28);
    // Where the dome stands on it there is a ring of light.
    float ring = exp(-abs(length(g) / Dome.w - 0.975) * 60);
    floor_ += ring * float3(2.4, 1.35, 0.50) * (0.6 + 0.4 * runs);
    float3 there_ = lerp(wall, floor_, low);
    // As it opens and closes one stands outside, before a ball of light.
    float rim = (1 - within_) * (0.22 + 1.9 * pow(1 - saturate(abs(dot(n, ray))), 2)) + within_ * 0.5 * (1 - Force.x);
    there_ += rim * float3(1.35, 0.60, 0.18);
    // From outside whatever stands before it stays before it.
    float hides = lerp(step(way * dot(ray, Ahead.xyz), z), 1, within_);
    float who = hero(world(uv, z)), on = is * hides * smoothstep(0, 0.012, Force.x);
    lit = lerp(lit, there_, on * (1 - who));
    // The hero is lit by all that.
    lit = lerp(lit, lit * float3(1.30, 0.90, 0.78) + float3(0.034, 0.010, 0.016), who * saturate(Force.x * 3));
    float2 p = (uv - 0.5) * float2(Size.z * Size.y, 1);
    lit += Force.z * Force.z * (float3(1.5, 1.15, 0.72) + 0.8 * exp(-dot(p, p) * 5));
    return float4(saturate(sqrt(max(lit, 0))), 1);
}

// What a mirror sees that way, out in a city: the sky, the pale rim over the houses, the street below. `day`: 0 at night to 1.
float3 mirrored(float3 r, float day) {
    float up = saturate(r.z), down = saturate(-r.z);
    float3 sky = lerp(float3(0.80, 0.86, 0.95), float3(0.16, 0.34, 0.74), pow(up, 0.55)), dark = lerp(float3(0.13, 0.15, 0.27), float3(0.012, 0.020, 0.060), pow(up, 0.5));
    float3 street = lerp(float3(0.40, 0.37, 0.34), float3(0.13, 0.12, 0.12), pow(down, 0.6)), wet = lerp(float3(0.07, 0.075, 0.11), float3(0.012, 0.013, 0.020), pow(down, 0.6));
    // Houses stand around: a broken dark line where the sky ends, with lights in it at night.
    float a = atan2(r.y, r.x) * 9, edge = 0.05 + 0.11 * frac(sin(floor(a) * 12.9898) * 43758.5453);
    float house = smoothstep(edge + 0.02, edge, r.z) * smoothstep(-0.10, -0.02, r.z);
    float3 lit = lerp(lerp(dark, sky, day), lerp(wet, street, day), smoothstep(0.02, -0.04, r.z));
    lit = lerp(lit, lerp(float3(0.030, 0.034, 0.055), float3(0.20, 0.23, 0.29), day), house * 0.85);
    float window = step(0.72, frac(sin(dot(floor(float2(a * 5, r.z * 90)), float2(78.233, 12.989))) * 43758.5453));
    return lit + house * window * (1 - day) * float3(1.1, 0.75, 0.38);
}

// A surfboard of polished silver (board.rs). Where its surface looks comes with the corners, how light it is with the colour.
float4 ps_board(float4 uv : TEXCOORD0, float4 colour : TEXCOORD1, float3 place : TEXCOORD2, float4 lies : TEXCOORD3) : COLOR {
    float2 screen = place.xy / place.z;
    clip(far(screen) - place.z + 2);
    float day = colour.r;
    float3 n = normalize(lies.xyz), ray = normalize(world(screen, 1)), r = reflect(ray, n);
    float faces = saturate(-dot(n, ray));
    float3 lit = mirrored(r, day) * lerp(float3(0.80, 0.84, 0.90), 1, pow(1 - faces, 4));
    // Metal isn't glass: a little of what is all around is in it everywhere.
    lit = lerp(lit, lerp(float3(0.030, 0.036, 0.070), float3(0.44, 0.48, 0.55), day) * (0.65 + 0.35 * n.z), 0.22);
    // The sun, or the moon.
    float3 sun = normalize(float3(0.45, -0.55, 0.70));
    lit += lerp(float3(0.25, 0.30, 0.45), float3(3.2, 2.9, 2.4), day) * pow(saturate(dot(r, sun)), 260) + lerp(0.05, 0.28, day) * pow(saturate(dot(r, sun)), 18);
    // A line down its middle, as a board has one, and light that runs along its edge.
    lit += (0.10 + 0.35 * (1 - day)) * float3(0.55, 0.75, 1.0) * pow(1 - faces, 3);
    return float4(sqrt(saturate(lit)), 1);
}

// A web (webs.rs): a flat band that always faces the camera, made round here. uv.x goes across it and uv.y along, in meters; uv.z: the line, the
// thread around it, or the splash on a wall.
float4 ps_web(float4 uv : TEXCOORD0, float4 colour : TEXCOORD1, float3 place : TEXCOORD2, float4 lies : TEXCOORD3) : COLOR {
    float2 screen = place.xy / place.z;
    clip(far(screen) - place.z + 3 + place.z * 0.0008);
    float day = Hard.x, across = clamp(uv.x, -1, 1);
    float3 ray = normalize(world(screen, 1)), side = normalize(lies.xyz);
    float3 n = normalize(side * across - normalize(ray - side * dot(ray, side)) * sqrt(saturate(1 - across * across)));
    float3 sun = normalize(float3(0.45, -0.55, 0.70));
    float3 above = lerp(float3(0.20, 0.23, 0.33), float3(0.66, 0.70, 0.78), day), below = lerp(float3(0.10, 0.10, 0.12), float3(0.36, 0.36, 0.37), day);
    float3 falls = lerp(below, above, 0.5 + 0.5 * n.z) + lerp(float3(0.10, 0.10, 0.12), float3(0.62, 0.58, 0.50), day) * saturate(dot(n, sun));
    // Threads that are twisted into each other; from far away one sees only that it is white.
    float twist = 0.5 + 0.5 * sin(uv.y * 130 + across * 2.6), near = 1 - smoothstep(300, 1100, place.z);
    float3 lit = float3(0.95, 0.97, 1.0) * falls * lerp(1, 0.72 + 0.40 * twist, near);
    lit += pow(saturate(dot(reflect(ray, n), sun)), 30) * lerp(0.12, 0.8, day);
    float there = saturate(colour.a) * smoothstep(1, 0.62, abs(across)) * lerp(1, 0.9, step(0.5, uv.z));
    return float4(sqrt(saturate(lit)) * there, there);
}

// A street, a walk or a lawn of DCUO's own pictures: where on it one is, in cm (x, and y across or up it). Which picture is there comes with Hard.y.
float3 street(float what, float2 p) {
    float2 dx = ddx(p), dy = ddy(p);
    if (what > 20.5 && what < 21.5) { p = p.yx; dx = dx.yx; dy = dy.yx; }
    if (what < 21.5) {
        // Two lanes of its four, with one line between them.
        float2 by = float2(0.0006, 1 / 415.0);
        return tex2Dgrad(Picture, float2(0.033 + p.y * by.x, p.x * by.y), dx.yx * by, dy.yx * by).rgb;
    }
    if (what < 22.5) {
        float2 by = float2(0.0006, 1 / 415.0);
        float fold = abs(frac(p.y / 800) * 2 - 1);
        return tex2Dgrad(Picture, float2(0.05 + 0.23 * fold, p.x * by.y), dx.yx * by, dy.yx * by).rgb;
    }
    if (what < 23.5) {
        // Of that picture only the stone of the curb.
        return tex2Dgrad(Picture, float2((p.x + p.y) / 260, 0.515 + 0.03 * frac(min(p.x, p.y) / 30)), dx / 260, dy / 260).rgb;
    }
    if (what < 24.5) return tex2Dgrad(Picture, p / 130, dx / 130, dy / 130).rgb;
    if (what < 25.5) return tex2Dgrad(Picture, float2(0.16, 0.14) + 0.82 * frac(p / 330), dx / 400, dy / 400).rgb;
    if (what < 26.5) {
        // Twice, in different sizes, or one sees how it repeats.
        float3 near = tex2Dgrad(Picture, p / 330, dx / 330, dy / 330).rgb, wide = tex2Dgrad(Picture, p.yx / 1270, dx.yx / 1270, dy.yx / 1270).rgb;
        return near * (0.45 + 1.1 * wide.g) * (0.62 + 0.30 * noise(p * 0.0021)) * float3(0.92, 0.88, 0.80);
    }
    if (what < 27.5) return tex2Dgrad(Picture, float2(p.x / 300, 0.98 - frac(p.y / 300) * 0.55), dx / 300, dy / 300).rgb;
    if (what < 28.5) { p = p.yx; dx = dx.yx; dy = dy.yx; }
    return tex2Dgrad(Picture, float2(p.x / 240, 0.03 + 0.44 * saturate(p.y / 280)), dx / 400, dy / 400).rgb;
}

float4 Bulb[8] : register(c32);     // lamps of ours near by, as seen from the camera; how bright
float4 Tint[8] : register(c48);     // and their color

// What the lamps of a room give a place: its light, and in `back` what a surface of that roughness throws to the eye.
float3 lamplight(float3 on, float3 n, float3 v, float rough, const int MANY, out float3 back) {
    float3 sum = 0;
    back = 0;
    [loop] for (int i = 0; i < MANY; i++) {
        float3 to = Bulb[i].xyz - on;
        float d2 = dot(to, to);
        to /= sqrt(max(d2, 1));
        float3 falls = Tint[i].rgb * Bulb[i].w / (1 + d2 / 62000);
        sum += falls * saturate(dot(n, to) * 0.80 + 0.20);
        back += falls * min(shines(n, to, v, rough), 6);
    }
    return sum;
}

// What players built (scene.rs): what it is made of comes with the corners (uv.z), and where on it one is, in cm; its color; where it looks; and
// whether the lamps of a room light it (uv.w).
Both ps_built(float4 uv : TEXCOORD0, float4 colour : TEXCOORD1, float3 place : TEXCOORD2, float4 lies : TEXCOORD3) {
    float2 screen = place.xy / place.z;
    float z = far(screen), what = floor(uv.z + 0.5), day = Hard.x;
    clip(z - place.z + 2 + place.z * 0.0006);
    float3 n = normalize(lies.xyz), ray = normalize(world(screen, 1)), r = reflect(ray, n);
    float3 sun = normalize(float3(0.45, -0.55, 0.70)), c = colour.rgb;
    float3 above = lerp(float3(0.075, 0.082, 0.125), float3(0.52, 0.58, 0.68), day), below = lerp(float3(0.04, 0.036, 0.04), float3(0.22, 0.21, 0.20), day), direct = lerp(float3(0.06, 0.055, 0.045), float3(1.05, 0.97, 0.84), day);
    float3 falls = lerp(below, above, 0.5 + 0.5 * n.z) + direct * saturate(dot(n, sun)) + (1 - day) * float3(0.20, 0.15, 0.08) * saturate(0.4 + 0.6 * n.z);
    falls = lerp(falls, float3(0.72, 0.66, 0.56) * (0.62 + 0.25 * n.z + 0.16 * n.x + 0.08 * n.y), uv.w);
    if (uv.w < 0.5 && day < 0.98) {
        float3 glints;
        falls += (1 - day) * (float3(0.055, 0.085, 0.16) * (0.35 + 0.65 * saturate(n.z)) + lamplight(world(screen, place.z), n, -ray, 0.6, 8, glints) * 0.9);
    }
    float fresnel = 0.04 + 0.5 * pow(1 - saturate(-dot(n, ray)), 5), shine = pow(saturate(dot(r, sun)), 60) * lerp(0.1, 0.9, day) * (1 - uv.w);
    float3 mirror = mirrored(r, day) * lerp(1, 0.35, uv.w);
    // Farther away what is fine fades into one color.
    float fine = saturate(1.6 - place.z / 2600);
    float2 p = uv.xy;
    float grain = noise(p * 0.11) * 0.6 + noise(p * 0.5) * 0.4;
    float3 lit;
    if (what < 0.5) {
        lit = c * falls + mirror * fresnel + shine * 0.6;
    } else if (what < 1.5) {
        lit = c * falls * (1 - 0.10 * fine * grain);
    } else if (what < 2.5) {
        float row = floor(p.y / 8), x = p.x / 22 + 0.5 * frac(row * 0.5) * 2;
        float mortar = saturate(step(0.9, frac(p.y / 8)) + step(0.95, frac(x)));
        lit = lerp(c * (0.78 + 0.4 * hash(row * 31 + floor(x))), float3(0.42, 0.40, 0.37), mortar * fine) * falls;
    } else if (what < 3.5) {
        float board = frac(p.y / 18);
        lit = c * falls * (1 - fine * 0.35 * smoothstep(0.82, 1, board)) * (0.96 + 0.06 * board);
    } else if (what < 4.5) {
        float row = floor(p.y / 24), x = p.x / 30 + 0.5 * frac(row * 0.5) * 2;
        lit = c * falls * (0.72 + 0.45 * hash(row * 17 + floor(x))) * (1 - 0.45 * fine * step(0.88, frac(p.y / 24)));
    } else if (what < 5.5) {
        float plank = floor(p.y / 20), vein = noise(float2(p.x * 0.02 + plank * 7, p.y * 0.35));
        lit = c * falls * (0.82 + 0.3 * vein * fine) * (1 - 0.4 * fine * step(0.95, frac(p.y / 20))) + mirror * fresnel * 0.25;
    } else if (what < 6.5) {
        float2 tile = frac(p / 50);
        float2 which = floor(p / 50);
        lit = lerp(c * (frac((which.x + which.y) * 0.5) > 0.25 ? 0.82 : 1), float3(0.3, 0.3, 0.3), fine * saturate(step(0.97, tile.x) + step(0.97, tile.y))) * falls + mirror * fresnel * 0.6;
    } else if (what < 7.5) {
        lit = c * falls * (0.6 + 0.8 * noise(p * 0.16));
    } else if (what < 8.5) {
        lit = c * falls * (0.85 + 0.25 * grain * fine);
    } else if (what < 9.5) {
        // By night somebody has light in there.
        lit = float3(0.012, 0.016, 0.02) + c * 0.30 * falls + mirror * (0.16 + fresnel) + shine + (1 - day) * (1 - uv.w) * float3(0.42, 0.30, 0.15);
    } else if (what < 10.5) {
        lit = c * lerp(1.9, 1.15, day) + 0.05;
    } else if (what < 11.5) {
        // Goods side by side.
        float x = floor(p.x / 9), seed = hash(x * 13 + floor(p.y / 40) * 7);
        float3 label = 0.5 + 0.5 * cos(6.283 * (seed * 3 + float3(0, 0.33, 0.67)));
        float tall = frac(p.y / 40) < 0.62 + 0.3 * frac(seed * 7);
        lit = lerp(float3(0.03, 0.03, 0.03), c * (0.15 + 0.6 * label) * falls, tall * step(0.08, frac(p.x / 9)));
    } else if (what > 19.5 && Hard.y > 0.5) {
        lit = street(what, p) * falls * 1.12;
    } else if (what > 19.5) {
        lit = c * falls * (0.9 + 0.15 * grain * fine);
    } else if (what < 12.5) {
        lit = c * falls * (0.86 + 0.2 * noise(p * 0.8) * fine);
    } else {
        lit = uv.x > 0.64 ? float3(0.014, 0.014, 0.015) * falls * 1.4 : float3(0.32, 0.33, 0.35) * falls + mirror * 0.07;
    }
    return both(float4(lit, 1), place.z);
}

// What others made, with pictures on it (models.rs): it stays on the card, and three rows bring it before the camera, three more turn where it looks.
float4 Made : register(c26);        // whether it has a picture, whether that has holes, whether it is glass, how bright (less than 0: it stands in a room)
float4 Feet[4] : register(c27);     // where the nearest heroes stand, as seen from the camera; whether there is one

float4 Axles : register(c13);      // the wheels (vertex shader): how far ahead the front ones and the rear ones are, how large, how far beside the middle they begin
float4 Rolls : register(c14);       // how far they have turned: sine and cosine
struct Whole { float4 at : POSITION; float4 uv : TEXCOORD0; float4 colour : TEXCOORD1; float3 place : TEXCOORD2; float4 lies : TEXCOORD3; float3 own : TEXCOORD4; };

Whole vs_model(float3 at : POSITION, float4 looks : TEXCOORD1, float2 uv : TEXCOORD0, float4 ink : TEXCOORD2) {
    Whole o;
    o.own = at;
    float3 n = looks.xyz * 2.0078 - 1.0078;
    float axle = at.x > 0.5 * (Axles.x + Axles.y) ? Axles.x : Axles.y;
    float2 spoke = float2(at.x - axle, at.z - Axles.z);
    if (abs(at.y) > Axles.w && dot(spoke, spoke) < (Axles.z + 0.7) * (Axles.z + 0.7)) {
        at.xz = float2(axle, Axles.z) + float2(spoke.x * Rolls.y + spoke.y * Rolls.x, spoke.y * Rolls.y - spoke.x * Rolls.x);
        n.xz = float2(n.x * Rolls.y + n.z * Rolls.x, n.z * Rolls.y - n.x * Rolls.x);
    }
    float4 p = float4(at, 1);
    float3 v = float3(dot(p, Right), dot(p, Up), dot(p, Ahead));
    o.at = float4(v.x - Size.x * v.z, v.y + Size.y * v.z, v.z - 8, v.z);
    // How open it is there: how much of the sky is seen from it.
    o.uv = float4(uv, 0, looks.w);
    o.colour = ink;
    o.place = float3(v.xy * float2(0.5, -0.5) + 0.5 * v.z, v.z);
    o.lies = float4(dot(n, Stands.xyz), dot(n, High.xyz), dot(n, Sun.xyz), 0);
    return o;
}

float4 Skin : register(c31);        // how rough it is, how much of a metal, whether it has a picture of that, whether its light is painted on already
float4 Level : register(c9);         // in a room: how high the floor is over the camera, how much it mirrors, whether there is a picture of what it mirrors
// The light in a room: what walls, floor and ceiling throw around, and its lamps. `open`: how much room is around that place.
float3 roomlight(float3 on, float3 n, float3 v, float open, float rough, const int MANY, out float3 back) {
    float3 lamps = lamplight(on, n, v, rough, MANY, back), all = lerp(float3(0.30, 0.27, 0.235), float3(0.40, 0.385, 0.36), 0.5 - 0.5 * n.z) * (0.92 + 0.08 * n.x + 0.05 * n.y);
    lamps = lamps / (1 + 0.42 * dot(lamps, 0.3333));
    return all * lerp(0.55, 1.12, sqrt(open)) + lamps * 0.86 * lerp(0.75, 1, sqrt(open));
}

float4 Soak : register(c57);        // how wet it is outside, how hard it rains, time, what moves: how fast
float4 Wore : register(c58);         // what color it was painted in, and whether it has another one now
float4 Worn : register(c59);         // that, and how much of it is there
Both ps_model(float4 uv : TEXCOORD0, float4 colour : TEXCOORD1, float3 place : TEXCOORD2, float4 lies : TEXCOORD3, float3 own_ : TEXCOORD4) {
    float2 screen = place.xy / place.z;
    float z = far(screen), day = Hard.x, open = saturate(uv.w);
    clip(z - place.z + 2 + place.z * 0.0006);
    // The camera stands behind this wall: what is between it and the hero goes, but not the floor.
    float3 on = world(screen, place.z);
    clip(max(place.z - Hard.y, Feet[0].z + 35 - on.z));
    float4 t = lerp(1, tex2D(Picture, uv.xy), Made.x);
    clip(t.a - 0.45 * Made.y);
    // It comes and goes dot by dot.
    clip(Worn.w - 0.02 - 0.96 * frac(52.9829189 * frac(dot(floor(screen * Size.zw), float2(0.06711056, 0.00583715)))));
    if (Wore.w > 0.5) {
        // Painted over, where it was painted: the same color, lighter or darker.
        float3 skin = t.rgb * colour.rgb;
        float much = light(skin) / light(Wore.rgb), alike = saturate(1.9 - 5.5 * length(skin / max(light(skin), 0.02) - Wore.rgb / light(Wore.rgb))) * smoothstep(0.30, 0.55, much) * (1 - smoothstep(1.5, 1.9, much));
        t.rgb = lerp(t.rgb, Worn.rgb * clamp(much, 0.4, 1.25) / max(colour.rgb, 0.02), alike);
    }
    if (Wore.w < 0) {
        // Broken, or nearly: cracks that run over it, with soot and dust around them.
        float2 g = float2(own_.x + own_.y * 0.93, own_.z + own_.y * 0.21 - own_.x * 0.17);
        float bend = noise(g * 0.021) * 34, a = noise(g * 0.0125 + bend * 0.02), b = noise((g + bend) * 0.034 + 9);
        float line_ = max(1 - abs(a - 0.5) * 15, 0.85 - abs(b - 0.5) * 13) + 0.25 * noise(g * 0.3) - 0.2, soot = noise(g * 0.006 + 3);
        float deep = smoothstep(0.35, 0.75, line_) * saturate(-Wore.w * 1.2);
        t.rgb = lerp(t.rgb, dot(t.rgb, 0.333) * float3(1.02, 0.97, 0.90), 0.35 * -Wore.w) * (1 - 0.42 * soot * -Wore.w) * (1 - 0.86 * deep);
    }
    float3 ray = normalize(on), n = normalize(lies.xyz);
    // Both sides of it are seen.
    n = dot(n, ray) > 0 ? -n : n;
    float3 m = n;
    float rough = Skin.x, metal = Skin.y;
    if (Skin.z > 0.5) {
        // Its bumps. Which way its picture lies on it says how both change from one dot to the next.
        float4 feels = tex2D(Shade, uv.xy);
        float2 tilt = feels.ag * 2 - 1, ux = ddx(uv.xy), uy = ddy(uv.xy);
        float3 a = cross(ddy(on), n), b = cross(n, ddx(on)), along = a * ux.x + b * uy.x, down = a * ux.y + b * uy.y;
        float even = rsqrt(max(max(dot(along, along), dot(down, down)), 1e-14));
        m = normalize((along * tilt.x - down * tilt.y) * even + n * sqrt(saturate(1 - dot(tilt, tilt))) + n * 0.05);
        rough *= feels.r;
        metal *= feels.b;
    }
    // Far away many bumps share one dot.
    rough = clamp(lerp(rough, 1, 0.5 * saturate(place.z / 7000)), 0.16, 1);
    float wet = Soak.x * (1 - step(Made.w, 0)) * smoothstep(0.05, 0.35, open), beads = 0;
    if (wet > 0.02) {
        // Rain on it: a film of water, drops that stand on it, and others that run down its sides. They belong to the thing and go where it goes.
        float close = saturate(1.3 - place.z / 2200), steep = 1 - smoothstep(0.35, 0.80, abs(n.z));
        if (close > 0.01) {
            float2 g = abs(n.z) > 0.7 ? own_.xy : float2(abs(dot(ddx(own_), ddx(own_))) > 0 ? own_.x + own_.y * 1.37 : 0, own_.z);
            float wander = noise(g * 0.045) * 8 + noise(g * 0.13 + 7) * 2.5, slow = Soak.z * 0.30 * lerp(0.15, 1, Soak.y);
            float a = noise(float2((g.x + wander) * 0.26, g.y * 0.016 + slow)), a1 = noise(float2((g.x + 0.9 + wander) * 0.26, g.y * 0.016 + slow));
            beads = smoothstep(0.60, 0.86, a) * steep * close;
            float2 bent = float2((a - a1) * 1.3 * beads, 0);
            float3 across = normalize(cross(n, float3(0.01, 0, 1)));
            m = normalize(m + (across * bent.x + cross(across, n) * bent.y) * 0.55 * close);
        }
        metal *= 1 - 0.5 * wet;
        rough = clamp(lerp(rough, 0.20, 0.72 * wet), 0.16, 1);
        t.rgb *= 1 - 0.28 * wet;
    }
    float3 r = reflect(ray, m), sun = normalize(float3(0.45, -0.55, 0.70)), c = t.rgb * colour.rgb, back = 0, falls;
    float3 above = lerp(float3(0.085, 0.11, 0.185), float3(0.52, 0.58, 0.68), day), below = lerp(float3(0.045, 0.05, 0.07), float3(0.24, 0.23, 0.22), day), direct = lerp(float3(0.10, 0.14, 0.25), float3(1.05, 0.97, 0.84), day) * (1 - 0.6 * Soak.y);
    float room = step(Made.w, 0), out_ = smoothstep(0.02, 0.30, open) * (1 - room), bright = abs(Made.w), faces = saturate(-dot(m, ray));
    float3 around;
    if (room > 0.5) {
        falls = roomlight(on, m, -ray, open, rough, 8, back);
        // Where its maker painted the light on, ours only plays on it.
        falls = lerp(falls, 0.86 + 0.20 * falls, Skin.w);
        back *= 1 - 0.5 * Skin.w;
        around = lerp(float3(0.20, 0.17, 0.14), float3(0.62, 0.56, 0.48), saturate(r.z * 0.7 + 0.45)) * lerp(0.5, 1, open);
    } else {
        falls = (lerp(below, above, 0.5 + 0.5 * m.z) + (1 - day) * float3(0.20, 0.15, 0.08) * saturate(0.4 + 0.6 * m.z)) * (0.35 + 0.65 * open) + direct * saturate(dot(m, sun)) * out_;
        // In a house there are lamps, and by day what comes in through its windows.
        float3 glints, lamps = roomlight(on, m, -ray, open, rough, 8, glints);
        float3 inside = lerp(lamps, lamps * 0.75 + float3(0.20, 0.22, 0.25), day);
        falls += lerp(max(lamps - 0.30, 0) * (1 - day), inside, 1 - out_);
        back = glints * lerp(1, 1 - 0.8 * day, out_) + direct * min(shines(m, sun, -ray, rough), 8) * out_ * 1.1;
        around = mirrored(r, day) * lerp(0.30, 1, out_);
    }
    // Whoever stands there takes some of the light away from the floor.
    for (int k = 0; k < 4; k++) {
        float3 off = on - Feet[k].xyz;
        falls *= 1 - Feet[k].w * 0.62 * saturate(n.z * 2 - 0.9) * exp(-dot(off.xy, off.xy) / 2600) * saturate(1 - abs(off.z) / 160);
    }
    if (Made.z > 0.5) {
        // Glass: one sees through it, and the sky in it.
        float pane = 0.03 + 0.4 * pow(1 - faces, 5), shine = pow(saturate(dot(r, sun)), 60) * lerp(0.1, 0.9, day) * out_;
        return both(float4((c * falls * 0.5 + around * (0.10 + 1.4 * pane) + shine + back * 0.15) * bright, saturate(colour.a + pane * 1.6)), place.z);
    }
    // All of it as light: what it is painted in, and what it mirrors. A metal has no color but that of what it mirrors.
    float3 own = c * falls, tint = lerp(0.045, c * c, metal), lit = own * own * (1 - 0.82 * metal);
    float3 edge = tint + (max(1 - rough, tint) - tint) * pow(1 - faces, 5);
    // Water over it mirrors whatever it is made of.
    edge = max(edge, wet * (0.05 + 0.25 * beads + 0.55 * pow(1 - faces, 4)));
    around *= around;
    if (Level.z > 0.5 && room > 0.5 && n.z > 0.9 && abs(on.z - Level.x) < 7) {
        // The floor shows the room as it hangs below it: sharp where that is smooth, and softer where it isn't.
        float2 at = screen + (m.xy - n.xy) * 0.035, wide = (0.0015 + 0.012 * rough * rough) * float2(1, Size.z * Size.y);
        float3 seen = tex2Dlod(Glow, float4(at, 0, 0)).rgb * 2;
        seen += tex2Dlod(Glow, float4(at + wide * float2(0.9, 0.4), 0, 0)).rgb + tex2Dlod(Glow, float4(at + wide * float2(-0.9, -0.4), 0, 0)).rgb;
        seen += tex2Dlod(Glow, float4(at + wide * float2(-0.4, 1.4), 0, 0)).rgb + tex2Dlod(Glow, float4(at + wide * float2(0.4, -1.4), 0, 0)).rgb;
        seen /= 6;
        around = seen * seen;
        float smooth_ = saturate(1.12 - rough);
        edge = max(edge, Level.y * smooth_ * smooth_ * (0.16 + 0.70 * pow(1 - faces, 3)));
        lit *= 1 - 0.55 * edge;
    }
    lit += around * edge + back * back * lerp(0.30, c * c * 1.2, metal) * (1 - 0.6 * rough);
    // A lamp shines by itself.
    lit = lerp(lit, pow(c * lerp(1.25, lerp(1.7, 1.15, day), 1 - room) + 0.10, 2), step(0.5, colour.a));
    return both(float4(sqrt(lit) * bright, 1), place.z);
}

// The room as it hangs below its floor, for that to mirror (`shade.rs placed`): its corners come here turned over, and only what stands on the floor counts.
float4 ps_flipped(float4 uv : TEXCOORD0, float4 colour : TEXCOORD1, float3 place : TEXCOORD2, float4 lies : TEXCOORD3) : COLOR {
    float3 on = world(place.xy / place.z, place.z);
    on.z = 2 * Level.x - on.z;
    clip(on.z - Level.x - 1);
    float4 t = lerp(1, tex2D(Picture, uv.xy), Made.x);
    clip(t.a - 0.45 * Made.y);
    float3 n = normalize(lies.xyz), c = t.rgb * colour.rgb, back;
    n = dot(n, on) > 0 ? -n : n;
    float3 falls = roomlight(on, n, normalize(-on), saturate(uv.w), 0.7, 4, back);
    falls = lerp(falls, 0.86 + 0.20 * falls, Skin.w);
    return float4(lerp(c * falls, c * 1.25 + 0.10, step(0.5, colour.a)), 1);
}

float3 facing(float2 uv, float3 p);

// Whoever stands in a room of ours, in the light of that: the game knows nothing of the room, and has them in the dark or in the sun.
float4 ps_room(float2 uv : TEXCOORD0) : COLOR {
    float z = far(uv);
    // What is so far away is no part of any room: dark, and not the sky and the city below.
    if (z > 9000) return float4(0, 0, 0, 1);
    float3 c = tex2Dlod(Picture, float4(uv, 0, 0)).rgb, p = world(uv, z), n = facing(uv, p), ray = normalize(p), lit = c * c, back;
    // Its own color, without the light it has: what is dark was mostly only in the shade.
    float l = light(lit);
    float3 own = lit * (0.34 / (0.30 * sqrt(l) + 0.05));
    float3 falls = roomlight(p, n, -ray, 0.85, 0.42, 8, back);
    float edge = pow(1 - saturate(-dot(n, ray)), 4);
    return float4(sqrt(own * falls * 1.15 + back * back * 0.05 + edge * falls * (0.02 + 0.10 * own)), 1);
}

// What a car in the street has around it (cars.rs): its shadow, what its headlights shine on, and its lamps. Which of them it is comes with the corners (uv.z),
// and where on it one is. It is laid over the picture by how much of it is there: a shadow is only dark, and a lamp only light.
float4 ps_car(float4 uv : TEXCOORD0, float4 colour : TEXCOORD1, float3 place : TEXCOORD2, float4 lies : TEXCOORD3) : COLOR {
    float z = far(place.xy / place.z), there = saturate(colour.a), what = floor(uv.z + 0.5), more = uv.w, day = Hard.x;
    clip(z - place.z + 2 + place.z * 0.0006);
    if (what < 0.5) {
        // A thing on the sidewalk (litter.rs), in one plain colour.
        float3 n = normalize(lies.xyz);
        float3 falls = lerp(lerp(float3(0.026, 0.024, 0.026), float3(0.20, 0.19, 0.18), day), lerp(float3(0.060, 0.066, 0.105), float3(0.52, 0.58, 0.68), day), 0.5 + 0.5 * n.z);
        falls += lerp(float3(0.05, 0.045, 0.035), float3(1.05, 0.97, 0.84), day) * saturate(dot(n, normalize(float3(0.45, -0.55, 0.70)))) + (1 - day) * float3(0.20, 0.15, 0.08) * saturate(n.z);
        return float4(sqrt(saturate(colour.rgb * falls)) * there, there);
    }
    if (what > 8.5) {
        // A small bright middle, and light around that.
        float d = dot(uv.xy, uv.xy);
        return float4(sqrt(colour.rgb) * (exp(-d * 26) * 1.5 + exp(-d * 5.5) * 0.45 * saturate(1 - d)) * more * there, 0);
    }
    if (what > 5.5) {
        // Two cones on the street.
        float far_ = uv.x, cone = exp(-pow((abs(uv.y) - 0.28 - 0.06 * far_) / (0.17 + 0.42 * far_), 2)) * smoothstep(0, 0.12, far_) * pow(saturate(1 - far_), 1.6);
        return float4(float3(0.34, 0.31, 0.24) * cone * more * (1 - smoothstep(25, 80, z - place.z)) * there, 0);
    }
    // Soft at its rim, and nothing where the street is already far below.
    float2 off = 1 - abs(uv.xy);
    return float4(0, 0, 0, smoothstep(0, 0.34, off.x) * smoothstep(0, 0.5, off.y) * (1 - smoothstep(20, 60, z - place.z)) * lerp(0.45, 0.62, day) * there);
}

// Out of the sky and into space: the stars around, and the Earth below, which is a ball the more the higher one is.
float4 ps_space(float2 uv : TEXCOORD0) : COLOR {
    float3 lit = tex2D(Picture, uv).rgb;
    lit *= lit;
    float z = far(uv), much = High.x, t = High.w;
    float3 seen = world(uv, z), ray = normalize(world(uv, 1));
    // Everything that is far away goes; who is near stays.
    float away = smoothstep(9000, 26000, z) * (1 - hero(seen));
    float3 dark;
    if (Sun.w > 0.5) {
        dark = tex2Dlod(Shade, float4(atan2(ray.y, ray.x) / 6.2831853 + 0.5, acos(clamp(ray.z, -1, 1)) / 3.1415927, 0, 0)).rgb;
        dark *= dark * 1.5;
    } else {
        float2 at = float2(atan2(ray.y, ray.x) * 90, ray.z * 90), cell = whole2(at), h = hash2(cell);
        dark = step(h.x, 0.10) * saturate(1 - length(at - cell - 0.2 - 0.6 * h) * (9 - 5 * h.y)) + float3(0.004, 0.006, 0.014);
    }
    // The sun, with nothing in between.
    float sun = dot(ray, Sun.xyz);
    dark += float3(1.0, 0.95, 0.85) * (smoothstep(0.99955, 0.99975, sun) * 6 + 0.30 * pow(saturate(sun), 900) + 0.05 * pow(saturate(sun), 40));
    // The Earth is as far below as it has to be to reach that far around.
    float d = 1 / High.z, b = -ray.z * d, inside = b * b - (d * d - 1);
    float limb = acos(clamp(-ray.z, -1, 1)) - acos(High.y);
    if (b > 0 && inside > 0) {
        float3 n = ray * (b - sqrt(inside)) + float3(0, 0, d);
        // Metropolis is on the east coast: that is what lies straight below.
        const float lat = 0.700, lon = -1.29;
        float north = n.z * sin(lat) + n.y * cos(lat), out_ = n.z * cos(lat) - n.y * sin(lat);
        float2 at = float2((lon + atan2(n.x, out_)) / 6.2831853 + 0.5, 0.5 - asin(clamp(north, -1, 1)) / 3.1415927);
        float4 ground = Sun.w > 0.5 ? tex2Dlod(Glow, float4(frac(at.x), at.y, 0, 0)) : float4(0.04, 0.13, 0.30, 0);
        ground.rgb *= ground.rgb;
        // Clouds in long swirls, that hardly move.
        float2 c = at * float2(46, 23) + float2(t * 0.004, 0);
        c += 0.9 * float2(noise(c * 0.7 + 3), noise(c * 0.7 + 19));
        float clouds = smoothstep(0.50, 0.86, noise(c) * 0.55 + noise(c * 2.7 + 5) * 0.28 + noise(c * 7.1 + 9) * 0.17);
        float day = smoothstep(-0.12, 0.25, dot(n, Sun.xyz)), facing = saturate(dot(n, -ray));
        float sea = saturate((ground.b - ground.r) * 6);
        float shine = pow(saturate(dot(reflect(ray, n), Sun.xyz)), 60) * sea * (1 - clouds);
        float3 it = lerp(ground.rgb * 1.7, 0.95, clouds * 0.88) * (0.015 + 1.05 * day) + shine * float3(0.9, 0.75, 0.5) * day;
        it += ground.a * float3(1.0, 0.72, 0.36) * 1.3 * (1 - day) * (1 - clouds * 0.7);
        // The air over it, thicker towards its edge.
        float air = pow(1 - facing, 3.2);
        it = lerp(it, float3(0.22, 0.48, 1.0) * (0.10 + 0.95 * day), saturate(0.10 + air * 0.92));
        dark = it;
    } else {
        // And a thin blue line around it.
        float lit_ = 0.22 + 0.78 * smoothstep(-0.35, 0.35, dot(normalize(float3(ray.xy, 0.0001)), Sun.xyz) + 0.25);
        dark = dark * smoothstep(0, 0.03, limb) + (exp(-limb * 34) * float3(0.30, 0.60, 1.25) + exp(-limb * 8) * float3(0.03, 0.09, 0.24)) * lit_;
    }
    lit = lerp(lit, dark, away * much);
    // Who is up there is lit by the sun alone.
    lit *= lerp(1, float3(0.92, 0.97, 1.08), much * (1 - away));
    return float4(saturate(sqrt(max(lit, 0))), 1);
}

// --- night over Metropolis, and day over Gotham ----------------------------------------------------------------------------------
//
// DCUO has one time of day for each city, and its light is painted onto everything. So the picture is lit anew: what a thing's own
// colour is comes from how bright it is among what is around it, the way it faces from the depth, and light then comes from a sky, from
// the moon or the sun, and from the lamps that stand there.
float4 Day : register(c25);         // how much of the change is there, how far the sky has turned, how much it rains, time
float4 Moon : register(c26);        // where the moon or the sun is, and how much light it gives
float4 Lamp[16] : register(c32);    // where the nearest lamps are, as seen from the camera; how bright. Less than nothing: it shines up

// Light around a place, without the sky: `a` is how much of it was no sky.
float4 ps_around(float2 uv : TEXCOORD0) : COLOR {
    float4 all = 0;
    for (int x = 0; x < 4; x++) {
        for (int y = 0; y < 4; y++) {
            float2 at = uv + (float2(x, y) - 1.5) * 2 * Way.xy;
            float3 c = tex2Dlod(Picture, float4(at, 0, 0)).rgb;
            all += float4(min(c * c, 0.6), 1) * step(far(at), SKY);
        }
    }
    return all / 16;
}
float4 ps_wide(float2 uv : TEXCOORD0) : COLOR {
    float4 all = 0;
    float sum = 0;
    for (int n = -8; n <= 8; n++) {
        float much = exp(-n * n / 26.0);
        all += tex2Dlod(Picture, float4(uv + Way.xy * n * 1.5, 0, 0)) * much;
        sum += much;
    }
    return all / sum;
}

// The painted sky (`tools/skies.py`): brightness is in `a`, orange against blue in `r`, green against purple in `g`.
float3 painted(float3 ray) {
    float2 at = float2(frac((atan2(ray.y, ray.x) + Day.y) / 6.2831853 + 0.5), min(acos(clamp(ray.z, 0, 1)) / 1.5707963, 0.998));
    float4 t = tex2Dlod(Shade, float4(at, 0, 0));
    float o = t.r - 0.5, g = t.g - 0.5;
    float3 c = max(float3(t.a + o - g, t.a + g, t.a - o - g), 0);
    return c * c;
}

// The way a surface faces in the world, from the nearer of its neighbours on both sides.
float3 flat(float2 uv, float3 p) {
    float2 x = float2(Size.x, 0), y = float2(0, Size.y);
    float3 l = world(uv - x, far(uv - x)), r = world(uv + x, far(uv + x)), u = world(uv - y, far(uv - y)), d = world(uv + y, far(uv + y));
    float3 across = dot(r - p, r - p) < dot(p - l, p - l) ? r - p : p - l;
    float3 down = dot(d - p, d - p) < dot(p - u, p - u) ? d - p : p - u;
    float3 n = normalize(cross(across, down));
    return n * (dot(n, p) > 0 ? -1 : 1);
}

// From one side of a place to the other. What is behind it, or in front of it, does not count.
float3 chord(float2 uv, float2 to, float3 p, float reach) {
    float3 a = world(uv + to, far(uv + to)) - p, b = world(uv - to, far(uv - to)) - p;
    return (dot(a, a) < reach ? a : 0) - (dot(b, b) < reach ? b : 0);
}

// The same, but round. Depth only knows the flat pieces a body is made of, and light that is worked out with it showed every one of
// them. Near the eye it is taken from a hand's breadth around instead, which goes from one piece to the next without an edge.
float3 facing(float2 uv, float3 p) {
    float3 n = flat(uv, p);
    float z = dot(p, Ahead.xyz);
    [branch] if (z < 3200) {
        float3 sum = 0;
        [loop] for (int i = 1; i <= 3; i++) {
            float wide = 2.4 * i, reach = wide * wide * 7;
            float2 one = max(wide / (2 * z * View.zw), 1.5 * Size.xy);
            float3 c = cross(chord(uv, float2(one.x, 0), p, reach), chord(uv, float2(0, one.y), p, reach));
            float3 e = cross(chord(uv, one * 0.7071, p, reach), chord(uv, float2(-one.x, one.y) * 0.7071, p, reach));
            sum += c / (wide * wide) + e / (wide * wide);
        }
        sum *= dot(sum, p) > 0 ? -1 : 1;
        // An edge of something built stays one.
        float whole = length(sum);
        if (whole > 0.3) n = normalize(lerp(n, sum / whole, smoothstep(0.35, 0.75, dot(n, sum / whole)) * (1 - smoothstep(2200, 3200, z))));
    }
    return n;
}

// Whether something stands between a place and the light, as far as the picture shows it.
float open(float3 p, float3 n, float3 to, float turn) {
    float shut = 0;
    [loop] for (int i = 1; i <= 14; i++) {
        float along = 9 * i + 5.5 * i * i * (0.7 + 0.6 * turn);
        float3 at = p + n * (3 + 0.002 * length(p)) + to * along;
        float z = dot(at, Ahead.xyz);
        if (z > View.x) {
            float2 on = float2(dot(at, Right.xyz) / (z * View.z), -dot(at, Up.xyz) / (z * View.w)) * 0.5 + 0.5;
            float over = z - far(on);
            shut = max(shut, step(6, over) * step(over, 60 + along * 0.9) * step(max(abs(on.x - 0.5), abs(on.y - 0.5)), 0.5));
        }
    }
    return 1 - shut;
}

// A dome of DCUO: its middle is overhead, and the horizon a circle. `turn`: where its light comes from, after how the picture lies.
float3 vault(float3 ray, float turn) {
    float s, c_;
    sincos(turn - atan2(ray.y, ray.x), s, c_);
    float3 t = tex2Dlod(Above, float4(0.5 + float2(c_, s) * min(acos(clamp(ray.z, 0, 1)) * 0.2897, 0.462), 0, 0)).rgb;
    return t * t;
}

// Stars that are points, however large the picture of the sky is drawn, and a moon. All of it stands still, as on a dome: a star that is
// smaller than a dot of the picture would come and go with every turn of the camera, so each is at least as large.
float3 heaven(float3 ray) {
    // DCUO's night has clouds, a moon and stars of its own.
    float3 c = Vault.x > 0.5 ? vault(ray, 4.623) : painted(ray) * 0.78;
    c = lerp(1, float3(0.80, 0.98, 1.35), Vault.x) * c * lerp(1, 1.25, Vault.x);
    // Its rim is only stripes: there is the haze in which the city ends as well.
    if (Vault.x > 0.5) return lerp(lerp(float3(0.016, 0.028, 0.074), c, smoothstep(0.03, 0.24, ray.z)), float3(0.016, 0.019, 0.028), 0.93 * saturate(Day.z * 1.5));
    float2 at = float2(atan2(ray.y, ray.x) * 100 * sqrt(max(1 - ray.z * ray.z, 0.02)), ray.z * 100), cell = whole2(at), h = hash2(cell);
    float dot_ = 200 * View.w * Size.y, size = max(0.10 + 0.13 * h.y, dot_ * 1.1), star = step(h.x, 0.085) * saturate(1 - length(at - cell - 0.25 - 0.5 * hash2(cell + 31)) / size);
    c += star * (0.55 + 0.75 * h.y * h.y) * (0.10 + 0.13 * h.y) / size * lerp(float3(0.75, 0.85, 1.2), float3(1.2, 1, 0.75), h.y) * smoothstep(0.03, 0.25, ray.z);
    // The moon: a ball that is lit from the side, with its seas.
    float3 side = normalize(cross(Moon.xyz, float3(0, 0, 1))), over = cross(side, Moon.xyz);
    float2 q = float2(dot(ray, side), dot(ray, over)) / 0.030;
    float r2 = dot(q, q), front = step(0, dot(ray, Moon.xyz));
    if (r2 < 1.1 && front > 0) {
        float3 n = float3(q, sqrt(saturate(1 - r2)));
        float seas = noise(q * 2.1 + 7) * 0.6 + noise(q * 5.3 + 3) * 0.28 + noise(q * 13) * 0.12;
        float lit = saturate(dot(n, normalize(float3(-0.55, 0.25, 0.80))) * 1.5 + 0.05);
        c = lerp(c, float3(1.0, 0.97, 0.90) * lerp(0.42, 1.0, smoothstep(0.30, 0.62, seas)) * lit * 1.15 + 0.012, 1 - smoothstep(0.93, 1.03, r2));
    }
    c += front * float3(0.55, 0.68, 1.0) * (0.16 * exp(-max(r2 - 1, 0) * 0.16) + 0.05 * exp(-r2 * 0.008)) * step(1, r2);
    // Clouds of the weather hide it.
    return lerp(c, float3(0.016, 0.019, 0.028), 0.93 * saturate(Day.z * 1.5));
}

// Windows: what is brighter than its wall, some rooms dark and some lit. Far away they are lit whatever the wall looks like.
// `glows`: how bright glass is in this city's paint, `wide`: from where on, and where wholly.
float3 rooms(float2 uv, float3 p, float3 n, float l, float around, float who, float2 glows, float2 wide) {
    float3 place = p + At.xyz;
    float away = length(p), z = dot(p, Ahead.xyz);
    // Evened out over a few dots: single bright ones on a wall would sparkle.
    float2 e = Size.xy * 2.5;
    float3 a1 = tex2Dlod(Picture, float4(uv + e, 0, 0)).rgb, a2 = tex2Dlod(Picture, float4(uv - e, 0, 0)).rgb, a3 = tex2Dlod(Picture, float4(uv + float2(e.x, -e.y), 0, 0)).rgb, a4 = tex2Dlod(Picture, float4(uv + float2(-e.x, e.y), 0, 0)).rgb;
    float glass = (l + light(a1 * a1) + light(a2 * a2) + light(a3 * a3) + light(a4 * a4)) / 5;
    float2 on = abs(n.x) > abs(n.y) ? place.yz : place.xz;
    float2 room = on / float2(430, 390), cell = whole2(room), h = hash2(cell + 5), f = room - cell;
    float even = saturate(1 - abs(far(uv + float2(Size.x * 3, 0)) + far(uv - float2(Size.x * 3, 0)) - 2 * z) / (0.006 * z + 4));
    float base = glows.x * 0.17, pane = smoothstep(1.55, 2.5, (glass + base) / (around + base)) * smoothstep(glows.x, glows.y, glass);
    float square_ = smoothstep(0.16, 0.22, f.x) * smoothstep(0.84, 0.78, f.x) * smoothstep(0.22, 0.30, f.y) * smoothstep(0.80, 0.72, f.y);
    float3 colour = h.y < 0.58 ? float3(1.0, 0.66, 0.32) : h.y < 0.86 ? float3(1.0, 0.86, 0.64) : float3(0.55, 0.76, 1.0);
    float upright = 1 - smoothstep(0.12, 0.35, abs(n.z));
    // Nobody lives in a barrier of light.
    float3 c = tex2Dlod(Picture, float4(uv, 0, 0)).rgb;
    float shows = upright * even * smoothstep(700, 1300, away) * (1 - who) * (1 - smoothstep(1.45, 1.9, c.b / (c.r + 0.02)) * smoothstep(0.02, 0.05, l));
    float lit = pane * step(h.x, 0.66) * 0.85 + square_ * step(h.x, 0.30) * smoothstep(wide, wide.y, away) * 0.50;
    return colour * shows * lit * (0.55 + 0.6 * hash2(cell + 77).x);
}

// How much of a dot that is `w` wide lies between two places.
float within(float f, float from, float to, float w) {
    return lerp(saturate((min(f + 0.5 * w, to) - max(f - 0.5 * w, from)) / w), to - from, smoothstep(0.7, 1.4, w));
}

// The windows of Metropolis. There is a map of its houses, so only they have any, in rows from the lowest floor to the roof. Which rooms are lit
// hangs on the house, the floor and the room alone: nothing of it changes with the camera. Near by the glass of the wall itself shines.
float3 homes(float2 uv, float3 p, float3 n, float l, float4 mean, float who, float3 own) {
    float away = length(p), upright = 1 - smoothstep(0.12, 0.35, abs(n.z));
    if (upright * (1 - who) < 0.01 || Stand.w < 0.5) return 0;
    float2 to = n.xy / max(length(n.xy), 0.001);
    // Along the wall: one of sixteen ways, for what is worked out from the depth is never quite the same.
    float turn = atan2(to.y, to.x) * 2.5464791, way = floor(turn + 0.5), s, c_;
    sincos(way / 2.5464791, s, c_);
    float2 along = float2(-s, c_), in_ = -float2(c_, s);
    float3 place = p + Stand.xyz;
    float2 on = p.xy + in_ * 320;
    float4 house = tex2Dlod(Houses, float4(House.xy + on * House.zw, 0, 0));
    if (house.r < 0.002) house = tex2Dlod(Houses, float4(House.xy + (on + in_ * 400) * House.zw, 0, 0));
    if (house.r < 0.002) return 0;
    float number = floor(house.r * 255 + 0.5), ground = (house.b * 127.5 - 40) * 100 + 480, roof = (house.g * 637.5 - 40) * 100;
    float2 kind = hash2(float2(number, 3)), other = hash2(float2(number, 19));
    // Some towers have their crown in coloured light.
    float3 crown = other.y < 0.26 ? float3(1.0, 0.66, 0.30) : other.y < 0.50 ? float3(0.22, 0.50, 1.0) : other.y < 0.66 ? float3(0.70, 0.36, 1.0) : float3(0.20, 0.86, 0.90);
    crown *= own * 1.5 * step(7000, roof - ground) * step(kind.y, 0.62) * exp(-max(roof - place.z, 0) / 1500) * upright * (1 - who);
    // Flats have windows of their own, offices bands of glass.
    float office = step(0.52, kind.x);
    float2 pitch = float2(lerp(250 + 110 * other.x, 190 + 60 * other.x, office), 340 + 60 * floor(other.y * 2));
    float2 at = float2(dot(place.xy, along), place.z - ground) / pitch, cell = whole2(at), f = at - cell;
    if (cell.y < 0 || (cell.y + 1) * pitch.y + ground > roof + 250) return crown;
    float bit = 2 * away * View.w * Size.y, slant = max(abs(dot(p, n)) / away, 0.12);
    float2 w = max(float2(bit / slant, bit) * 1.15 / pitch, 0.02);
    // A room has one window or some.
    float many = lerp(1 + floor(kind.y * 2.2), 3 + floor(kind.y * 3), office);
    float2 row = hash2(float2(cell.y + 7, number + way * 31)), room = float2(whole(cell.x / many + row.y * 7), cell.y), h = hash2(room * float2(1, 3) + number * 17 + way * 5);
    float chance = lerp(0.20, 0.44, other.x) * (row.x < 0.10 ? 2.0 : row.x > 0.82 ? 0.25 : 1);
    float lit = lerp(step(h.x, chance), chance, smoothstep(0.55, 1.2, max(w.x / many, w.y)));
    float2 from = lerp(float2(0.24, 0.27), float2(0.05, 0.30), office), till = lerp(float2(0.76, 0.80), float2(0.95, 0.74), office);
    float window = within(f.x, from.x, till.x, w.x) * within(f.y, from.y, till.y, w.y);
    // The lamp hangs from the ceiling; some have their curtains half drawn.
    window *= lerp(0.72, 1.2, saturate((f.y - from.y) / (till.y - from.y))) * (1 - 0.55 * step(0.72, h.y) * (1 - office) * smoothstep(0.50, 0.56, f.y) * saturate(1.5 - 3 * w.y));
    // Near by: glass is brighter than its wall, or more blue.
    float2 e = Size.xy * 1.5;
    float3 a0 = tex2Dlod(Picture, float4(uv, 0, 0)).rgb, a1 = tex2Dlod(Picture, float4(uv + e, 0, 0)).rgb, a2 = tex2Dlod(Picture, float4(uv - e, 0, 0)).rgb, a3 = tex2Dlod(Picture, float4(uv + float2(e.x, -e.y), 0, 0)).rgb, a4 = tex2Dlod(Picture, float4(uv + float2(-e.x, e.y), 0, 0)).rgb;
    float3 some = (a0 * a0 + a1 * a1 + a2 * a2 + a3 * a3 + a4 * a4) / 5, around = mean.rgb / max(mean.a, 0.05);
    float blue = (some.b + 0.004) / (some.r + 0.004), usual = (around.b + 0.004) / (around.r + 0.004);
    float glass = max(smoothstep(1.55, 2.5, (light(some) + 0.01) / (light(around) + 0.01)) * smoothstep(0.06, 0.18, light(some)), max(smoothstep(1.12, 1.45, blue / usual), smoothstep(1.5, 2.1, blue)));
    float near = 1 - smoothstep(4500, 9000, away);
    float shine = lit * lerp(window, glass * lerp(window, 1, 0.45), near);
    float z = dot(p, Ahead.xyz), even = saturate(1 - abs(far(uv + float2(Size.x * 3, 0)) + far(uv - float2(Size.x * 3, 0)) - 2 * z) / (0.006 * z + 4));
    float3 colour = h.y < 0.62 ? float3(1.0, 0.64, 0.30) : h.y < 0.88 ? float3(1.0, 0.84, 0.60) : float3(0.62, 0.80, 1.0);
    colour = lerp(colour, float3(1.0, 0.72, 0.42), smoothstep(0.6, 1.2, w.x / many));
    // Where two ways meet on a round wall is a pillar.
    return crown + colour * shine * upright * even * (1 - who) * smoothstep(0.5, 0.46, abs(turn - way)) * (0.40 + 0.45 * hash2(room + 77 + number).x);
}

float4 ps_night(float2 uv : TEXCOORD0, float2 pixel : VPOS) : COLOR {
    float3 c = tex2Dlod(Picture, float4(uv, 0, 0)).rgb, was = c * c;
    float z = far(uv), much = Day.x;
    float3 ray = normalize(world(uv, 1));
    float turn = frac(52.9829189 * frac(dot(floor(pixel), float2(0.06711056, 0.00583715))));
    // The sun goes down: red before it is dark.
    float red = 2.4 * much * (1 - much) * (1 - much);
    float3 now;
    float3 horizon = float3(0.016, 0.028, 0.074);
    if (z > SKY) {
        now = heaven(ray);
        was *= lerp(1, float3(1.25, 0.72, 0.55), red);
        now = lerp(was, now, smoothstep(0.15, 0.95, much));
    } else {
        float3 p = world(uv, z), n = facing(uv, p), place = p + At.xyz;
        float away = length(p), l = light(was), who = hero(p);
        float4 mean = tex2Dlod(Glow, float4(uv, 0, 0));
        float around = light(mean.rgb) / max(mean.a, 0.05);
        // Its own colour, without the sunshine and the shadows of the day.
        float3 own = max(lerp(l.xxx, was, 1.35), 0) * 0.27 / (0.62 * around + 0.38 * 0.20 + 0.015);
        own = own / (1 + (0.45 + 1.1 * who) * own);
        float upright = 1 - smoothstep(0.12, 0.35, abs(n.z));
        float3 lamps = 0, halo = 0;
        [unroll] for (int i = 0; i < 16; i++) {
            float3 v = Lamp[i].xyz - p;
            float d2 = dot(v, v), d = sqrt(d2), strong = abs(Lamp[i].w), up = step(Lamp[i].w, 0);
            float3 to = v / max(d, 1);
            float near = saturate(1 - d2 / lerp(5.6e6, 2.6e6, up));
            // A street lamp shines down, a spotlight up the wall it stands before.
            float cone = lerp(smoothstep(0.08, 0.62, to.z), smoothstep(0.10, 0.80, -to.z) * (0.3 + 0.7 * upright), up);
            float faces = saturate(dot(n, to)) * 0.80 + 0.20;
            lamps += strong * near * near * cone * faces * lerp(float3(1.0, 0.75, 0.48), float3(1.0, 0.86, 0.68), up);
            // What one sees of it in the air.
            float along = clamp(dot(Lamp[i].xyz, ray), 0, away);
            float3 miss = Lamp[i].xyz - ray * along;
            float q = dot(miss, miss), seen = step(length(Lamp[i].xyz) - 70, away);
            halo += strong * lerp(float3(1.0, 0.72, 0.42), float3(0.5, 0.43, 0.33), up) * (exp(-q / 700) * 2.2 * seen + 0.050 / (1 + q / 9000));
        }
        // Moonlight, and what the sky gives.
        float faces = saturate(dot(n, Moon.xyz));
        float moon = faces > 0 && z < 9000 ? faces * open(p, n, Moon.xyz, turn) : faces;
        float3 dark = lerp(float3(0.024, 0.038, 0.098), float3(0.052, 0.088, 0.205), 0.5 + 0.5 * n.z) + float3(0.13, 0.225, 0.47) * moon * Moon.w * (1 - 0.8 * saturate(Day.z * 1.5));
        // Nobody loses sight of the hero.
        dark += who * float3(0.05, 0.06, 0.09);
        now = own * (dark + lamps * 3.1);
        if (Stand.w > 0.5) now += homes(uv, p, n, l, mean, who, own);
        else now += rooms(uv, p, n, l, around, who, float2(0.06, 0.18), float2(1e8, 2e8));
        // Neon, fire and the light of powers keep shining.
        float most = max(c.r, max(c.g, c.b)), least = min(c.r, min(c.g, c.b)), strength = (most - least) / max(most, 0.02);
        now += was * max(smoothstep(0.50, 0.85, most) * smoothstep(0.50, 0.78, strength), smoothstep(0.90, 0.99, most) * smoothstep(1.8, 3.0, l / (around + 0.02)) * smoothstep(900, 1500, away) * 0.3) * 0.95 * (1 - 0.8 * who);
        // Haze.
        now = lerp(now, horizon, 1 - exp(-away / lerp(150000, 60000, saturate(Day.z))));
        now += halo * (1 + 1.6 * Day.z);
        now = max(lerp(light(now).xxx, now, 1.12), 0);
        was *= lerp(1, float3(1.12, 0.80, 0.66), red);
        now = lerp(was, now, much);
    }
    return float4(sqrt(max(now, 0)) + (turn - 0.5) / 255, 1);
}

float4 ps_lit(float2 uv : TEXCOORD0) : COLOR {
    float3 c = tex2Dlod(Picture, float4(uv, 0, 0)).rgb, now = c * c;
    float z = far(uv);
    if (z < SKY) {
        float3 p = world(uv, z), n = facing(uv, p);
        float4 mean = tex2Dlod(Glow, float4(uv, 0, 0));
        now += rooms(uv, p, n, light(now), light(mean.rgb) / max(mean.a, 0.05), hero(p), float2(0.014, 0.05), float2(4500, 11000)) * exp(-length(p) / 160000);
    }
    return float4(sqrt(max(now, 0)), 1);
}


// The sky over Gotham by day. In the picture of Dakota the sun is at the lower edge; it is turned so that the light comes from there.
float3 heights(float3 ray) {
    return Vault.x < 0.5 ? painted(ray) * float3(0.84, 0.83, 0.82) : vault(ray, 1.938) * 0.92;
}

// Morning and noon over Metropolis. DCUO has one light there for all of the day, and by it every hour looked like the evening.
float4 ps_hour(float2 uv : TEXCOORD0) : COLOR {
    float3 c = tex2Dlod(Picture, float4(uv, 0, 0)).rgb, was = c * c, now;
    float z = far(uv), noon = Stand.x, morning = Stand.y, rain = saturate(Day.z * 1.3), much = saturate(noon + morning);
    float3 ray = normalize(world(uv, 1)), horizon = (float3(0.42, 0.56, 0.74) * noon + float3(0.86, 0.56, 0.38) * morning) / max(much, 0.01);
    if (z > SKY) {
        now = painted(ray) * (float3(0.92, 0.94, 0.96) * noon + float3(1.02, 0.76, 0.62) * morning) / max(much, 0.01);
        now = lerp(now, horizon, 0.75 * exp(-max(ray.z, 0) * lerp(5, 9, noon)));
        now = lerp(now, light(now) * float3(0.55, 0.58, 0.62), 0.85 * rain);
    } else {
        // The evening's light is orange: by noon it is white, and in the morning like gold.
        now = was * (float3(1.14, 1.22, 1.30) * noon + float3(1.30, 1.04, 0.82) * morning) / max(much, 0.01);
        now = lerp(now, horizon, (1 - exp(-length(world(uv, z)) / 420000)) * lerp(0.60, 0.45, noon) * (1 - 0.5 * rain));
    }
    return float4(sqrt(max(lerp(was, now, much), 0)), 1);
}

float4 ps_day(float2 uv : TEXCOORD0, float2 pixel : VPOS) : COLOR {
    float3 c = tex2Dlod(Picture, float4(uv, 0, 0)).rgb, was = c * c;
    float z = far(uv), much = Day.x, rain = saturate(Day.z * 1.3);
    float3 ray = normalize(world(uv, 1));
    float turn = frac(52.9829189 * frac(dot(floor(pixel), float2(0.06711056, 0.00583715))));
    float3 grey = float3(0.36, 0.43, 0.54);
    // Morning and evening: the sun is low and red.
    float red = 2.2 * much * (1 - much);
    // The day has the light of Dakota, in the numbers of DCUO's own map: a sun that is nearly white, a pale blue sky, and haze only far away.
    float3 horizon = lerp(lerp(lerp(float3(0.19, 0.27, 0.43), float3(0.38, 0.29, 0.30), Stand.x), grey * float3(1.06, 1.0, 0.90), rain), float3(0.86, 0.45, 0.22), red);
    float3 now;
    if (z > SKY) {
        now = lerp(heights(ray) * lerp(1, float3(1.06, 0.86, 0.78), Stand.x), grey * (0.75 + 0.35 * ray.z), 0.92 * rain);
        now = lerp(now, horizon, max((Vault.x > 0.5 ? 0 : 0.5) * exp(-max(ray.z, 0) * 12), red * 0.7 * exp(-max(ray.z, 0) * 3)));
        now = lerp(was, now, smoothstep(0.05, 0.85, much));
    } else {
        float3 p = world(uv, z), n = facing(uv, p);
        float away = length(p), l = light(was), who = hero(p);
        // In the dark a dot has hardly any colour of its own, only noise: it is taken from a few of them.
        float2 e = Size.xy * 2;
        float3 a1 = tex2Dlod(Picture, float4(uv + e, 0, 0)).rgb, a2 = tex2Dlod(Picture, float4(uv - e, 0, 0)).rgb, a3 = tex2Dlod(Picture, float4(uv + float2(e.x, -e.y), 0, 0)).rgb, a4 = tex2Dlod(Picture, float4(uv + float2(-e.x, e.y), 0, 0)).rgb;
        float3 some = (was + a1 * a1 + a2 * a2 + a3 * a3 + a4 * a4) / 5;
        float3 even = lerp(some / max(light(some), 0.0008) * l, was, smoothstep(0.02, 0.10, l));
        float4 mean = tex2Dlod(Glow, float4(uv, 0, 0));
        float around = light(mean.rgb) / max(mean.a, 0.05);
        // Its own colour: without the lamps of the night, whose light is painted on, and without the dark between them.
        float3 warm = mean.rgb / max(mean.a, 0.05);
        warm = clamp(warm / max(light(warm), 1e-4), 0.45, 1.8);
        // What is blue for a good part is so by itself and not from a lamp.
        warm = lerp(1, warm, lerp(0.80, 0.92, smoothstep(0.95, 1.25, warm.r / max(warm.b, 0.05))));
        float3 own = max(lerp(l.xxx, even, lerp(1.10, 0.75, smoothstep(0.5, 0.85, n.z) * (1 - who))), 0) / warm * 0.195 / (0.86 * around + 0.0065) * pow(max(around / 0.02, 0.05), 0.22);
        float upright = 1 - smoothstep(0.12, 0.35, abs(n.z));
        // Coloured lamps of the night left stains of green, purple and pink on everything: of that only leaves keep something.
        float stain = own.g - 0.5 * (own.r + own.b), tip = max(own.r, max(own.g, own.b));
        own = max(own - stain * (1 - lerp(0.15, 0.65, smoothstep(0.10, 0.34, stain / max(tip, 0.001)) * (1 - upright))) * (1 - who) * float3(-0.3333, 0.6667, -0.3333), 0);
        // The night left hardly any colour in the stone: brick, sandstone and slate, each for a few houses. All of these come again after
        // as far as the camera's place does, so nothing jumps there.
        float2 town = (At.xy + p.xy) * (6.2831853 / 81920);
        float some_ = 0.5 + 0.5 * sin(town.x * 3 + 1.3) * cos(town.y * 2 + 0.4), other = 0.5 + 0.5 * sin(town.x * 2 - town.y * 3 + 2);
        float3 stone = lerp(lerp(float3(1.26, 0.88, 0.72), float3(1.14, 1.0, 0.80), smoothstep(0.25, 0.60, some_)), float3(0.80, 0.97, 1.16), smoothstep(0.45, 0.75, other));
        float top = max(own.r, max(own.g, own.b)), plain = 1 - smoothstep(0.10, 0.45, (top - min(own.r, min(own.g, own.b))) / max(top, 0.01));
        own *= lerp(1, stone, upright * (0.35 + 0.65 * plain) * 0.55 * (1 - who)) * lerp(1, float3(1.0, 0.98, 0.93), smoothstep(0.5, 0.85, n.z));
        own = own / (1 + 0.45 * own);
        // What shines by itself: by day only strong colours are still seen.
        float most = max(c.r, max(c.g, c.b)), least = min(c.r, min(c.g, c.b)), strength = (most - least) / max(most, 0.02);
        float sun = saturate(dot(n, Moon.xyz));
        if (sun > 0 && z < 14000) sun *= open(p, n, Moon.xyz, turn);
        float3 light_ = lerp(float3(0.905, 0.855, 0.693), float3(0.95, 0.53, 0.26), max(red, 0.62 * Stand.x)) * 2.0 * sun * Moon.w * (1 - 0.62 * rain);
        // In the shade is the light of the sky: golden from the sun's side, blue from the other. Blue light on warm stone makes grey, so the colours
        // of the houses are stronger there.
        float shade = (1 - saturate(sun * 1.6)) * (1 - who) * (1 - rain), gold = 0.5 + 0.5 * dot(n.xy, normalize(Moon.xy));
        own = max(lerp(light(own).xxx, own, 1 + 0.55 * shade), 0) * lerp(1, stone, upright * (0.35 + 0.65 * plain) * 0.75 * shade);
        light_ += lerp(lerp(lerp(float3(0.30, 0.33, 0.45), float3(0.47, 0.38, 0.27), gold), float3(0.29, 0.34, 0.40), rain), lerp(float3(0.43, 0.45, 0.48), float3(0.42, 0.47, 0.51), rain), 0.5 + 0.5 * n.z) * lerp(0.85, 1.05, rain);
        // Light the street throws back.
        light_ += float3(0.12, 0.11, 0.09) * saturate(-n.z * 0.5 + 0.5) * (1 - 0.7 * rain);
        now = own * light_;
        // Windows are blue with the sky now.
        float pane = upright * smoothstep(1.6, 3.2, (l + 0.004) / (around + 0.004)) * smoothstep(900, 2200, away) * (1 - who);
        float3 back = reflect(ray, n);
        now = lerp(now, lerp(heights(normalize(float3(back.xy, abs(back.z) + 0.08))), grey, rain) * float3(0.62, 0.66, 0.70), pane * 0.60);
        now += was * smoothstep(0.55, 0.9, most) * smoothstep(0.62, 0.85, strength) * 0.55;
        now = max(lerp(light(now).xxx, now, lerp(1.10, 1, rain)), 0);
        now = lerp(now, horizon, (1 - exp(-max(away - 40000 * (1 - rain), 0) / lerp(260000, 60000, rain))) * lerp(0.75, 0.92, rain));
        // Until it is day somebody is at home.
        if (much < 0.98) was += rooms(uv, p, n, l, around, who, float2(0.014, 0.05), float2(4500, 11000)) * exp(-away / 160000) * (1 - much);
        now = lerp(was, now, much);
    }
    return float4(sqrt(max(now, 0)) + (turn - 0.5) * 1.5 / 255, 1);
}

float4 ps_weather_low(float2 uv : TEXCOORD0) : COLOR { return weathered(uv, 18); }
float4 ps_weather_high(float2 uv : TEXCOORD0) : COLOR { return weathered(uv, 32); }

// Air that streaks past, away from the place everything comes from.
float2 streaks(float2 p, float many, float seed, float level) {
    float r = length(p), turn = atan2(p.y, p.x) / 6.2831853 + 0.5;
    float at = turn * many, one = whole(at), h = hash(one + seed);
    float beside = abs(frac(at) - 0.3 - 0.4 * hash(one + seed + 7)) / many * 6.2831853 * r;
    float way = frac(h * 17 + Fast.z * (0.8 + 0.7 * h));
    float head = lerp(0.26, 1.7, way * sqrt(way)), size = (0.06 + 0.42 * way) * (0.55 + 0.55 * level);
    float on = smoothstep(head, head - 0.02, r) * saturate((r - head + size) / size) * smoothstep(0, 0.2, way) * step(1.05 - 0.80 * min(level, 1), hash(one + seed + 3));
    float thin = (0.0005 + 0.0011 * h) * (0.4 + 0.9 * r);
    return on * float2(saturate(1.5 - beside / thin), exp(-beside * beside / (thin * thin * 40)));
}

// The same for who flies aside: the air goes straight across.
float2 across(float2 p, float2 to, float many, float seed, float level) {
    float at = dot(p, float2(-to.y, to.x)) * many + 50, one = whole(at), h = hash(one + seed);
    float beside = abs(frac(at) - 0.3 - 0.4 * hash(one + seed + 7)) / many;
    float way = frac(h * 17 + Fast.z * (0.8 + 0.7 * h)), along = -dot(p, to), size = 0.18 + 0.50 * h;
    float head = lerp(-1.3, 1.3 + size, way);
    float on = smoothstep(head, head - 0.03, along) * saturate((along - head + size) / size) * step(1.05 - 0.80 * min(level, 1), hash(one + seed + 3));
    float thin = 0.0006 + 0.0011 * h;
    return on * float2(saturate(1.5 - beside / thin), exp(-beside * beside / (thin * thin * 40)));
}

// Speed: the picture shakes and gets wider, and everything smears as it really moves past, the near fast and the far hardly
// at all. The hero stays sharp.
float4 ps_rush(float2 uv : TEXCOORD0, float2 pixel : VPOS) : COLOR {
    float level = saturate(Fast.x), much = Fast.x, burst = Fast.y;
    float2 wide = float2(Size.z * Size.y, 1);
    float2 p = (uv - 0.5) * wide;
    float edge = dot(wide, wide) * 0.25, r = length(p);
    // A little larger, so the shake never shows what is beside the picture.
    float2 q = float2(p.x * Shake.z - p.y * Shake.w, p.x * Shake.w + p.y * Shake.z) * (1 - 0.020 * min(much, 2) - 0.02 * burst);
    // More of the world in the middle, stretched at the edges: like a camera that opens up.
    q *= 1 + (0.11 * min(much, 1.5) + 0.05 * burst) * (1 - dot(p, p) / edge);
    float2 at = saturate(q / wide + 0.5 + Shake.xy);
    float z = Fast.w > 0 ? far(at) : 4000;
    // The hero stays sharp, wherever in the picture it is.
    float near;
    if (Hero.w > 0 && Fast.w > 0) {
        near = (1 - smoothstep(0.85, 1.25, length((at - Hero.xy) * wide) / Hero.w)) * (1 - smoothstep(260, 420, abs(z - Hero.z)));
    } else {
        near = (Fast.w > 0 ? 1 - smoothstep(650, 1100, z) : 1 - smoothstep(0.10, 0.30, r)) * (1 - smoothstep(0.30, 0.55, r));
    }
    // Which way it goes: ahead of the camera, and beside.
    float fast = length(Move.xyz);
    float3 to = Move.xyz / max(fast, 1e-3);
    float ahead = dot(to, Ahead.xyz);
    float2 aside = float2(dot(to, Right.xyz) / View.z, -dot(to, Up.xyz) / View.w);
    // Where this place was a moment ago.
    float2 smear;
    if (Fast.w > 0 && fast > 0.5) {
        float3 was = onto(world(at, clamp(z, 60, 60000)) + Move.xyz * 1.9 * min(much, 1.6));
        smear = was.z > View.x ? was.xy - at : (at - 0.5) * -0.12;
    } else {
        smear = (at - 0.5) * -0.075 * much;
    }
    // At the edges more than there is: that is what speed looks like.
    smear *= 1 + 1.1 * smoothstep(0.35, 1.0, r);
    float long_ = length(smear * wide);
    smear *= min(1, 0.15 / max(long_, 1e-4)) * (1 - near);
    // Colours part a little towards the edges.
    float2 part = (at - 0.5) * 0.005 * min(much, 1.5) * smoothstep(0.45, 1.05, r);
    float3 sum = 0;
    float all = 0;
    // Every pixel begins a little elsewhere: a fine grain instead of steps.
    float grain = frac(52.9829189 * frac(dot(floor(pixel), float2(0.06711056, 0.00583715))));
    [loop] for (int i = 0; i < 14; i++) {
        float2 there = saturate(at + smear * (i == 0 ? 0 : (i - grain) / 13.0));
        // What is near doesn't smear over what is far.
        float w = i == 0 ? 1 : (Fast.w > 0 ? smoothstep(600, 1000, far(there)) : 1) * (1 - 0.045 * i);
        float3 c = float3(tex2Dlod(Picture, float4(there + part, 0, 0)).r, tex2Dlod(Picture, float4(there, 0, 0)).g, tex2Dlod(Picture, float4(there - part, 0, 0)).b);
        sum += c * c * w;
        all += w;
    }
    float3 lit = sum / all;
    // Air: out of the point it flies to, or straight across.
    float from = smoothstep(0.30, 0.65, abs(ahead)) * step(0.5, fast);
    float2 middle = clamp(aside / (abs(ahead) < 0.25 ? 0.25 : ahead), -2.5, 2.5) * 0.5 * wide;
    float2 o = p - (fast > 0.5 ? middle * from : 0);
    float2 l = 0;
    if (from > 0.01 || fast <= 0.5) l += (fast <= 0.5 ? 1 : from) * (streaks(o, 96, 0, level) + 0.7 * streaks(o, 57, 31, level));
    if (from < 0.99 && fast > 0.5) {
        float2 way = normalize(aside * wide + 1e-5);
        l += (1 - from) * (across(p, way, 34, 0, level) + 0.7 * across(p, way, 21, 31, level));
    }
    lit += (1 - near) * min(much, 1.5) * smoothstep(0.16, 0.48, r) * (l.x * float3(0.60, 0.66, 0.74) + l.y * float3(0.09, 0.12, 0.17));
    lit *= 1 - 0.34 * level * smoothstep(0.42, 1.02, r);
    return float4(saturate(sqrt(max(lit, 0))), 1);
}

// The camera turns or moves: everything smears along the way it took through the picture, but not the hero. (Speed has its own: `ps_rush`.)
float4 Was[3] : register(c25);      // the camera a picture ago: sideways, up, ahead. Last: how far it has come since
float4 Smear : register(c28);       // how much of that way is smeared
float4 ps_motion(float2 uv : TEXCOORD0, float2 pixel : VPOS) : COLOR {
    float3 c = tex2Dlod(Picture, float4(uv, 0, 0)).rgb;
    float3 p = world(uv, min(far(uv), SKY));
    float3 then = p + float3(Was[0].w, Was[1].w, Was[2].w);
    float3 v = float3(dot(then, Was[0].xyz), dot(then, Was[1].xyz), max(dot(then, Was[2].xyz), View.x));
    float2 smear = (float2(v.x / View.z, -v.y / View.w) / v.z * 0.5 + 0.5 - uv) * Smear.x, wide = float2(Size.z * Size.y, 1);
    float long_ = length(smear * wide), mine = hero(p);
    smear *= min(1, 0.055 / max(long_, 1e-5)) * (1 - mine);
    if (long_ * (1 - mine) * Size.w < 0.75) return float4(c, 1);
    float grain = frac(52.9829189 * frac(dot(floor(pixel), float2(0.06711056, 0.00583715))));
    float3 sum = c * c;
    float all = 1;
    [loop] for (int i = 0; i < 10; i++) {
        float2 at = saturate(uv + smear * ((i + grain) / 10.0 - 0.5));
        // The hero doesn't smear over what is behind it.
        float w = 1 - hero(world(at, far(at)));
        float3 one = tex2Dlod(Picture, float4(at, 0, 0)).rgb;
        sum += one * one * w;
        all += w;
    }
    return float4(sqrt(sum / all), 1);
}

// The super jump gathers: the world goes dark and pale around the hero, light is drawn in; then the burst.
float4 ps_charge(float2 uv : TEXCOORD0) : COLOR {
    float grown = Jump.x, burst = Jump.y;
    float3 c = tex2D(Picture, uv).rgb;
    float2 p = (uv - float2(0.5, 0.53)) * float2(Size.z * Size.y, 1);
    float r = length(p);
    // The hero is what is near and in the middle: that stays bright.
    float behind = Jump.w > 0 ? smoothstep(650, 1100, far(uv)) : smoothstep(0.10, 0.34, r);
    behind = max(behind, smoothstep(0.42, 0.75, r));
    float beat = pow(0.5 + 0.5 * sin(Jump.z * lerp(6, 15, grown)), 6);
    float dark = smoothstep(0, 0.45, grown) * 0.30 + grown * 0.22;
    float3 lit = c * c;
    float grey = light(lit);
    lit = lerp(lit, grey * float3(0.82, 0.92, 1.12), 0.6 * dark * behind);
    lit *= 1 - behind * saturate(dark + grown * 0.30 * smoothstep(0.35, 1.05, r) + 0.08 * beat * grown * r);
    float2 l = lines(p, 74, 0, 0.55 + 0.75 * grown, grown) + 0.8 * lines(p, 41, 50, 0.4 + 0.6 * grown, grown);
    float shown = smoothstep(0.02, 0.3, grown) * lerp(0.04, 1, behind);
    lit += shown * (l.x * float3(1.5, 1.6, 1.7) + l.y * float3(0.30, 0.42, 0.62) * (0.5 + grown));
    // Light gathers around the hero, brighter with every beat.
    lit += behind * grown * grown * (0.16 + 0.22 * beat) * exp(-r * r * 26) * float3(0.75, 0.88, 1.1);
    if (burst > 0) {
        // A flash that is gone at once, and air that is thrown outwards: no ring.
        float gone = 1 - burst;
        lit += pow(burst, 4) * float3(0.55, 0.62, 0.72) * exp(-r * 3.2);
        float2 blast = lines(p, 120, 9, 0.3 + gone * 1.6, 0.8) + lines(p, 63, 23, 0.2 + gone * 1.9, 0.8);
        lit += burst * burst * smoothstep(0.06, 0.22, r) * (blast.x * float3(0.9, 0.95, 1.0) + blast.y * float3(0.16, 0.20, 0.27));
        lit *= 1 - 0.25 * burst * smoothstep(0.35, 1.0, r);
    }
    return float4(saturate(sqrt(lit)), 1);
}

// Smooth edges: finds the ends of the step a pixel is on and moves it by how far along it is (the idea of FXAA).
float4 ps_smooth(float2 uv : TEXCOORD0) : COLOR {
    float2 s = Size.xy;
    float4 m4 = tex2Dlod(Picture, float4(uv, 0, 0));
    float m = light(m4.rgb);
    float n = light(tex2Dlod(Picture, float4(uv + float2(0, -s.y), 0, 0)).rgb), b = light(tex2Dlod(Picture, float4(uv + float2(0, s.y), 0, 0)).rgb);
    float w = light(tex2Dlod(Picture, float4(uv + float2(-s.x, 0), 0, 0)).rgb), e = light(tex2Dlod(Picture, float4(uv + float2(s.x, 0), 0, 0)).rgb);
    float most = max(m, max(max(n, b), max(w, e))), least = min(m, min(min(n, b), min(w, e)));
    float range = most - least;
    if (range < max(0.035, most * 0.11)) return m4;
    float nw = light(tex2Dlod(Picture, float4(uv - s, 0, 0)).rgb), se = light(tex2Dlod(Picture, float4(uv + s, 0, 0)).rgb);
    float ne = light(tex2Dlod(Picture, float4(uv + float2(s.x, -s.y), 0, 0)).rgb), sw = light(tex2Dlod(Picture, float4(uv + float2(-s.x, s.y), 0, 0)).rgb);
    float flat = abs(nw + sw - 2 * w) + 2 * abs(n + b - 2 * m) + abs(ne + se - 2 * e);
    float tall = abs(nw + ne - 2 * n) + 2 * abs(w + e - 2 * m) + abs(sw + se - 2 * b);
    bool lies = flat >= tall;
    float one = lies ? n : w, two = lies ? b : e;
    float step = lies ? s.y : s.x;
    bool first = abs(one - m) >= abs(two - m);
    float edge = 0.5 * ((first ? one : two) + m), slope = 0.25 * max(abs(one - m), abs(two - m));
    step = first ? -step : step;
    float2 on = uv + (lies ? float2(0, step * 0.5) : float2(step * 0.5, 0));
    float2 along = lies ? float2(s.x, 0) : float2(0, s.y);
    float2 left = on - along, right = on + along;
    float dl = 0, dr = 0, stride = 1;
    bool ll = false, rr = false;
    [loop] for (int i = 0; i < 10; i++) {
        if (!ll) dl = light(tex2Dlod(Picture, float4(left, 0, 0)).rgb) - edge;
        if (!rr) dr = light(tex2Dlod(Picture, float4(right, 0, 0)).rgb) - edge;
        ll = abs(dl) >= slope;
        rr = abs(dr) >= slope;
        if (ll && rr) break;
        stride = i < 4 ? 1 : (i < 7 ? 2 : 4);
        if (!ll) left -= along * stride;
        if (!rr) right += along * stride;
    }
    float tl = lies ? uv.x - left.x : uv.y - left.y, tr = lies ? right.x - uv.x : right.y - uv.y;
    float nearer = min(tl, tr);
    bool wrong = ((tl < tr ? dl : dr) < 0) == (m - edge < 0);
    float move = wrong ? 0 : 0.5 - nearer / (tl + tr);
    // A pixel that stands out alone gets some of its neighbours.
    float mean = (2 * (n + b + w + e) + nw + ne + sw + se) / 12;
    float lone = smoothstep(0, 1, saturate(abs(mean - m) / range));
    move = max(move, lone * lone * 0.55);
    return tex2Dlod(Picture, float4(uv + (lies ? float2(0, move * step) : float2(move * step, 0)), 0, 0));
}

// Sharper where there is room for it, so no bright seams appear, then the dark corners and a grain too fine to see that
// keeps the sky from showing bands.
float4 ps_sharp(float2 uv : TEXCOORD0, float2 pixel : VPOS) : COLOR {
    float2 s = Size.xy;
    float3 e = tex2D(Picture, uv).rgb;
    float3 b = tex2D(Picture, uv - float2(0, s.y)).rgb, h = tex2D(Picture, uv + float2(0, s.y)).rgb;
    float3 d = tex2D(Picture, uv - float2(s.x, 0)).rgb, f = tex2D(Picture, uv + float2(s.x, 0)).rgb;
    float3 least = min(e, min(min(b, h), min(d, f))), most = max(e, max(max(b, h), max(d, f)));
    float3 room = sqrt(saturate(min(least, 1 - most) / max(most, 1e-4)));
    float3 w = -room * lerp(0.0, 0.2, Edge.x);
    float3 o = saturate(((b + d + f + h) * w + e) / (1 + 4 * w));
    float2 c = uv * 2 - 1;
    o *= 1 - Edge.y * saturate(dot(c, c) * 0.5 - 0.15);
    float grain = frac(52.9829189 * frac(dot(floor(pixel), float2(0.06711056, 0.00583715)))) - 0.5;
    return float4(o + grain / 255, 1);
}

// --- under water -----------------------------------------------------------------------------------------------------------------
//
// DCUO's water is a sheet with nothing below it. Here is the rest (water.rs): the ground of the sea, which goes down from the land, the
// surface as it is seen from below, water that swallows red first and everything in the end, light that comes down in shafts and plays on
// whatever is there, what floats about, and the air the hero breathes out.
float4 Sea : register(c25);         // how high the surface is over the camera, how deep the water is at most, how bright the day is, time
float4 Chart : register(c26);       // where on the picture of the sea the camera is, and how much of it one of the game's units is
float4 Swim : register(c27);        // how much of all this there is; a splash that just was
float4 Air[24] : register(c32);     // bubbles as seen from the camera, and how large they are

// How far the ground is below the surface: the same as `below` in water.rs. Shade holds how far it is to land.
float below(float2 p) {
    float far_ = max(tex2Dlod(Shade, float4(Chart.xy + p * Chart.zw, 0, 0)).r * 255 - 1, 0) * 200;
    return min(700 + 5300 * (1 - exp(-far_ / 17000)), Sea.y);
}

float dunes(float2 w) { return (noise(w / 870) - 0.5) * 150 + (noise(w / 210) - 0.5) * 34; }

// Light that waves gather into a net. One unit is about three meters.
float net(float2 p, float t) {
    float2 q = p + 0.55 * float2(noise(p * 1.1 + float2(t * 0.31, 3)), noise(p * 1.1 + float2(41, -t * 0.27)));
    float a = 1 - abs(noise(q * 1.25 + float2(t * 0.16, 0)) * 2 - 1), b = 1 - abs(noise(q * 1.9 + float2(17, -t * 0.21)) * 2 - 1);
    float c = a * b;
    c *= c;
    return c * c * 2.6 + c * 0.35;
}

float4 ps_water(float2 uv : TEXCOORD0) : COLOR {
    float t = Sea.w, day = Sea.z;
    float3 first = tex2Dlod(Picture, float4(uv, 0, 0)).rgb;
    // The camera itself can be half out of the water.
    float over = world(uv, View.x * 1.1).z - Sea.x;
    if (over > 0) return float4(lerp(first, float3(0.75, 0.93, 0.96) * (0.25 + 0.75 * day), 0.5 * (1 - smoothstep(0, 2.2, over)) * Swim.x), 1);

    // Everything sways a little.
    float2 at = uv + (float2(noise(uv * 6 + float2(0, t * 0.55)), noise(uv * 6 + float2(31, t * 0.5))) - 0.5) * (0.0055 + 0.02 * Swim.y);
    at = clamp(at, 0.001, 0.999);
    float3 lit = tex2Dlod(Picture, float4(at, 0, 0)).rgb;
    lit *= lit;
    float3 p = world(at, far(at));
    float go = length(p);
    float3 ray = p / go;
    float deep = max(Sea.x, 0);
    const float3 SUN = float3(0.36, -0.28, 0.89);
    float2 lean = SUN.xy / SUN.z;

    // What comes first: something of the game's, the ground, or the surface.
    float what = 0, ts = Sea.x / max(ray.z, 1e-4);
    if (ray.z > 1e-3 && ts < go) { what = 1; go = max(ts, 0); }
    if (ray.z < 0.12) {
        float s = 0, high = 0, slow = max(-ray.z, 0) + 0.30;
        [loop] for (int i = 0; i < 11; i++) {
            high = ray.z * s - (Sea.x - below(ray.xy * s));
            s += clamp(high / slow, -400, 2600);
        }
        [loop] for (int j = 0; j < 4; j++) {
            high = ray.z * s - (Sea.x - below(ray.xy * s) + dunes(At.xy + ray.xy * s));
            s += high / slow;
        }
        if (s > 0 && s < go && s < 15000 && abs(high) < 260) { what = 2; go = s; }
    }
    p = ray * go;
    float2 w = At.xy + p.xy;
    float under = max(Sea.x - p.z, 0);
    float3 left = exp(-under * float3(0.00085, 0.00022, 0.00012));
    float plays = net((w + lean * under) / 310, t) * exp(-under / 2600);

    if (what < 0.5) {
        // Something of the game's: its light comes from above now.
        float3 n = normalize(cross(ddy(p), ddx(p)));
        lit *= lerp(float3(1, 1, 1), left * (1.10 + 1.7 * plays * saturate(n.z * 0.8 + 0.45)), 0.85) * lerp(0.8, 1, day);
        // The water around it shines on it as well.
        lit += float3(0.004, 0.020, 0.024) * day * (0.55 + 0.45 * n.z);
    } else if (what > 1.5) {
        // Sand with ripples, and dark patches where something grows.
        float2 slope = float2(dunes(w + float2(14, 0)) - dunes(w - float2(14, 0)), dunes(w + float2(0, 14)) - dunes(w - float2(0, 14))) / 28;
        float comb = (w.x * 0.83 + w.y * 0.55) / 17 + 7 * noise(w / 310);
        float near = 1 - smoothstep(900, 3200, go);
        slope += float2(0.83, 0.55) * cos(comb) * 0.30 * near;
        float3 n = normalize(float3(-slope, 1));
        float grain = noise(w / 5) * near + 0.5 * (1 - near), wide = noise(w / 1500);
        float3 sand = lerp(float3(0.42, 0.36, 0.24), float3(0.60, 0.53, 0.38), wide) * (0.80 + 0.40 * grain);
        float grows = smoothstep(0.55, 0.72, noise(w / 640 + 9) * 0.62 + noise(w / 150) * 0.38);
        sand = lerp(sand, float3(0.045, 0.085, 0.045) * (0.6 + 0.9 * noise(w / 24)), grows * 0.88);
        lit = sand * left * day * (0.80 * saturate(dot(n, SUN)) + 0.22 + 2.1 * plays * saturate(n.z));
    } else {
        // The surface from below: through a round window right above one sees out, and around it there is only a mirror.
        float2 one = w / 520 + float2(t * 0.17, t * 0.06), two = w / 170 + float2(-t * 0.21, t * 0.26);
        float2 tilt = float2(noise(one + float2(0.12, 0)) - noise(one - float2(0.12, 0)), noise(one + float2(0, 0.12)) - noise(one - float2(0, 0.12))) * 0.9
            + float2(noise(two + float2(0.12, 0)) - noise(two - float2(0.12, 0)), noise(two + float2(0, 0.12)) - noise(two - float2(0, 0.12))) * 0.55;
        float3 n = normalize(float3(tilt, 1));
        float window = smoothstep(0.52, 0.78, dot(ray, n));
        float3 out_ = tex2Dlod(Picture, float4(clamp(at + tilt * float2(0.05, 0.08), 0.001, 0.999), 0, 0)).rgb;
        out_ = lerp(out_ * out_ * 1.15, float3(0.62, 0.90, 1.0) * day, 0.30) + day * 0.9 * pow(saturate(dot(ray, normalize(SUN + float3(tilt * 0.9, 0)))), 90);
        float3 mirror = lerp(float3(0.012, 0.11, 0.15), float3(0.10, 0.42, 0.46), saturate(tilt.x * 2.2 + 0.35)) * day + float3(0.35, 0.65, 0.62) * day * net(w / 260, t * 1.3) * 0.5;
        lit = lerp(mirror, out_, window);
    }

    // The water in between. Straight up it is bright, and down it goes dark.
    float bright = exp(-deep / 3400), up = saturate(ray.z * 0.5 + 0.5);
    float3 water = lerp(float3(0.002, 0.036, 0.100), float3(0.010, 0.215, 0.335), bright) * (0.30 + 1.15 * up * up) * day;
    float3 gone = exp(-go * float3(0.00062, 0.00026, 0.00021));
    lit = lit * gone + water * (1 - exp(-go * 0.00029));

    // Shafts of light, seen in some places on the way, closer together nearby. Far ones are softer: nothing between two places is missed.
    float reach = min(go, 5200), shafts = 0, was = 0;
    float2 dot_ = whole2(uv * Size.zw);
    float start = frac(52.9829189 * frac(dot(dot_, float2(0.06711056, 0.00583715))));
    [loop] for (int k = 0; k < 14; k++) {
        float share = (k + 0.25 + 0.5 * start) / 14, s = reach * share * (0.35 + 0.65 * share);
        float3 q = ray * s;
        float down = Sea.x - q.z;
        float2 from = (At.xy + q.xy + lean * down) / 260;
        float soft = saturate(s / 2600), shaft = noise(from + float2(t * 0.10, 0)) * lerp(noise(from * 2.3 + float2(5, -t * 0.13)), 0.55, soft);
        shafts += smoothstep(0.30 - 0.14 * soft, 0.62 + 0.06 * soft, shaft) * exp(-max(down, 0) / 3000 - s / 3000) * step(0, down) * (s - was);
        was = s;
    }
    lit += shafts / 5200 * float3(0.20, 0.62, 0.62) * day * (0.8 + 1.4 * pow(saturate(dot(ray, SUN) * 0.5 + 0.5), 3));

    // What floats about, in real places: it goes by as one swims.
    [loop] for (int m = 0; m < 5; m++) {
        float s = 110 * exp2(0.85 * m), size = 0.42 * s;
        if (s > go) break;
        float3 q = At.xyz + ray * s + float3(t * 5, t * 3, -t * 4), cell = floor(q / size);
        float2 h = hash2(cell.xy + cell.z * float2(17, 29));
        float3 to = (cell + 0.3 + 0.4 * float3(h, frac(h.x * 7 + h.y * 3))) * size - q;
        float off = length(to - ray * dot(to, ray)), big = s * 0.0011 + 0.22;
        lit += step(h.y, 0.45) * saturate(1 - off / big) * float3(0.30, 0.50, 0.46) * (0.12 + 0.88 * day) * exp(-s / 900) * 0.55 * (0.4 + 0.6 * h.x);
    }

    // Bubbles: dark in the middle, with a bright rim and a spot of light on top.
    [loop] for (int b = 0; b < 24; b++) {
        float4 one = Air[b];
        float along = dot(one.xyz, ray);
        float3 off = ray * along - one.xyz;
        float r = length(off) / max(one.w, 0.01);
        if (r < 1 && along > 20 && along < go) {
            float rim = smoothstep(0.62, 0.94, r) * (1 - smoothstep(0.94, 1.0, r));
            float3 spot_ = off / one.w - (Up.xyz * 0.42 - Right.xyz * 0.25);
            float shine = saturate(1 - length(spot_) * 3.4);
            lit = lit * lerp(1.10, 0.92, r) + (float3(0.45, 0.80, 0.82) * rim * 0.75 + shine * 1.3) * (0.15 + 0.85 * day) * exp(-along / 1800);
        }
    }

    float2 c = uv - 0.5;
    lit *= 1 - 0.55 * dot(c, c);
    lit += Swim.y * float3(0.35, 0.55, 0.58) * day * noise(uv * float2(26, 15) + float2(0, t * 5));
    return float4(lerp(first, saturate(sqrt(max(lit, 0))), Swim.x), 1);
}

// The game's own things as what they are made of: DCUO's pictures have all their light and shade painted on, and nothing says how a surface feels. So that
// is read out of them: what is light in them lies higher, and turns toward the light or away from it; and what is smooth throws some of it back.
float4 Feels : register(c25);       // how much of this there is, how bright it is outside (0 to 1)
float4 From_ : register(c26);       // where the light comes from
float4 Glare : register(c27);       // the color of that light

float4 ps_surface(float2 uv : TEXCOORD0) : COLOR {
    float3 c = tex2Dlod(Picture, float4(uv, 0, 0)).rgb;
    float z = far(uv);
    if (z > 24000) return float4(c, 1);
    float2 x = float2(Size.x, 0), y = float2(0, Size.y);
    float zl = far(uv - x), zr = far(uv + x), zu = far(uv - y), zd = far(uv + y);
    float3 p = world(uv, z), ray = normalize(p), n = facing(uv, p), m = n;
    float away = length(p), near = saturate(1.3 - away / 7000);
    // Not over an edge: there the picture changes because something else begins.
    float even = saturate(2 - abs(zl + zr - 2 * z) / (0.004 * z + 1)) * saturate(2 - abs(zu + zd - 2 * z) / (0.004 * z + 1));
    // People and what moves keep their own look. DCUO's shadows have a grain, and read as bumps it was black dots all over them: so that is taken out first.
    float who = 0;
    [loop] for (int i = 0; i < 12; i++) {
        float3 off = p - Body[i].xyz;
        float beside = dot(off.xy, off.xy);
        if (Body[i].w < 100 && beside < 36100 && off.z > 4 && off.z < 400) who = max(who, saturate((36100 - beside) / 19200));
    }
    if (who > 0.01) {
        // That grain goes like a chessboard, dot by dot: what a dot has in common with those at its corners, and not with those beside it. A line or an edge has none of it.
        float3 beside_ = (tex2Dlod(Picture, float4(uv - x, 0, 0)).rgb + tex2Dlod(Picture, float4(uv + x, 0, 0)).rgb + tex2Dlod(Picture, float4(uv - y, 0, 0)).rgb + tex2Dlod(Picture, float4(uv + y, 0, 0)).rgb) / 4;
        float3 corner = (tex2Dlod(Picture, float4(uv - x - y, 0, 0)).rgb + tex2Dlod(Picture, float4(uv + x - y, 0, 0)).rgb + tex2Dlod(Picture, float4(uv - x + y, 0, 0)).rgb + tex2Dlod(Picture, float4(uv + x + y, 0, 0)).rgb) / 4;
        c -= ((c + corner) / 2 - beside_) * 0.5 * who * even;
    }
    float l = light(c), strong = Feels.x * near * even;
    if (strong > 0.01) {
        float l1 = light(tex2Dlod(Picture, float4(uv - x, 0, 0)).rgb), r1 = light(tex2Dlod(Picture, float4(uv + x, 0, 0)).rgb), u1 = light(tex2Dlod(Picture, float4(uv - y, 0, 0)).rgb), d1 = light(tex2Dlod(Picture, float4(uv + y, 0, 0)).rgb);
        float l2 = light(tex2Dlod(Picture, float4(uv - x * 2.5, 0, 0)).rgb), r2 = light(tex2Dlod(Picture, float4(uv + x * 2.5, 0, 0)).rgb), u2 = light(tex2Dlod(Picture, float4(uv - y * 2.5, 0, 0)).rgb), d2 = light(tex2Dlod(Picture, float4(uv + y * 2.5, 0, 0)).rgb);
        // As a share of how light it is there: the same wall has the same bumps in the sun and in the shade.
        float2 rises = clamp((float2(l1 - r1, u1 - d1) + 0.6 * float2(l2 - r2, u2 - d2)) / (l + 0.10), -0.45, 0.45);
        if (who > 0.01) {
            // Between four dots the grain is gone: what is left to read is folds, seams, muscles and armor.
            float2 e = 1.5 * Size.xy, h = 0.5 * Size.xy;
            float a0 = light(tex2Dlod(Picture, float4(uv + float2(-e.x, -h.y), 0, 0)).rgb) + light(tex2Dlod(Picture, float4(uv + float2(-e.x, h.y), 0, 0)).rgb), b0 = light(tex2Dlod(Picture, float4(uv + float2(e.x, -h.y), 0, 0)).rgb) + light(tex2Dlod(Picture, float4(uv + float2(e.x, h.y), 0, 0)).rgb);
            float a3 = light(tex2Dlod(Picture, float4(uv + float2(-h.x, -e.y), 0, 0)).rgb) + light(tex2Dlod(Picture, float4(uv + float2(h.x, -e.y), 0, 0)).rgb), b3 = light(tex2Dlod(Picture, float4(uv + float2(-h.x, e.y), 0, 0)).rgb) + light(tex2Dlod(Picture, float4(uv + float2(h.x, e.y), 0, 0)).rgb);
            rises = lerp(rises, clamp(float2(a0 - b0, a3 - b3) * 0.9 / (l + 0.10), -0.45, 0.45), who);
        }
        float3 across = world(uv + x, zr) - world(uv - x, zl), down = world(uv + y, zd) - world(uv - y, zu);
        m = normalize(n + (rises.x * normalize(across) + rises.y * normalize(down)) * 1.5 * strong);
    }
    float3 lit = c * c, to = From_.xyz;
    // Everything but people gets the grain that DCUO's small pictures don't have: concrete, asphalt, stone.
    float fine = Feels.x * (1 - who) * saturate(1.25 - away / 2000) * even;
    if (fine > 0.01) {
        float3 w = p + At.xyz;
        float2 g = abs(n.z) > 0.7 ? w.xy : abs(n.x) > abs(n.y) ? w.yz : w.xz;
        float a = noise(g * 0.62), a1 = noise(g * 0.62 + float2(0.8, 0)), a2 = noise(g * 0.62 + float2(0, 0.8)), b = noise(g * 0.21 + 11), d = noise(g * 0.043 + 5), pore = smoothstep(0.80, 0.92, noise(g * 0.37 + 30));
        float3 side = abs(n.z) > 0.7 ? float3(1, 0, 0) : abs(n.x) > abs(n.y) ? float3(0, 1, 0) : float3(1, 0, 0), rise = abs(n.z) > 0.7 ? float3(0, 1, 0) : float3(0, 0, 1);
        m = normalize(m + (side * (a - a1) + rise * (a - a2)) * 0.62 * fine);
        lit *= 1 + fine * ((a - 0.5) * 0.34 + (b - 0.5) * 0.26 + (d - 0.5) * 0.26 - 0.22 * pore);
    }
    // The light of neon signs, windows, lamps and powers falls on whatever is near them: on people most of all.
    float3 tint = c * c / (light(c * c) + 0.10) * 0.42;
    if (Glare.w > 0.5) {
        float2 looks = float2(dot(n, Right.xyz), -dot(n, Up.xyz));
        float3 shine_ = tex2Dlod(Shade, float4(uv + looks * 0.07, 0, 0)).rgb + tex2Dlod(Shade, float4(uv + looks * 0.17, 0, 0)).rgb;
        lit += tint * shine_ * (0.30 + 0.75 * who) * Feels.x;
    }
    if (Feels.z > 0.5 && away < 9000) {
        // Our own lamps.
        float3 glints, lamps = lamplight(p, m, -ray, 0.5, 8, glints);
        lit += (tint * lamps * (0.55 + 0.25 * who) + glints * glints * 0.03) * saturate(1.5 - away / 6000);
    }
    float turned = dot(m - n, normalize(to + float3(0, 0, 0.45)));
    lit *= clamp(1 + 1.25 * turned, 0.45, 1.8);
    // What lies flat has none of this: a pale patch on the street that goes with the camera looks wrong at once (`calm`).
    float most = max(c.r, max(c.g, c.b)), least = min(c.r, min(c.g, c.b)), flat = smoothstep(0.80, 0.96, n.z);
    float plain = 1 - smoothstep(0.20, 0.60, (most - least) / max(most, 0.02)), faces = saturate(-dot(m, ray));
    float rough = lerp(0.34, 0.62, saturate(l * 1.3)), much = Feels.x * (1 - flat) * saturate(1.2 - away / 12000);
    lit += Glare.rgb * min(shines(m, to, -ray, rough), 5) * (0.015 + lit) * 0.30 * much * (0.5 + 0.5 * plain);
    // And at its edges every surface mirrors the sky.
    float3 r = reflect(ray, m);
    lit += mirrored(r, Feels.y) * mirrored(r, Feels.y) * (0.02 + 0.55 * pow(1 - faces, 4)) * (0.06 + l) * much * (0.35 + 0.35 * plain);
    return float4(sqrt(max(lit, 0)), 1);
}

// Light in the air, at half the size: shafts from the sun past whatever stands before it, and the glow around our own lamps.
float4 Beam : register(c26);        // where the sun is, how strong its shafts are
float4 Dust : register(c27);        // their color, and how much dust our lamps light up

float4 ps_beams(float2 uv : TEXCOORD0, float2 pixel : VPOS) : COLOR {
    float z = min(far(uv), 60000);
    float3 ray = normalize(world(uv, 1)), sum = 0;
    float away = z / max(dot(ray, Ahead.xyz), 0.05), turn = frac(52.9829189 * frac(dot(floor(pixel), float2(0.06711056, 0.00583715))));
    if (Dust.w > 0.001) {
        [loop] for (int i = 0; i < 8; i++) {
            // How much of it one looks through: nearest to the lamp there is most.
            float along = dot(Bulb[i].xyz, ray), beside = sqrt(max(dot(Bulb[i].xyz, Bulb[i].xyz) - along * along, 400));
            sum += Tint[i].rgb * Bulb[i].w * (atan((away - along) / beside) + atan(along / beside)) / beside;
        }
        sum *= Dust.w;
    }
    float3 at = onto(Beam.xyz * 100000);
    float toward = saturate(dot(ray, Beam.xyz)), edge = saturate(1.6 - 1.4 * max(abs(at.x - 0.5), abs(at.y - 0.5)));
    if (Beam.w * edge > 0.01 && at.z > 0 && toward > 0.2) {
        float2 way = (at.xy - uv) * 0.94;
        float3 shaft = 0;
        float weight = 1, all = 0;
        [loop] for (int k = 0; k < 30; k++) {
            float2 q = uv + way * (k + turn) / 30;
            // Only the sky gives light.
            float3 c = tex2Dlod(Picture, float4(q, 0, 0)).rgb;
            shaft += c * c * step(SKY * 0.3, far(q)) * step(max(abs(q.x - 0.5), abs(q.y - 0.5)), 0.5) * weight;
            all += weight;
            weight *= 0.965;
        }
        float round = toward * toward;
        round *= round;
        sum += shaft / all * Dust.rgb * Beam.w * edge * round * saturate(away / 2500);
    }
    return float4(sum, 1);
}

// Evens that out, sideways and down.
float4 ps_haze(float2 uv : TEXCOORD0) : COLOR {
    float3 sum = tex2D(Picture, uv).rgb * 0.24;
    sum += (tex2D(Picture, uv + Way.xy * 1.4).rgb + tex2D(Picture, uv - Way.xy * 1.4).rgb) * 0.24;
    sum += (tex2D(Picture, uv + Way.xy * 3.3).rgb + tex2D(Picture, uv - Way.xy * 3.3).rgb) * 0.14;
    return float4(sum, 1);
}

// And the air itself: what is far away fades into it, and it is brightest where the light comes from.
float4 Vapor : register(c28);       // its color, and one over how far one sees
float4 Rays : register(c29);        // the color of the light in it, and how much of that there is

float4 ps_over(float2 uv : TEXCOORD0) : COLOR {
    float3 c = tex2D(Picture, uv).rgb, more = tex2D(Glow, uv).rgb;
    float3 lit = c * c;
    if (Vapor.w > 0) {
        float z = far(uv);
        float3 ray = normalize(world(uv, 1));
        float away = min(z, SKY) / max(dot(ray, Ahead.xyz), 0.05), toward = saturate(dot(ray, Beam.xyz) * 0.5 + 0.5);
        toward *= toward;
        // It is thickest over the ground.
        float thick = 1 - exp(-away * Vapor.w * lerp(1, 0.35, saturate(ray.z * 2.5)));
        if (z > SKY * 0.3) thick *= exp(-max(ray.z, 0) * 7) * 0.5;
        float3 air = Vapor.rgb * (0.8 + 0.4 * (1 - abs(ray.z))) + Rays.rgb * Rays.w * toward * toward * toward;
        lit = lerp(lit, air, thick * 0.62);
    }
    return float4(sqrt(lit + more * (1 - 0.6 * saturate(light(lit)))), 1);
}

// The last look at it, as film would see it: DCUO paints in pure, flat colors, and a camera never does. Strong ones give way where no lamp makes them,
// bright light goes white softly, shadows are cool and light is warm.
float4 Film : register(c25);        // how much of this, how bright, how much grain, a number that is another one each time
float4 ps_film(float2 uv : TEXCOORD0, float2 pixel : VPOS) : COLOR {
    float3 c = tex2D(Picture, uv).rgb, lit = c * c;
    float l = light(lit), most = max(lit.r, max(lit.g, lit.b)), least = min(lit.r, min(lit.g, lit.b)), strong = (most - least) / max(most, 0.001);
    float3 now = lerp(l.xxx, lit, 1 - 0.36 * smoothstep(0.55, 0.98, strong) * smoothstep(0.70, 0.25, most)) * Film.y;
    // Like paint and cloth, and not like plastic: the middle stays, the dark gets room, and nothing burns out.
    now = now * (1.0 + 0.9 * now) / (0.055 / (now + 0.10) * 0.55 + 0.62 + 1.22 * now);
    // A camera that sees a sunny street also sees what is in the shade of its houses.
    now *= 1 + 1.5 * exp(-light(now) * 9);
    l = light(now);
    now = lerp(now, l.xxx, smoothstep(0.55, 1.2, max(now.r, max(now.g, now.b))) * 0.35);
    now *= lerp(float3(0.90, 0.99, 1.13), float3(1.055, 1.0, 0.925), smoothstep(0.02, 0.45, l));
    float3 o = sqrt(saturate(now));
    float2 h = hash2(floor(pixel) + Film.w * float2(37, 91));
    o += (h.x + h.y - 1) * Film.z * (1 - 0.6 * o);
    return float4(saturate(lerp(c, o, Film.x)), 1);
}

// Who stands on a smooth floor of ours is seen in it. Only the game's own people are looked for (Shade: its own depth): the room itself is there already.
float4 ps_floor(float2 uv : TEXCOORD0) : COLOR {
    float3 c = tex2Dlod(Picture, float4(uv, 0, 0)).rgb;
    float z = far(uv);
    float3 p = world(uv, z);
    if (z > 4000 || abs(p.z - Level.x) > 7) return float4(c, 1);
    float3 n = facing(uv, p), ray = normalize(p);
    if (n.z < 0.9) return float4(c, 1);
    float3 back = reflect(ray, float3(0, 0, 1)), lit = c * c;
    float way = 5, before = 0, hit = 0;
    float2 at = 0;
    [loop] for (int i = 0; i < 26; i++) {
        before += way;
        way *= 1.13;
        float3 q = onto(p + float3(0, 0, 2) + back * before);
        if (any(abs(q.xy - 0.5) > 0.497)) break;
        float d = tex2Dlod(Shade, float4(q.xy * Way.xy + Way.zw, 0, 0)).x, there_ = View.x * View.y / max(View.y - d, 1e-6), behind = q.z - there_;
        if (behind > 0 && behind < 46 + way && there_ < far(q.xy) + 4 && there_ < 6000) {
            at = q.xy;
            hit = 1;
            break;
        }
    }
    if (hit > 0.5) {
        float3 seen = 0;
        [loop] for (int k = -2; k <= 2; k++) {
            float3 one = tex2Dlod(Picture, float4(at + float2(0, k * 0.0025), 0, 0)).rgb;
            seen += one * one * 0.2;
        }
        float fades = saturate(1.1 - before / 420), side = 1 - saturate(dot(-ray, n));
        lit = lerp(lit, seen, Level.y * fades * (0.14 + 0.55 * side * side * side));
    }
    return float4(sqrt(lit), 1);
}
