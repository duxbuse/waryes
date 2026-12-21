// Stellar Siege | Original instrumental score. Offline render, 48 kHz stereo.
#include <algorithm>
#include <array>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <map>
#include <random>
#include <vector>
using namespace std;
constexpr int rate = 48000, cycle = 2048;
constexpr float tau = 6.28318530718f;
float beat;
struct Frame {
    float l, r;
};
vector<Frame> dry, send;
vector<float> duck;
mt19937 gen(481);
float randf() { return float(gen()) / float(gen.max()); }
float hz(int midi) { return 440 * exp2f((midi - 69) / 12.f); }
float sat(float x) { return clamp(x, 0.f, 1.f); }
float smooth(float x) {
    x = sat(x);
    return x * x * (3 - 2 * x);
}
float gaussian(float x) { return expf(-x * x); }
void init(int bpm, int beats) {
    beat = 60.f / bpm;
    dry.resize(int(rate * (beats * beat + 4)));
    send.resize(dry.size());
    duck.resize(dry.size(), 1);
}
struct Channel {
    int start;
    float l, r, room;
    Channel(float when, float amp, float pan, float wet) {
        start = lround(when * rate);
        l = amp * sqrtf(1 - pan);
        r = amp * sqrtf(1 + pan);
        room = wet;
    }
    void add(int i, float v) {
        i += start;
        if (unsigned(i) >= dry.size())
            return;
        dry[i].l += l * v;
        dry[i].r += r * v;
        send[i].l += room * l * v;
        send[i].r += room * r * v;
    }
};

// One wavetable per register and vowel. Detuning, different start times and
// independent vibrato keep the choir from sounding like a single oscillator.
enum Voice { AH, OO, BOW, HORN, REED };
using Wave = array<float, cycle + 1>;
const Wave &wave(Voice v, int midi) {
    static map<pair<int, int>, Wave> cache;
    auto [it, fresh] = cache.try_emplace({v, midi});
    Wave &w = it->second;
    if (fresh) {
        float energy = 0;
        for (int n = 1; n <= 90; n++) {
            float f = n * hz(midi);
            if (f > 8200)
                break;
            float a;
            if (v == AH || v == OO) {
                float a1 = v == AH ? 625 : 325, a2 = v == AH ? 1050 : 770;
                a = (.1f + 2.1f * gaussian((f - a1) / 145) + 1.2f * gaussian((f - a2) / 190) +
                     .45f * gaussian((f - 2400) / 240) + .27f * gaussian((f - 3180) / 300)) /
                    powf(n, .92f);
                if (n == 1)
                    a += .52f;
            } else if (v == BOW) {
                a = (.65f + .7f * gaussian((f - 530) / 310) + 1.2f * gaussian((f - 2550) / 850)) /
                    powf(n, .96f);
            } else if (v == HORN) {
                a = (1 + .7f * gaussian((f - 690) / 410)) * expf(-f / 1800) / powf(n, .67f);
            } else
                a = (n % 2 ? 1.f : .23f) * expf(-f / 2900) / powf(n, .87f);
            energy += a * a;
            float p = randf() * tau;
            for (int i = 0; i < cycle; i++)
                w[i] += a * sinf(p + tau * i * n / cycle);
        }
        for (float &x : w)
            x /= sqrtf(energy);
        w[cycle] = w[0];
    }
    return w;
}
void line(Voice v, float at, int note, float beats, float vol, float pan = 0) {
    const Wave &w = wave(v, note);
    bool choir = v <= OO;
    int copies = choir ? 8 : v == BOW ? 5 : 3;
    for (int k = 0; k < copies; k++) {
        float d = beats * beat, rel = choir ? .36f : .16f;
        float att = min(d * .42f, (choir      ? .28f
                                   : v == BOW ? .145f
                                              : .048f) *
                                      (.78f + .52f * randf()));
        float wait = randf() * (choir ? .075f : .02f);
        Channel c(at * beat + wait, vol / sqrtf(copies),
                  clamp(pan + (.93f * k / (copies - 1) - .465f), -.96f, .96f), choir ? .57f : .31f);
        float step = hz(note) * cycle / rate * (1 + (k - (copies - 1) * .5f) * .0022f);
        float ptr = randf() * (cycle - 1), vibrato = tau * (4.35f + 1.2f * randf()),
              phase = randf() * tau;
        float bend = (randf() - .66f) * .023f, last = 0;
        for (int i = 0; i < (d + rel) * rate; i++) {
            float t = float(i) / rate;
            float weight =
                smooth(t / att) * smooth((d + rel - t) / rel) * (.85f + .15f * sinf(t * 3 + phase));
            int j = int(ptr);
            float x = w[j] + (ptr - j) * (w[j + 1] - w[j]);
            last += (x - last) * (.25f + .29f * weight);
            c.add(i, weight * last);
            ptr += step * (1 + .0036f * min(t * 4, 1.f) * sinf(vibrato * t + phase) +
                           bend * max(1 - t * 9, 0.f));
            if (ptr >= cycle)
                ptr -= cycle;
        }
    }
}

