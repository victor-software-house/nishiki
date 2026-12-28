/**
 * Sound made the way Cuelume makes it (MIT, Daniel Belyi, github.com/danielwh2/cuelume): every sound is a few layers,
 * each one oscillator or one burst of filtered noise, that swell in along a straight line and die away exponentially.
 * All of them share one small room and one soft clip. There are no recordings.
 */
interface Shape {
  /** Seconds. */
  readonly attack: number;
  readonly decay: number;
  readonly peak: number;
  readonly from: number;
  readonly to?: number;
  readonly glide?: number;
  readonly after?: number;
}
export type Layer =
  | (Shape & { readonly kind: "tone" })
  | (Shape & { readonly kind: "noise"; readonly filter: BiquadFilterType; readonly q: number });

/** A struck object's overtone ratios and levels. */
type Material = ReadonlyArray<readonly [number, number]>;
export const BAR: Material = [
  [1, 1],
  [2.76, 0.3],
  [5.4, 0.1],
];
export const MALLET: Material = [
  [1, 1],
  [3.99, 0.2],
];
const CEILING = 5000;

/** One sine for each mode. The high ones die first, as on a real bar. */
export const struck = (
  hz: number,
  decay: number,
  peak: number,
  material: Material,
  attack = 0.003,
): Array<Layer> =>
  material
    .filter(([ratio]) => hz * ratio <= CEILING)
    .map(([ratio, level]) => ({
      kind: "tone",
      from: hz * ratio,
      attack,
      decay: Math.max(0.028, decay / ratio ** 0.75),
      peak: peak * level,
    }));
/** What strikes the bar: felt near 1 kHz, wood near 3 kHz. */
export const contact = (hardness: number, peak: number): Layer => ({
  kind: "noise",
  filter: "lowpass",
  from: hardness,
  q: -3,
  attack: 0.001,
  decay: 0.0035,
  peak,
});
/** One resonance of a switch's click. */
export const ring = (hz: number, peak: number, q = 8, after = 0): Layer => ({
  kind: "noise",
  filter: "bandpass",
  from: hz,
  q,
  attack: 0.001,
  decay: 0.0055,
  peak,
  after,
});
export const click = (hz: number, peak: number): Array<Layer> => [
  ring(hz, peak),
  ring(hz * 0.675, peak * 0.5, 2),
];
/** A small hollow part: a sine that drops to its pitch in 18 ms. */
export const knock = (hz: number, decay: number, peak: number): Layer => ({
  kind: "tone",
  from: hz * 1.8,
  to: hz,
  glide: 0.018,
  attack: 0.001,
  decay,
  peak,
});
/** A deep note that swells in and rings on. */
export const swell = (hz: number, decay: number, peak: number, attack = 0.11): Array<Layer> =>
  (
    [
      [1, 1, 1],
      [2, 0.9, 0.5],
      [3, 1, 0.04],
      [4, 0.73, 0.056],
    ] as const
  ).map(([multiple, length, level]) => ({
    kind: "tone",
    from: hz * multiple * 1.09,
    to: hz * multiple,
    glide: 0.015,
    attack: Math.min(attack, decay / 2),
    decay: decay * length,
    peak: peak * level,
  }));

export interface Hit {
  readonly level?: number;
  /** From -1, left, to 1, right. */
  readonly pan?: number;
  /** How much of it the room gives back. */
  readonly room?: number;
  readonly after?: number;
  /** Sounds of one voice hand over: the last one lets go when the next one starts. */
  readonly voice?: string;
  /** Part of what the stream plays. */
  readonly score?: boolean;
}

const ROOM_S = 0.42;
const HANDOVER_S = 0.4;
const LEAD_S = 0.004;
const nudge = (amount: number) => 1 + (Math.random() * 2 - 1) * amount;

export class Synth {
  private readonly context: BaseAudioContext;
  private readonly out: GainNode;
  private readonly room: AudioNode;
  private readonly noise: AudioBuffer;
  private readonly gate: GainNode;
  private readonly voices = new Map<string, GainNode>();

