// WAV files, there and back.
export function toWav({ rate, left, right = left }) {
  const n = left.length, b = new DataView(new ArrayBuffer(44 + n * 4));
  const word = (at, s) => [...s].forEach((c, i) => b.setUint8(at + i, c.charCodeAt(0)));
  word(0, 'RIFF'); b.setUint32(4, 36 + n * 4, true); word(8, 'WAVEfmt '); b.setUint32(16, 16, true); b.setUint16(20, 1, true); b.setUint16(22, 2, true);
  b.setUint32(24, rate, true); b.setUint32(28, rate * 4, true); b.setUint16(32, 4, true); b.setUint16(34, 16, true); word(36, 'data'); b.setUint32(40, n * 4, true);
  for (let i = 0; i < n; i++) [left, right].forEach((s, c) => b.setInt16(44 + i * 4 + c * 2, Math.round(Math.max(-1, Math.min(1, s[i])) * 32767), true));
  return new Uint8Array(b.buffer);
}
export function fromWav(bytes) {
  const b = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength), word = at => String.fromCharCode(...[0, 1, 2, 3].map(i => b.getUint8(at + i)));
  if (bytes.length < 44 || word(0) !== 'RIFF' || word(8) !== 'WAVE') throw new Error('not a WAV file');
  let kind, many, rate, bits;
  for (let at = 12; at + 8 <= bytes.length;) {
    const id = word(at), long = b.getUint32(at + 4, true), from = at + 8;
    if (id === 'fmt ') { kind = b.getUint16(from, true); many = b.getUint16(from + 2, true); rate = b.getUint32(from + 4, true); bits = b.getUint16(from + 14, true); if (kind === 0xfffe) kind = b.getUint16(from + 24, true); }
    if (id === 'data') {
      if (!many || ![1, 3].includes(kind) || ![8, 16, 24, 32].includes(bits)) throw new Error('a kind of WAV that is not known here');
      const w = bits / 8, n = Math.floor(Math.min(long, bytes.length - from) / (w * many)), out = Array.from({ length: Math.min(2, many) }, () => new Float32Array(n));
      out.forEach((s, c) => { for (let i = 0; i < n; i++) { const p = from + (i * many + c) * w; s[i] = kind === 3 ? b.getFloat32(p, true) : w === 1 ? b.getUint8(p) / 128 - 1 : w === 2 ? b.getInt16(p, true) / 32768 : w === 3 ? (b.getInt8(p + 2) * 65536 + b.getUint16(p, true)) / 8388608 : b.getInt32(p, true) / 2147483648; } });
      return { rate, left: out[0], right: out[1] };
    }
    at = from + long + (long & 1);
  }
  throw new Error('a WAV file without sound in it');
}