// Struck strings and church bells. A hammer excites progressively shorter,
// stretched partials. The bell adds a low hum and an inharmonic tierce.
void ring(float at, int midi, float vol, float pan, bool bell = false) {
    Channel c(at * beat, vol, pan, bell ? .61f : .37f);
    const float ratios[] = {.5f, 1, 1.196f, 1.501f, 2, 2.706f, 3.004f, 3.87f, 4.11f, 5.43f};
    for (int h = 0; h < 10; h++) {
        float f = hz(midi) * (bell ? ratios[h] : (h + 1) * sqrtf(1 + .00043f * h * h));
        float len = (bell ? 7.f : 4.5f) / (1 + .28f * h);
        float amp = (bell && h == 1 ? 1.4f : 1.f) / powf(1 + h, 1.17f);
        float p = tau * randf(), decay = expf(-6 / (rate * len));
        for (int i = 0; i < len * rate; i++) {
            float t = float(i) / rate;
            c.add(i, sat(t * 380) * amp * sinf(p + t * tau * f) * (.76f + .24f * cosf(3.4f * t)));
            amp *= decay;
        }
    }
}

// A centred bass stop for the choir and a shorter plucked articulation for
// the waltz and march. The octave and twelfth carry the line on small speakers.
float bassHz(int root) {
    while (root > 34)
        root -= 12;
    return hz(root);
}

void pedal(float at, int root, float beats, float level, bool pluck = false) {
    Channel c(at * beat, level, 0, .032f);
    float d = beats * beat, freq = bassHz(root);
    float attack = pluck ? .012f : min(.21f, d * .27f);
    float release = pluck ? .08f : .16f;
    for (int i = 0; i < (d + release) * rate; i++) {
        float t = float(i) / rate;
        float p = tau * freq * t;
        float weight = smooth(t / attack) * smooth((d + release - t) / release);
        float swell = pluck ? expf(-1.35f * t) : .87f + .13f * sinf(t * 2.6f);
        float colour = pluck ? .37f + .63f * expf(-4 * t) : .84f;
        float body = .72f * sinf(2 * p + .32f) + .66f * sinf(3 * p - .21f) + .42f * sinf(4 * p);
        c.add(i, weight * swell * (sinf(p) + colour * body));
    }
}