  constructor(context: BaseAudioContext) {
    this.context = context;
    this.out = context.createGain();
    const floor = context.createBiquadFilter();
    floor.type = "highpass";
    floor.frequency.value = 40;
    const clip = context.createWaveShaper();
    clip.curve = Float32Array.from({ length: 1025 }, (_, i) => {
      const x = i / 512 - 1;
      const over = Math.abs(x) - 0.7;
      return over <= 0 ? x : Math.sign(x) * (0.7 + over - (over * over) / 0.6);
    });
    this.out.connect(floor).connect(clip).connect(context.destination);

    const { sampleRate } = context;
    this.noise = context.createBuffer(1, sampleRate * 2, sampleRate);
    const data = this.noise.getChannelData(0);
    for (let i = 0; i < data.length; i++) {
      data[i] = Math.random() * 2 - 1;
    }

    // The room: a short, dense burst of reflections, different in each ear.
    const impulse = context.createBuffer(2, Math.floor(sampleRate * ROOM_S), sampleRate);
    for (const ear of [impulse.getChannelData(0), impulse.getChannelData(1)]) {
      let energy = 0;
      for (let i = 0; i < ear.length; i++) {
        const t = i / sampleRate;
        const sample = t < 0.008 ? 0 : (Math.random() * 2 - 1) * Math.exp((-6.9 * t) / ROOM_S);
        ear[i] = sample;
        energy += sample ** 2;
      }
      const norm = Math.sqrt(energy);
      for (let i = 0; i < ear.length; i++) {
        ear[i] = (ear[i] ?? 0) / norm;
      }
    }
    const reflect = context.createConvolver();
    reflect.normalize = false;
    reflect.buffer = impulse;
    const walls = context.createBiquadFilter();
    walls.type = "lowpass";
    walls.frequency.value = 3500;
    walls.connect(reflect).connect(this.out);
    this.room = walls;

    // What the stream plays goes through its own gate, which shuts when the writing stops.
    this.gate = context.createGain();
    this.gate.gain.value = 0;
    this.gate.connect(this.out);
    this.gate.connect(new GainNode(context, { gain: 0.3 })).connect(walls);
  }

  open(open: boolean): void {
    const { gain } = this.gate;
    gain.cancelScheduledValues(this.context.currentTime);
    gain.setTargetAtTime(open ? 1 : 0, this.context.currentTime, open ? 0.08 : 0.04);
  }

  private source(): AudioBufferSourceNode {
    const source = this.context.createBufferSource();
    source.buffer = this.noise;
    source.loop = true;
    return source;
  }

  play(
    layers: ReadonlyArray<Layer>,
    { level = 1, pan = 0, room = 0.08, after = 0, voice, score = false }: Hit = {},
  ): void {
    const { context } = this;
    const start = context.currentTime + LEAD_S + after;
    const master = context.createGain();
    master.gain.value = level;
    const place = pan ? new StereoPannerNode(context, { pan }) : null;
    const end = place ? master.connect(place) : master;
    const send = new GainNode(context, { gain: room });
    end.connect(score ? this.gate : this.out);
    if (!score) {
      end.connect(send).connect(this.room);
    }
    if (voice !== undefined && voice !== "") {
      const last = this.voices.get(voice)?.gain;
      last?.setValueAtTime(last.value, start);
      last?.exponentialRampToValueAtTime(0.0001, start + HANDOVER_S);
      this.voices.set(voice, master);
    }
    // One strike: every layer is a little higher and harder, or lower and softer, together.
    const [pitch, force] = [nudge(0.002), nudge(0.08)];
    let sounding = layers.length;
    for (const layer of layers) {
      const at = start + (layer.after ?? 0);
      let source: OscillatorNode | AudioBufferSourceNode;
      let node: AudioNode;
      let hz: AudioParam;
      let startSource: () => void;
      if (layer.kind === "tone") {
        const osc = new OscillatorNode(context);
        source = osc;
        node = osc;
        hz = osc.frequency;
        startSource = () => osc.start(at);
      } else {
        const buf = this.source();
        const filter = new BiquadFilterNode(context, { type: layer.filter, Q: layer.q });
        source = buf;
        hz = filter.frequency;
        node = buf.connect(filter);
        startSource = () => buf.start(at, Math.random() * 2);
      }
      hz.setValueAtTime(layer.from * pitch, at);
      if (layer.to !== undefined && layer.to !== 0) {
        hz.exponentialRampToValueAtTime(
          layer.to * pitch,
          at + (layer.glide ?? layer.attack + layer.decay),
        );
      }
      const gain = context.createGain();
      gain.gain.setValueAtTime(0, at);
      gain.gain.linearRampToValueAtTime(layer.peak * force, at + layer.attack);
      gain.gain.setTargetAtTime(0, at + layer.attack, layer.decay / 6.9);
      node.connect(gain).connect(master);
      startSource();
      source.stop(at + layer.attack + layer.decay + 0.05);
      source.onended = () => {
        if (--sounding) {
          return;
        }
        for (const part of [master, place, send]) {
          part?.disconnect();
        }
        if (voice !== undefined && voice !== "" && this.voices.get(voice) === master) {
          this.voices.delete(voice);
        }
      };
    }
  }
}
