"""Original, generated audio for the promo films: a music bed and sound effects, all synthesised here.

Nothing is sampled or taken from a third-party track. The output is deterministic (seeded noise, no clock) and is
original work of the Snipdeck project, owned by the project and released with it under the repository licence.

    bed   soft pad, plucked arpeggio with an echo, sub bass, 4-on-the-floor kick, off-beat hats; 105 BPM, A minor
          (Am - F - C - G), in sections that follow the film: intro, build, drop, breakdown + riser, montage, outro
    sfx   click (cursor), whoosh (push / zoom / wipe), pop (callout), key ticks (typing), riser, end-card resolve
    mix   the bed ducks under the sfx and pumps lightly under the kick; fades; two-pass loudnorm to -14 LUFS,
          true peak under -1 dBTP after AAC (limiter ceiling -3 dBFS); AAC 192k, 48 kHz stereo (done by promo_video.py)

`--music PATH` (promo_video.py) swaps only the bed for a licensed track; the sfx and the ducking stay.
"""

import math
import subprocess
import tempfile
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np

SR = 48000
BPM = 105.0
BEAT = 60.0 / BPM
BAR = 4 * BEAT
CHORDS = (  # Am, F, C, G as (root, tones) in Hz
    (55.00, (220.00, 261.63, 329.63)),
    (43.65, (174.61, 220.00, 261.63)),
    (65.41, (261.63, 329.63, 392.00)),
    (49.00, (196.00, 246.94, 293.66)),
)


def snap(t: float) -> float:
    """Nearest beat on the grid; chapter cuts are placed with this."""
    return round(t / BEAT) * BEAT


def snap_down(t: float) -> float:
    """The last beat at or before t, so a transition never gets shorter than asked."""
    return math.floor(t / BEAT + 1e-6) * BEAT


@dataclass
class Events:
    """Sync points in output seconds (from the timeline), shared by all cuts' generators and the review notes."""

    clicks: list = field(default_factory=list)
    whooshes: list = field(default_factory=list)
    pops: list = field(default_factory=list)
    keys: list = field(default_factory=list)
    build: float = 0.0  # chapter 01 starts: arpeggio and hats come in
    drop: float = 0.0  # chapter 02 starts: kick and bass
    breakdown: float = 0.0  # the beat grid point where the kick drops out before the montage
    montage: float = 0.0
    end: float = 0.0
    total: float = 0.0

    def table(self) -> str:
        rows = [("click", self.clicks), ("whoosh", self.whooshes), ("pop", self.pops), ("keys", self.keys)]
        out = [f"{n:7} " + " ".join(f"{t:.2f}" for t in sorted(ts)) for n, ts in rows]
        out.append(f"build {self.build:.2f}  drop {self.drop:.2f}  breakdown {self.breakdown:.2f}  montage {self.montage:.2f}  end {self.end:.2f}  total {self.total:.2f}")
        return "\n".join(out)


# ---- synthesis helpers -----------------------------------------------------------------------------------------
def _t(n: int) -> np.ndarray:
    return np.arange(n) / SR


def _env(n: int, attack: float, decay: float) -> np.ndarray:
    t = _t(n)
    return np.minimum(1.0, t / max(attack, 1e-4)) * np.exp(-t / decay)


def _fft_band(x: np.ndarray, lo: float, hi: float) -> np.ndarray:
    X = np.fft.rfft(x)
    f = np.fft.rfftfreq(len(x), 1 / SR)
    m = np.clip((f - lo) / max(lo * 0.3, 1.0), 0, 1) * np.clip((hi - f) / max(hi * 0.3, 1.0), 0, 1)
    return np.fft.irfft(X * m, len(x))


def _add(buf: np.ndarray, sig: np.ndarray, t: float, pan: float = 0.0, gain: float = 1.0) -> None:
    """Mix a mono signal into a stereo buffer at time t (equal-power pan, -1 left .. 1 right)."""
    i = round(t * SR)
    if i >= buf.shape[0] or i + len(sig) <= 0:
        return
    a = max(0, -i)
    b = min(len(sig), buf.shape[0] - i)
    seg = sig[a:b] * gain
    ang = (pan + 1) * np.pi / 4
    buf[i + a:i + b, 0] += seg * np.cos(ang)
    buf[i + a:i + b, 1] += seg * np.sin(ang)


def _noise(rng: np.random.Generator, n: int) -> np.ndarray:
    return rng.standard_normal(n)


# ---- one-shots -------------------------------------------------------------------------------------------------
def kick() -> np.ndarray:
    n = int(0.42 * SR)
    t = _t(n)
    f = 46 + 90 * np.exp(-t * 28)
    ph = 2 * np.pi * np.cumsum(f) / SR
    click = np.exp(-t * 500) * 0.4
    return (np.sin(ph) * np.exp(-t * 9.5) + click) * 0.95