// Two independently picked guitars, each driven through a nonlinear preamp,
// a high-pass and three low-pass poles, plus a centre bass guitar.
void riff(float at, int midi, float duration, float vol, bool open = false, bool octave = false) {
    for (int side = -1; side <= 1; side++) {
        bool bass = side == 0;
        Channel c(at * beat + (.006f + .002f * randf()) * (side + 1), vol * (bass ? 1.18f : .72f),
                  side * .77f,
                  bass   ? .03f
                  : open ? .18f
                         : .075f);
        float freq = bass ? bassHz(midi) : hz(midi) * (1 + side * .0021f);
        float p = 0, q = randf() * .33f, prev = 0, hp = 0, a = 0, b = 0, d = 0;
        float len = duration * beat, rel = open ? .074f : .023f;
        for (int i = 0; i < (len + rel) * rate; i++) {
            float t = float(i) / rate;
            p += tau * freq / rate *
                 (1 + .019f * max(1 - 18 * t, 0.f) + .0015f * sinf(24 * t + side));
            float buzz = sinf(2 * p + q) * .39f + sinf(3 * p - .3f) * .21f + sinf(5 * p) * .14f +
                         sinf(7.01f * p) * .08f;
            float pick = (randf() - .5f) * .41f * sat(1 - t * 42);
            float x = sinf(p) + buzz * (.5f + .5f * sat(1 - t * 6)) + pick;
            if (!bass) {
                float f = p * (octave ? 2.003f : 1.4983f) + q;
                x += .78f * sinf(f) + .31f * sinf(2 * f) + .17f * sinf(3 * f) +
                     .5f * sinf(2.004f * p);
            }
            float env = expf(-t * (open ? .88f : 5.f));
            x = tanhf(x * env * (bass ? 1.32f : 3.9f));
            hp = (bass ? .997f : .987f) * (hp + x - prev);
            prev = x;
            float k = bass ? .073f : .36f;
            a += k * (hp - a);
            b += k * (a - b);
            d += k * (b - d);
            float out = bass ? (1.11f * sinf(p) + .59f * sinf(2 * p) + .62f * sinf(3 * p) +
                                .32f * sinf(4 * p)) *
                                       env +
                                   .74f * d
                             : d + .34f * (a - d);
            c.add(i, out * sat(t * 600) * smooth((len + rel - t) / rel) * (.62f + .38f * env));
        }
    }
}
enum Drum { KICK, SNARE, HAT, CRASH, FLOOR, STEP, RIDE, ANVIL };
void hit(Drum kind, float at, float vol, float pan = 0, float pitch = 1) {
    const float lengths[] = {.49f, .46f, .127f, 2.2f, .99f, .49f, .56f, 1.4f};
    float len = lengths[kind];
    Channel c(at * beat + .004f * randf(), vol, pan,
              kind == KICK    ? .053f
              : kind == FLOOR ? .42f
                              : .24f);
    float slow = 0, fast = 0, mid = 0, tone = 0;
    pitch *= .986f + .028f * randf();
    for (int i = 0; i < len * rate; i++) {
        float t = float(i) / rate;
        float n = randf() * 2 - 1;
        slow += .092f * (n - slow);
        fast += .72f * (n - fast);
        mid += .32f * (n - mid);
        float s = 0;
        if (kind == KICK || kind == FLOOR) {
            bool kick = kind == KICK;
            tone +=
                tau / rate * pitch * ((kick ? 44 : 62) + 87 * expf(-55 * t) + 190 * expf(-330 * t));
            s = ((kick ? 1.57f : 1.48f) * sinf(tone) + .62f * sinf(tone * (kick ? 2.01f : 1.63f)) +
                 .48f * sinf(tone * (kick ? 2.97f : 2.24f))) *
                expf(-(kick ? 10 : 4.6f) * t);
            s += (.64f * fast + .84f * mid) * expf(-110 * t);
        } else if (kind == SNARE || kind == STEP) {
            float w = tau * t * pitch * (kind == STEP ? 74 : 156);
            s = (1.22f * sinf(w) + .48f * sinf(1.62f * w) + .24f * sinf(2.28f * w)) * expf(-17 * t);
            s += (kind == STEP ? 3 * slow : 1.39f * (fast - slow) + .29f * (n - fast)) *
                 expf(-14 * t);
            if (kind == STEP)
                s +=
                    1.8f * mid * expf(-68 * abs(t - .043f)) + .75f * sinf(.64f * w) * expf(-11 * t);
        } else if (kind == ANVIL) {
            s = .8f * (n - slow) * expf(-75 * t);
            for (float f : {620.f, 1020.f, 1655.f, 1922.f, 3276.f})
                s += .18f * sinf(tau * t * f * pitch) * expf(-5 * t);
        } else {
            float w = tau * t * pitch;
            s = (.79f * (n - mid) + .61f * (fast - slow) +
                 .09f * sinf(4630 * w + sinf(910 * w) * 1.6f) +
                 .07f * sinf(7011 * w + .7f * sinf(1039 * w))) *
                expf(-6 * t / len);
        }
        c.add(i, s * sat(1800 * t) * sat((len - t) * 65));
    }
    if (kind == KICK) {
        for (int i = c.start; i < c.start + int(rate * .12f) && i < int(duck.size()); i++)
            duck[i] = min(duck[i], 1 - .17f * sat(vol) * (1 - (i - c.start) / (rate * .12f)));
    }
}

// Signed roots denote major (+) and minor (-) harmony.
void choir(float time, int chord, float length, float gain, Voice vowel) {
    int r = abs(chord), third = chord > 0 ? 4 : 3;
    line(vowel, time, r, length, 1.02f * gain, -.07f);
    line(vowel, time, r + 7, length, .69f * gain, .18f);
    line(vowel, time, r + 12 + third, length, .55f * gain, -.24f);
    line(vowel, time, r + 19, length, .33f * gain, .28f);
}
void crash(float at) {
    hit(CRASH, at, .43f, -.38f);
    hit(FLOOR, at, 1.12f, .22f, .81f);
}
void fill(float at, float gain = 1) {
    for (int i = 0; i < 6; i++)
        hit(i < 2 ? SNARE : FLOOR, at + i / 6.f, (i % 2 ? .56f : .87f) * gain, .17f * i - .4f,
            1.6f - .14f * i);
}
void kit(float t, int bar, int kicks, bool half = false) {
    // Low bit = first sixteenth. Each accent pattern follows the guitar part.
    for (int i = 0; i < 16; i++)
        if (kicks & (1 << i))
            hit(KICK, t + i * .25f, i % 4 == 0 ? 1.77f : 1.23f);
    if (half)
        hit(SNARE, t + 2, 1.17f, -.08f);
    else {
        hit(SNARE, t + 1, 1.05f, -.08f);
        hit(SNARE, t + 3, 1.14f, -.08f);
        if (bar % 2)
            hit(SNARE, t + 2.75f, .24f, -.1f);
    }
    for (int i = 0; i < 8; i++)
        hit(bar % 8 >= 4 && !(i % 2) ? RIDE : HAT, t + .5f * i, i % 2 ? .13f : .24f, .39f,
            1 + .03f * (i % 3));
    if (bar % 4 == 0)
        crash(t);
    if (bar % 8 == 7)
        fill(t + 3);
}

// I. Cold Abbey. A toll in D, two antiphonal phrases and a full choir reprise.
void abbey() {
    init(70, 40 * 4);
    int chords[] = {-38, 34, -36, -38, 39,  34, 33, -38, -38, -38, 39,  34, -43, -38,
                    39,  33, -38, 34,  -43, 33, 39, -38, 34,  33,  -43, 39, 34,  33,
                    -38, 39, 33,  33,  -38, 34, 39, 33,  -38, 39,  -38, -38};
    int hymn[] = {62, 65, 63, 62, 67, 65, 61, 62, 69, 70, 67, 65, 67, 62, 63, 61};
    for (int b = 0; b < 40; b++) {
        int t = 4 * b, c = chords[b], r = abs(c);
        if (b % 8 == 0 || b == 38)
            ring(t, b == 24 ? 57 : 50, .49f, -.21f, true);
        pedal(t, r, 3.87f, b < 8 || b >= 36 ? .42f : .55f);
        line(BOW, t, r - 12, 4, .35f);
        if (b != 0 && b < 39)
            choir(t, c, 3.85f,
                  b < 8    ? .35f
                  : b < 16 ? .52f
                  : b < 24 ? .34f
                           : .61f,
                  b < 8 || b >= 36 || b == 22 ? OO : AH);
        if (b >= 4 && b < 36) {
            int n = hymn[b % 16];
            if (b >= 16 && b < 24)
                n = r + 19;
            if (b >= 24 && b < 32)
                n = r + 12 + (c > 0 ? 4 : 3);
            line(b < 16 ? REED : BOW, t + .17f, n, 2.5f, .29f, .19f);
            line(OO, t + .05f, n - 12, 3.38f, .24f, -.3f);
            if (b % 2 == 0)
                line(BOW, t + 2.8f, n + (n == 61 ? 1 : n == 62 ? 3 : -2), 1.08f, .16f, .3f);
            if (b % 2)
                ring(t + 3, r + 19, .18f, .39f);
        }
        if (b >= 8 && b < 36) {
            hit(FLOOR, t, 1.25f, -.16f, .74f);
            if (b >= 16 && b < 32) {
                for (int j : {0, 3, 4, 6})
                    line(BOW, t + j * .5f, r + (j == 3 ? 7 : 0), .39f, .32f, -.28f);
                hit(FLOOR, t + 1.5f, .59f, .17f, 1.25f);
                hit(FLOOR, t + 2.5f, .78f, -.26f);
                hit(KICK, t, 1.1f);
                if (b % 4 == 3)
                    fill(t + 3, .63f);
            }
            if (b == 8 || b == 24 || b == 32)
                crash(t);
            if (b >= 24)
                line(HORN, t, r + 7, 3.4f, .34f);
        }
    }
}