def hat(rng: np.random.Generator, open_: bool = False) -> np.ndarray:
    n = int((0.22 if open_ else 0.06) * SR)
    x = _fft_band(_noise(rng, n), 5000, 14000)  # band-limited: AAC rings on broadband spikes
    return x * np.exp(-_t(n) / (0.07 if open_ else 0.014)) * 0.22


def pluck(freq: float) -> np.ndarray:
    n = int(0.55 * SR)
    t = _t(n)
    s = sum(a * np.sin(2 * np.pi * freq * h * t) * np.exp(-t * (7 + 5 * h)) for h, a in ((1, 1.0), (2, 0.45), (3, 0.22), (4, 0.1)))
    return s * np.minimum(1.0, t / 0.003) * 0.5


def pad_bar(tones: tuple, dur: float) -> np.ndarray:
    n = int((dur + 0.5) * SR)
    t = _t(n)
    out = np.zeros(n)
    for k, f in enumerate(tones):
        for det in (-0.004, 0.0, 0.004):
            ff = f * (1 + det)
            out += sum(np.sin(2 * np.pi * ff * h * t + k + det * 90) / h ** 1.6 for h in range(1, 6)) * (0.5 if det else 0.7)
    env = np.minimum(1.0, t / 0.45) * np.minimum(1.0, (dur + 0.5 - t) / 0.45)
    return out * env / (len(tones) * 3.2)


def bass_note(freq: float, dur: float) -> np.ndarray:
    n = int(dur * SR)
    t = _t(n)
    s = np.sin(2 * np.pi * freq * t) + 0.3 * np.sin(4 * np.pi * freq * t)
    return s * np.minimum(1.0, t / 0.01) * np.minimum(1.0, (dur - t) / 0.04) * 0.42


def click_sfx(rng: np.random.Generator) -> np.ndarray:
    n = int(0.09 * SR)
    t = _t(n)
    tick = _fft_band(_noise(rng, n), 1500, 12000) * np.exp(-t * 400) * 0.35
    body = np.sin(2 * np.pi * 1700 * t) * np.exp(-t * 90) * 0.55
    thud = np.sin(2 * np.pi * 260 * t) * np.exp(-t * 60) * 0.35
    return tick + body + thud


def key_sfx(rng: np.random.Generator) -> np.ndarray:
    n = int(0.05 * SR)
    t = _t(n)
    f = 1100 + 500 * rng.random()
    return (_fft_band(_noise(rng, n), 1500, 12000) * np.exp(-t * 600) * 0.25 + np.sin(2 * np.pi * f * t) * np.exp(-t * 140) * 0.3) * 0.8


def pop_sfx() -> np.ndarray:
    n = int(0.16 * SR)
    t = _t(n)
    f = 520 + 520 * np.exp(-t * 30)
    return np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-t * 26) * 0.5 + np.sin(2 * np.pi * 1560 * t) * np.exp(-t * 60) * 0.15


def whoosh_sfx(rng: np.random.Generator, dur: float = 0.7) -> np.ndarray:
    """Noise swept from low to high and back: swell centred in the middle."""
    n = int(dur * SR)
    t = _t(n) / dur
    noise = _noise(rng, n)
    out = np.zeros(n)
    centres = np.geomspace(350, 5200, 6)
    for i, c in enumerate(centres):
        band = _fft_band(noise, c * 0.7, c * 1.4)
        pos = 0.25 + 0.5 * i / (len(centres) - 1)
        out += band * np.exp(-((t - pos) ** 2) / 0.03)
    env = np.sin(np.pi * np.clip(t, 0, 1)) ** 1.6
    return out * env * 0.55 / np.maximum(np.abs(out).max(), 1e-6) * 0.9


def riser_sfx(rng: np.random.Generator, dur: float) -> np.ndarray:
    n = int(dur * SR)
    t = _t(n) / dur
    noise = _noise(rng, n)
    out = np.zeros(n)
    for i, c in enumerate(np.geomspace(300, 9000, 8)):
        out += _fft_band(noise, c * 0.7, c * 1.4) * np.exp(-((t - (0.1 + 0.85 * i / 7)) ** 2) / 0.05)
    out = out / np.maximum(np.abs(out).max(), 1e-6)
    f = 220 * 2 ** (3 * t ** 1.6)
    tone = np.sin(2 * np.pi * np.cumsum(f) / SR) * 0.18
    return (out * 0.5 + tone) * (t ** 2.0) * 0.9