// II. Iron Procession. A staggered five-beat tread against the four-beat march.
void procession() {
    init(112, 60 * 4);
    int march[] = {-35, 36, -35, 38, 31, 36, 30, -35};
    int calls[] = {59, 60, 59, 54, 55, 52, 58, 59};
    for (int b = 0; b < 60; b++) {
        int t = b * 4, m = b % 8, c = march[m], r = abs(c);
        if (b >= 56)
            r = b == 56 ? 36 : 35;
        if (b < 8 || (b >= 32 && b < 40)) {
            pedal(t, r, 1.32f, .82f, true);
            pedal(t + 1.5f, r, .38f, .48f, true);
            pedal(t + 2, r, 1.85f, .59f);
        }
        if (b < 16 || b >= 32) {
            for (int j = 0; j < 4 && b < 59; j++) {
                hit(STEP, t + j, .79f, j % 2 ? .31f : -.32f);
                if ((t + j) % 5 == 0)
                    hit(ANVIL, t + j, .29f, -.28f);
            }
        }
        if (b >= 4 && b < 56) {
            if (b < 8 || b >= 32)
                line(HORN, t, r + 7, 1.35f, .32f, -.34f);
            if ((b >= 16 && b < 24) || (b >= 40 && b < 56)) {
                line(HORN, t, calls[m] - 12, 2.43f, .52f, -.09f);
                line(HORN, t + 2.55f, calls[(m + 1) % 8] - 12, 1.14f, .4f, .23f);
                choir(t, c, 3.67f, .36f, AH);
            }
            if (b < 8 || (b >= 32 && b < 40)) {
                for (int i = 0; i < 16; i++)
                    if (i % 2 == 0 || m == 7 || i == 13)
                        hit(SNARE, t + .25f * i, i % 4 ? .18f : .58f, .12f, 1.14f);
                if (b >= 32)
                    choir(t, c, 3.6f, .42f, OO);
                continue;
            }
            int base = (b >= 16 && b < 24) || b >= 40 ? r : 35;
            kit(t, b, m % 2 ? 0x12c9 : 0x4911, b >= 24 && b < 32);
            riff(t, base, .69f, .86f, true);
            riff(t + .75f, base, .2f, .81f);
            riff(t + 1, base, .35f, .76f);
            riff(t + 1.5f, m == 6 ? 36 : base, .44f, .7f);
            if (m % 2) {
                riff(t + 2, r, 1.29f, .88f, true);
                riff(t + 3.5f, m == 7 ? 30 : 36, .43f, .78f);
            } else {
                riff(t + 2.25f, r, .38f, .82f);
                riff(t + 2.75f, r, .21f, .69f);
                riff(t + 3, r + 7, .7f, .88f, true);
            }
        } else if (b >= 56) {
            if (b < 59) {
                crash(t);
                riff(t, r, 2.8f, .89f, true);
            }
            line(BOW, t, 35, 4, .47f);
        } else
            line(BOW, t, 35, 4, .31f);
    }
}

// III. Scorched Earth. Displaced sixteenth notes, a double-kick sprint and
// an exposed half-time middle eight with a growling resonant bass.
void growl(float when, int midi, float beats, float level) {
    Channel c(beat * when, level, 0, .075f);
    float p = 0, d = beats * beat;
    for (int i = 0; i < d * rate; i++) {
        float t = float(i) / rate;
        p += tau * hz(midi) / rate;
        float amt = 1.28f + 1.1f * cosf(t * tau / beat);
        float x = sinf(p + amt * sinf(2.001f * p) + .46f * sinf(p * 4.99f));
        float sub = tau * bassHz(midi) * t;
        c.add(i, sat(t * 211) * sat((d - t) * 76) *
                     (.64f * tanhf(1.5f * x) + 1.20f * sinf(sub) + .56f * sinf(2 * sub) +
                      .57f * sinf(3 * sub)));
    }
}
void scorch() {
    init(168, 88 * 4);
    int roots[] = {33, 33, 34, 33, 39, 34, 36, 31};
    int run[] = {0, 0, 12, 0, 6, 0, 1, 0, 0, 0, 7, 0, 3, 0, 1, 0};
    for (int b = 0; b < 88; b++) {
        int t = b * 4, m = b % 8, r = roots[m];
        if (b < 8 || (b >= 40 && b < 48)) {
            growl(t, r, 1.46f, .76f);
            growl(t + 1.5f, r + 12, .49f, .57f);
            growl(t + 2, r, 1.83f, .62f);
            if (b >= 4) {
                kit(t, b, 0x4349, true);
                if (b < 8)
                    riff(t + 2, 34, .8f, .71f, true);
            }
            if (b >= 40)
                line(OO, t, r + 19, 3.63f, .32f);
        } else if (b >= 84) {
            if (b <= 86) {
                crash(t);
                riff(t, 33, 2.87f, .98f, true);
            }
            if (b == 86)
                hit(ANVIL, t + 2, .55f);
        } else if ((b >= 24 && b < 40) || (b >= 64 && b < 80)) {
            kit(t, b, m % 2 ? 0xffff : 0x3f3f);
            for (int j = 0; j < 8; j++)
                riff(t + j * .5f, r + run[(b % 2) * 8 + j], j % 4 == 2 ? .46f : .34f, .76f,
                     j % 4 == 2, true);
            if ((b >= 32 && b < 40) || b >= 72) {
                line(REED, t, r + 24, 1.4f, .36f, .19f);
                line(REED, t + 1.5f, r + 25, .43f, .35f, .19f);
                line(BOW, t + 2, r + 19, 1.75f, .51f, -.2f);
            }
        } else {
            int mask = m % 2 ? 0x6363 : 0x4b4b;
            if (b >= 48 && b < 56)
                mask = 0x4189;
            kit(t, b, mask, b >= 48 && b < 56);
            for (int j = 0; j < 16; j++)
                if (mask >> j & 1) {
                    int n = j == 14 ? r + 6 : j == 9 ? r + 1 : j == 6 ? 39 : 33;
                    riff(t + j * .25f, n, j == 14 ? .44f : .195f, .95f, j == 14);
                }
            if (b % 4 == 3)
                hit(ANVIL, t + 3.5f, .44f, .53f);
            if (b >= 48)
                growl(t, r, 3.7f, .35f);
        }
    }
}