def resolve_sfx() -> np.ndarray:
    """A bright, wide Cmaj9 chord stab that rings out, with a soft sub swell under it."""
    n = int(4.2 * SR)
    t = _t(n)
    out = np.zeros(n)
    for f, a in ((261.63, 0.9), (329.63, 0.8), (392.0, 0.8), (523.25, 0.6), (587.33, 0.5), (783.99, 0.35)):
        out += sum(np.sin(2 * np.pi * f * h * t) / h ** 1.5 for h in (1, 2, 3)) * a * np.exp(-t / 1.5) * np.minimum(1.0, t / 0.006)
    sub = np.sin(2 * np.pi * 65.41 * t) * np.exp(-t / 1.1) * 0.9
    return (out * 0.12 + sub * 0.45)


# ---- the bed -------------------------------------------------------------------------------------------------
def bed(ev: Events, rng: np.random.Generator) -> tuple[np.ndarray, np.ndarray]:
    """Music bed (stereo) and the kick envelope (for the light pump). Sections follow the chapter marks."""
    n = int((ev.total + 4.0) * SR)
    mus = np.zeros((n, 2))
    pump = np.zeros(n)
    k = kick()
    eps = 1e-6
    nbars = int(ev.total / BAR) + 2
    for bar in range(nbars):  # pad: one chord per bar
        in_main_bar = ev.drop - eps <= bar * BAR < ev.breakdown - eps or ev.montage - eps <= bar * BAR < ev.end - eps
        _add(mus, pad_bar(CHORDS[bar % 4][1], BAR), bar * BAR, 0.0, 0.5 if in_main_bar else 0.62)
    # Everything else runs on the beat grid, so a section change lands on its marker, not on the next bar line.
    for beat in range(int((ev.total + 2 * BAR) / BEAT)):
        tt = beat * BEAT
        if tt >= ev.end - eps:
            break
        root, tones = CHORDS[int((tt + eps) / BAR) % 4]
        in_build = ev.build - eps <= tt < ev.drop - eps
        in_break = ev.breakdown - eps <= tt < ev.montage - eps
        in_main = ev.drop - eps <= tt < ev.breakdown - eps or ev.montage - eps <= tt < ev.end - eps
        if tt >= ev.build - eps:
            for i in range(2):  # eighth-note arpeggio with a gentle stereo sway
                te = tt + i * BEAT / 2
                step = (beat * 2 + i) % 8
                f = (tones + (tones[0] * 2,))[(0, 1, 2, 3, 2, 1, 2, 3)[step]] * 2
                p = pluck(f)
                _add(mus, p, te, 0.45 * np.sin(step * 1.3 + beat // 4), 0.55 if in_main else 0.4)
                _add(mus, p, te + BEAT * 0.75, -0.5 * np.sin(step * 1.3 + beat // 4), 0.2)  # dotted echo
        if in_build or in_main:
            _add(mus, hat(rng), tt + BEAT / 2, 0.25, 0.8)
            if in_build:
                _add(mus, hat(rng), tt, -0.2, 0.35)
        if in_main:
            _add(mus, k, tt, 0.0, 0.9)
            j = round(tt * SR)
            pump[j:j + int(0.26 * SR)] = np.maximum(pump[j:j + int(0.26 * SR)], np.exp(-_t(min(int(0.26 * SR), n - j)) * 10))
            _add(mus, bass_note(root * 2, BEAT * 0.45), tt + BEAT / 2, 0.0, 0.9)
            if beat % 4 == 3:
                _add(mus, hat(rng, True), tt + BEAT / 2, 0.3, 0.7)
        if in_break and round((tt - ev.breakdown) / BEAT) % 4 == 0:
            _add(mus, bass_note(root * 2, BEAT * 1.8), tt, 0.0, 0.6)
    return mus[:n], pump[:n]


def _decode(path: Path, n: int) -> np.ndarray:
    """A licensed track (--music), decoded to 48 kHz stereo float, looped/trimmed to length with a fade at the end."""
    cmd = ["ffmpeg", "-v", "error", "-i", str(path), "-f", "f32le", "-ac", "2", "-ar", str(SR), "-"]
    raw = np.frombuffer(subprocess.run(cmd, check=True, capture_output=True).stdout, dtype=np.float32).reshape(-1, 2).astype(np.float64)
    reps = -(-n // len(raw))
    return np.tile(raw, (reps, 1))[:n]


def mix(ev: Events, music: Path | None = None, seed: int = 7) -> np.ndarray:
    """Final stereo mix before loudness normalisation, float in about [-1, 1]."""
    rng = np.random.default_rng(seed)
    n = int((ev.total + 4.0) * SR)
    mus, pump = bed(ev, rng)
    if music is not None:
        mus = _decode(music, n) * 0.5
        pump = np.zeros(n)
    sfx = np.zeros((n, 2))
    wh = whoosh_sfx(rng)
    for t in ev.whooshes:
        _add(sfx, wh, t - 0.28, 0.0, 0.75)
    for t in ev.clicks:
        _add(sfx, click_sfx(rng), t, 0.0, 0.9)
    pp = pop_sfx()
    for t in ev.pops:
        _add(sfx, pp, t, 0.0, 0.55)
    for t in ev.keys:
        _add(sfx, key_sfx(rng), t, float(rng.uniform(-0.15, 0.15)), 0.8)
    rs = max(ev.montage - 2 * BAR, 0.0)
    _add(sfx, riser_sfx(rng, ev.montage - rs), rs, 0.0, 0.8)
    _add(sfx, resolve_sfx(), ev.end, 0.0, 1.0)
    # duck the bed under the sfx (fast attack, slow release) and pump it lightly with the kick
    mag = np.abs(sfx).max(axis=1)
    win = int(0.02 * SR)
    rms = np.sqrt(np.convolve(mag ** 2, np.ones(win) / win, mode="same"))
    env = np.zeros_like(rms)
    a, r = np.exp(-1 / (0.005 * SR)), np.exp(-1 / (0.25 * SR))
    decim = 48  # a recursive follower at 1 kHz is plenty for gain control
    e = 0.0
    sm = np.zeros(len(rms) // decim + 1)
    for i, v in enumerate(rms[::decim]):
        c = a ** decim if v > e else r ** decim
        e = c * e + (1 - c) * v
        sm[i] = e
    env = np.interp(np.arange(len(rms)), np.arange(len(sm)) * decim, sm)
    duck = 1 - 0.5 * np.clip(env / 0.12, 0, 1)
    gain = duck * (1 - 0.22 * pump)
    # the bed rides under the end-card tail and fades in and out
    t = _t(n)
    fade = np.minimum(1.0, t / 1.2) * np.clip((ev.total - t) / 2.2, 0, 1)
    out = (mus * gain[:, None] * 0.9 + sfx * 0.85) * fade[:, None]
    out = np.tanh(out * 1.15) / np.tanh(1.15)  # soft-limit before loudnorm
    return out[: int(ev.total * SR)]


def write_wav(path: Path, x: np.ndarray) -> None:
    import wave

    pcm = (np.clip(x, -1, 1) * 32767).astype("<i2")
    with wave.open(str(path), "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes(pcm.tobytes())


def loudnorm_wav(src: Path, dst: Path, target: float = -14.0, tp: float = -2.0) -> None:
    """Two-pass loudnorm (measure, then apply linear) to `target` LUFS with true peak <= `tp` dBTP."""
    import json

    af = f"loudnorm=I={target}:TP={tp}:LRA=11:print_format=json"
    r = subprocess.run(["ffmpeg", "-hide_banner", "-nostats", "-i", str(src), "-af", af, "-f", "null", "-"], capture_output=True, text=True, check=True)
    j = json.loads(r.stderr[r.stderr.rindex("{"):r.stderr.rindex("}") + 1])
    af2 = (f"loudnorm=I={target}:TP={tp}:LRA=11:measured_I={j['input_i']}:measured_LRA={j['input_lra']}:"
           f"measured_TP={j['input_tp']}:measured_thresh={j['input_thresh']}:offset={j['target_offset']}:linear=true,"
           # a -3 dBFS ceiling: AAC overshoots by up to about 1.5 dB, which keeps the true peak under -1 dBTP
           f"lowpass=f=15000,alimiter=limit=0.708:level=disabled:attack=2:release=60,aresample={SR}")
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", str(src), "-af", af2, "-ar", str(SR), "-ac", "2", str(dst)], check=True)


def build(ev: Events, out_wav: Path, music: Path | None = None) -> None:
    with tempfile.TemporaryDirectory(prefix="snipdeck-aud-") as tmp:
        raw = Path(tmp) / "raw.wav"
        write_wav(raw, mix(ev, music))
        loudnorm_wav(raw, out_wav)


def measure(path: Path) -> str:
    """ebur128 summary (integrated loudness, loudness range, true peak) of a media file's audio."""
    r = subprocess.run(["ffmpeg", "-hide_banner", "-nostats", "-i", str(path), "-af", "ebur128=peak=true", "-f", "null", "-"],
                       capture_output=True, text=True)
    tail = r.stderr[r.stderr.rindex("Summary:"):]
    keep = [ln.strip() for ln in tail.splitlines() if any(k in ln for k in ("I:", "LRA:", "Peak:"))]
    return "  ".join(keep)