// IV. Blackwater Vigil. A minor-key waltz with a high bell answer. The
// left hand drops out for the unaccompanied vocal passage in bars 33–36.
void vigil() {
    init(82, 60 * 3);
    int changes[] = {-40, 36, 31, 35, -40, -33, 36, 35, -40, 38, 36, 31, -33, -40, 35, 35};
    int tune[] = {71, 72, 71, 66, 67, 69, 67, 66, 64, 66, 67, 62, 64, 59, 63, 66};
    for (int b = 0; b < 60; b++) {
        int t = 3 * b, m = b % 16, c = b >= 56 ? -40 : changes[m], r = abs(c);
        if (b < 32 || b >= 36) {
            if (b < 58) {
                pedal(t, r, 1.92f, .72f, true);
                pedal(t + 2, b % 4 == 3 ? r + 7 : r, .86f, .36f);
            }
            ring(t, r, .6f, -.13f);
            if (b < 57) {
                ring(t + .525f, r + 7, .32f, .09f);
                ring(t + 1, r + 12 + (c > 0 ? 4 : 3), .31f, .19f);
                if (b % 2 || b >= 24)
                    ring(t + 1.49f, r + 19, .26f, -.28f);
                if (b >= 8)
                    ring(t + 2.05f, r + 12, .24f, -.24f);
                if (b % 4 == 1)
                    ring(t + 2.52f, r + 19, .2f, .39f);
            }
        }
        if (b >= 4 && b < 56) {
            int n = tune[m];
            line(b >= 32 && b < 40 ? OO : BOW, t + .06f, n - 12, 2.08f, .37f, .14f);
            if (m % 2 == 1)
                line(BOW, t + 2, tune[(m + 1) % 16] - 12, .82f, .23f);
            if ((b >= 16 && b < 32) || (b >= 40 && b < 48)) {
                hit(FLOOR, t, 1.12f, -.23f, .73f);
                hit(STEP, t + 2, .39f, .17f);
                if (b % 4 == 3)
                    hit(FLOOR, t + 2.5f, .72f, .33f, 1.14f);
            }
            if (b >= 12 && b < 52)
                choir(t, c, 2.81f, b >= 32 && b < 48 ? .42f : .25f, b >= 36 && b < 48 ? AH : OO);
            if ((b >= 24 && b < 32) || b >= 40)
                ring(t, n, .26f, .26f, b % 4 == 0);
        }
        if (b >= 36 && b < 52)
            line(BOW, t, r - 12, 2.79f, .36f);
        if (b == 56)
            ring(t, 64, .42f, .03f, true);
    }
}

// V. No Sun Tomorrow. A four-syllable choir call, gallops in C minor,
// a quieter second verse, then choir over the final double-time chorus.
void night() {
    init(148, 80 * 4);
    int sequence[] = {-36, 32, 37, -36, 39, -41, 37, 31};
    int upper[] = {67, 68, 65, 63, 67, 68, 65, 62};
    for (int b = 0; b < 80; b++) {
        int t = 4 * b, m = b % 8, c = sequence[m], r = abs(c);
        if (b >= 76) {
            if (b == 76 || b == 78) {
                crash(t);
                riff(t, 36, 3.3f, .92f, true);
                choir(t, -36, 5, .59f, AH);
            }
            continue;
        }
        bool chant = b < 8 || (b >= 24 && b < 40) || b >= 56;
        bool hymn = b >= 40 && b < 48;
        if (chant) {
            choir(t, c, 1.35f, .59f, AH);
            choir(t + 1.5f, c, .91f, .52f, OO);
            choir(t + 2.5f, c, m % 2 ? 1.35f : .76f, .63f, AH);
            if (!(m % 2))
                choir(t + 3.43f, c, .51f, .49f, AH);
            line(BOW, t, upper[m], 2.35f, .32f, .17f);
            line(BOW, t + 2.5f, upper[(m + 1) % 8], 1.35f, .26f, .17f);
        }
        if (b < 8 || hymn) {
            pedal(t, r, 1.36f, .62f);
            pedal(t + 1.5f, r, 2.35f, .49f);
            line(BOW, t, r - 12, 3.99f, .51f);
            hit(FLOOR, t, 1.18f, -.26f, .77f);
            if (hymn) {
                choir(t, c, 3.68f, .44f, OO);
                ring(t + 1.52f, upper[m], .32f, .17f);
                ring(t + 2.53f, r + 19, .31f, -.29f);
            }
            if (b >= 4) {
                hit(FLOOR, t + 1.5f, 1.08f, .19f);
                hit(FLOOR, t + 2.5f, .97f, -.3f, 1.3f);
                if (m == 7)
                    fill(t + 3);
            }
        } else if (chant) {
            kit(t, b, b < 32 ? 0x4949 : 0xdddd, b < 32);
            riff(t, r, 1.39f, .82f, true);
            riff(t + 1.5f, r, .91f, .77f, true);
            riff(t + 2.5f, r + 7, .77f, .79f, true);
            riff(t + 3.5f, r, .33f, .72f);
            if (b >= 64)
                line(HORN, t, r + 12, 3.52f, .33f, -.14f);
        } else {
            kit(t, b, 0xdddd);
            for (int j = 0; j < 4; j++) {
                int n = j == 3 ? r + 7 : 36;
                riff(t + j, j == 0 ? r : n, .38f, .81f, j == 0);
                riff(t + j + .5f, n, .17f, .75f);
                riff(t + j + .75f, n, .19f, .78f);
            }
            if (b >= 16) {
                line(HORN, t, r + 7, 1.31f, .39f, .28f);
                line(HORN, t + 1.5f, r + 12, .78f, .32f, .28f);
                line(HORN, t + 2.5f, r + 7, 1.22f, .39f, .28f);
            }
        }
    }
}

// A forward and backward pass keeps the low-end blend in phase with the
// original performance. Work offline so no equaliser runs on the game thread.
vector<Frame> lowpass(float cutoff) {
    vector<Frame> filtered(dry);
    float a = 1 - expf(-tau * cutoff / rate);
    Frame state{};
    auto step = [&](Frame &s) {
        state.l += a * (s.l - state.l);
        state.r += a * (s.r - state.r);
        s = state;
    };
    for (auto &sample : filtered)
        step(sample);
    for (auto it = filtered.rbegin(); it != filtered.rend(); ++it)
        step(*it);
    return filtered;
}

void tone() {
    auto lows = lowpass(145);
    auto warmth = lowpass(320);
    auto presence = lowpass(2100);
    for (size_t i = 0; i < dry.size(); i++) {
        float mid = .5f * (lows[i].l + lows[i].r);
        auto blend = [mid](float x, float bass, float body, float top) {
            return .72f * x + .28f * top + .26f * body + .90f * mid - .68f * bass;
        };
        dry[i].l = blend(dry[i].l, lows[i].l, warmth[i].l, presence[i].l);
        dry[i].r = blend(dry[i].r, lows[i].r, warmth[i].r, presence[i].r);
    }
}

// Damped hall, stereo decorrelation and a linked bus compressor.
void master() {
    for (int channel = 0; channel < 2; channel++) {
        vector<float> hall(dry.size());
        for (int delay : {1493, 1699, 1973, 2113, 2371, 2687, 3041, 3313}) {
            delay += channel * 137;
            float lp = 0;
            vector<float> tap(delay);
            for (size_t i = 0; i < hall.size(); i++) {
                float &old = tap[i % delay];
                lp += .39f * (old - lp);
                hall[i] += old * .269f;
                old = .72f * (channel ? send[i].l : send[i].r) +
                      .28f * (channel ? send[i].r : send[i].l) + lp * .835f;
            }
        }
        for (int delay : {641, 487, 313, 167}) {
            vector<float> tap(delay);
            for (size_t i = 0; i < hall.size(); i++) {
                float &x = tap[i % delay];
                float y = x - .56f * hall[i];
                x = hall[i] + .56f * y;
                hall[i] = y;
            }
        }
        for (size_t i = 0; i < hall.size(); i++)
            (channel ? dry[i].r : dry[i].l) += hall[i];
    }
    tone();
    float left = 0, right = 0, power = .1f;
    for (size_t i = 0; i < dry.size(); i++) {
        auto &[l, r] = dry[i];
        left += .00285f * (l - left);
        right += .00285f * (r - right);
        l -= left;
        r -= right;
        float rms = .5f * (l * l + r * r);
        power += (rms - power) * (rms > power ? .0017f : .000085f);
        float gain = .32f * duck[i] / powf(.28f + power, .22f);
        float fade = smooth(i / (.055f * rate)) * smooth((dry.size() - i) / (3.8f * rate));
        l = fade * tanhf(l * gain);
        r = fade * tanhf(r * gain);
    }
    fwrite(dry.data(), sizeof(Frame), dry.size(), stdout);
}
int main(int argc, char **argv) {
    if (argc != 2)
        return 1;
    switch (atoi(argv[1])) {
    case 1:
        abbey();
        break;
    case 2:
        procession();
        break;
    case 3:
        scorch();
        break;
    case 4:
        vigil();
        break;
    case 5:
        night();
        break;
    default:
        return 1;
    }
    master();
}
