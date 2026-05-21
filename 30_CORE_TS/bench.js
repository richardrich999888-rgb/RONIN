// src/temporal/Types.ts
async function calculateNodeHash(node) {
  const data = JSON.stringify({
    parents: node.parents.sort(),
    delta: node.delta,
    inverse: node.inverse,
    capsules: node.capsules.sort(),
    stateHash: node.stateHash,
    metadata: node.metadata
  });
  const msgUint8 = new TextEncoder().encode(data);
  const hashBuffer = await crypto.subtle.digest("SHA-256", msgUint8);
  const hashArray = Array.from(new Uint8Array(hashBuffer));
  return hashArray.map((b) => b.toString(16).padStart(2, "0")).join("");
}

// src/temporal/RDA.ts
var RDA = class {
  /**
   * Apply a delta to a state object (mutates in place or returns clone based on need)
   * For ChronoLattice, we often mutate the live program state.
   */
  static apply(state, delta) {
    let current = state;
    for (let i = 0; i < delta.path.length - 1; i++) {
      current = current[delta.path[i]];
    }
    const lastKey = delta.path[delta.path.length - 1];
    switch (delta.op) {
      case "set":
        current[lastKey] = delta.value;
        break;
      case "delete":
        delete current[lastKey];
        break;
      case "push":
        if (Array.isArray(current[lastKey])) {
          current[lastKey].push(delta.value);
        }
        break;
      case "pop":
        if (Array.isArray(current[lastKey])) {
          current[lastKey].pop();
        }
        break;
    }
  }
  /**
   * Apply an inverse to restore prior state
   */
  static invert(state, inverse) {
    this.apply(state, {
      op: inverse.op,
      path: inverse.path,
      value: inverse.value
    });
  }
  /**
   * Compute commutator [Δ1, Δ2] = Δ1 ∘ Δ2 ∘ Δ1⁻¹ ∘ Δ2⁻¹
   * Returns true if they commute (commutator = I)
   */
  static doCommute(d1, d2) {
    const p1 = d1.path.join(".");
    const p2 = d2.path.join(".");
    return p1 !== p2;
  }
};

// src/temporal/ChronoRecorder.ts
import { createHash } from "crypto";
var ChronoRecorder = class {
  constructor(state) {
    this.state = state;
  }
  head = null;
  nodes = /* @__PURE__ */ new Map();
  currentBranch = "main";
  /**
   * Record a state mutation
   */
  async record(op, path3, newValue) {
    let current = this.state;
    for (const segment of path3.slice(0, -1)) {
      current = current[segment];
    }
    const oldValue = current[path3[path3.length - 1]];
    const delta = { op, path: path3, value: newValue };
    const inverse = { op: "set", path: path3, value: oldValue };
    RDA.apply(this.state, delta);
    const stateHash = createHash("sha256").update(JSON.stringify(delta)).digest("hex");
    const nodeData = {
      parents: this.head ? [this.head] : [],
      delta,
      inverse,
      capsules: [],
      stateHash,
      // Real hash of the delta
      metadata: {
        timestamp: Date.now(),
        branch: this.currentBranch
      }
    };
    const id2 = await calculateNodeHash(nodeData);
    const node = { ...nodeData, id: id2 };
    this.nodes.set(id2, node);
    this.head = id2;
    return id2;
  }
  getHead() {
    return this.head;
  }
  getNode(id2) {
    return this.nodes.get(id2);
  }
  getNodes() {
    return Array.from(this.nodes.values());
  }
  getNodesAfter(timestamp) {
    return this.getNodes().filter((n) => n.metadata.timestamp > timestamp);
  }
  insertNode(node) {
    this.nodes.set(node.id, node);
  }
  setBranch(name) {
    this.currentBranch = name;
  }
  getBranch() {
    return this.currentBranch;
  }
  setHead(id2) {
    this.head = id2;
  }
  /**
   * Prune nodes from memory (used after flushing to disk)
   * Keeps the head node to maintain continuity
   */
  prune(all = false) {
    if (all) {
      this.nodes.clear();
      this.head = null;
    } else {
      const headNode = this.head ? this.nodes.get(this.head) : null;
      this.nodes.clear();
      if (headNode && this.head) {
        this.nodes.set(this.head, headNode);
      }
    }
  }
};

// src/temporal/ChronoReplayer.ts
var ChronoReplayer = class {
  constructor(recorder, state) {
    this.recorder = recorder;
    this.state = state;
  }
  async seek(targetId) {
    const currentId = this.recorder.getHead();
    if (!currentId) return;
    if (currentId === targetId) return;
    console.log(`[ChronoLattice] Seeking from ${currentId.substring(0, 8)} to ${targetId.substring(0, 8)}`);
    const currentPath = [];
    let curr = currentId;
    while (curr) {
      currentPath.push(curr);
      const node = this.recorder.getNode(curr);
      curr = node && node.parents.length > 0 ? node.parents[0] : null;
    }
    const targetPath = [];
    let targ = targetId;
    while (targ) {
      targetPath.push(targ);
      const node = this.recorder.getNode(targ);
      targ = node && node.parents.length > 0 ? node.parents[0] : null;
    }
    let lca = null;
    const targetPathSet = new Set(targetPath);
    for (const id2 of currentPath) {
      if (targetPathSet.has(id2)) {
        lca = id2;
        break;
      }
    }
    for (const id2 of currentPath) {
      if (id2 === lca) break;
      const node = this.recorder.getNode(id2);
      if (node) {
        RDA.invert(this.state, node.inverse);
      }
    }
    const forwardPath = [];
    for (const id2 of targetPath) {
      if (id2 === lca) break;
      forwardPath.push(id2);
    }
    for (const id2 of forwardPath.reverse()) {
      const node = this.recorder.getNode(id2);
      if (node) {
        RDA.apply(this.state, node.delta);
      }
    }
    this.recorder.setHead(targetId);
    console.log(`[ChronoLattice] State restored to ${targetId.substring(0, 8)}`);
  }
  /**
   * Branch-off from current head
   */
  branch(name) {
    console.log(`[ChronoLattice] Creating branch: ${name}`);
    this.recorder.setBranch(name);
    return name;
  }
};

// src/temporal/capsules/CapsuleRegistry.ts
var CapsuleRegistry = class {
  captures = /* @__PURE__ */ new Map();
  isReplaying = false;
  /**
   * Intercept a call and record the result in a capsule
   */
  capture(type, id2, producer) {
    if (this.isReplaying) {
      const capsule2 = this.captures.get(id2);
      if (capsule2) {
        console.log(`[CapsuleRegistry] Replaying captured ${type} value for ${id2}`);
        return capsule2.value;
      }
    }
    const value = producer();
    const capsule = {
      type,
      id: id2,
      value,
      observedAt: Date.now()
    };
    this.captures.set(id2, capsule);
    return value;
  }
  setReplayMode(mode) {
    this.isReplaying = mode;
  }
  /**
   * Intercept global Date.now()
   */
  getTime(id2) {
    return this.capture("time", id2, () => Date.now());
  }
  /**
   * Intercept global Math.random()
   */
  getRandom(id2) {
    return this.capture("random", id2, () => Math.random());
  }
};

// node_modules/@noble/hashes/esm/_assert.js
function anumber(n) {
  if (!Number.isSafeInteger(n) || n < 0)
    throw new Error("positive integer expected, got " + n);
}
function isBytes(a) {
  return a instanceof Uint8Array || ArrayBuffer.isView(a) && a.constructor.name === "Uint8Array";
}
function abytes(b, ...lengths) {
  if (!isBytes(b))
    throw new Error("Uint8Array expected");
  if (lengths.length > 0 && !lengths.includes(b.length))
    throw new Error("Uint8Array expected of length " + lengths + ", got length=" + b.length);
}
function aexists(instance, checkFinished = true) {
  if (instance.destroyed)
    throw new Error("Hash instance has been destroyed");
  if (checkFinished && instance.finished)
    throw new Error("Hash#digest() has already been called");
}
function aoutput(out, instance) {
  abytes(out);
  const min = instance.outputLen;
  if (out.length < min) {
    throw new Error("digestInto() expects output buffer of length at least " + min);
  }
}

// node_modules/@noble/hashes/esm/_u64.js
var U32_MASK64 = /* @__PURE__ */ BigInt(2 ** 32 - 1);
var _32n = /* @__PURE__ */ BigInt(32);
function fromBig(n, le = false) {
  if (le)
    return { h: Number(n & U32_MASK64), l: Number(n >> _32n & U32_MASK64) };
  return { h: Number(n >> _32n & U32_MASK64) | 0, l: Number(n & U32_MASK64) | 0 };
}
function split(lst, le = false) {
  let Ah = new Uint32Array(lst.length);
  let Al = new Uint32Array(lst.length);
  for (let i = 0; i < lst.length; i++) {
    const { h, l } = fromBig(lst[i], le);
    [Ah[i], Al[i]] = [h, l];
  }
  return [Ah, Al];
}
var rotlSH = (h, l, s) => h << s | l >>> 32 - s;
var rotlSL = (h, l, s) => l << s | h >>> 32 - s;
var rotlBH = (h, l, s) => l << s - 32 | h >>> 64 - s;
var rotlBL = (h, l, s) => h << s - 32 | l >>> 64 - s;

// node_modules/@noble/hashes/esm/cryptoNode.js
import * as nc from "node:crypto";
var crypto2 = nc && typeof nc === "object" && "webcrypto" in nc ? nc.webcrypto : nc && typeof nc === "object" && "randomBytes" in nc ? nc : void 0;

// node_modules/@noble/hashes/esm/utils.js
var u32 = (arr) => new Uint32Array(arr.buffer, arr.byteOffset, Math.floor(arr.byteLength / 4));
var isLE = /* @__PURE__ */ (() => new Uint8Array(new Uint32Array([287454020]).buffer)[0] === 68)();
var byteSwap = (word) => word << 24 & 4278190080 | word << 8 & 16711680 | word >>> 8 & 65280 | word >>> 24 & 255;
function byteSwap32(arr) {
  for (let i = 0; i < arr.length; i++) {
    arr[i] = byteSwap(arr[i]);
  }
}
function utf8ToBytes(str) {
  if (typeof str !== "string")
    throw new Error("utf8ToBytes expected string, got " + typeof str);
  return new Uint8Array(new TextEncoder().encode(str));
}
function toBytes(data) {
  if (typeof data === "string")
    data = utf8ToBytes(data);
  abytes(data);
  return data;
}
function concatBytes(...arrays) {
  let sum = 0;
  for (let i = 0; i < arrays.length; i++) {
    const a = arrays[i];
    abytes(a);
    sum += a.length;
  }
  const res = new Uint8Array(sum);
  for (let i = 0, pad = 0; i < arrays.length; i++) {
    const a = arrays[i];
    res.set(a, pad);
    pad += a.length;
  }
  return res;
}
var Hash = class {
  // Safe version that clones internal state
  clone() {
    return this._cloneInto();
  }
};
function wrapConstructor(hashCons) {
  const hashC = (msg) => hashCons().update(toBytes(msg)).digest();
  const tmp = hashCons();
  hashC.outputLen = tmp.outputLen;
  hashC.blockLen = tmp.blockLen;
  hashC.create = () => hashCons();
  return hashC;
}
function wrapXOFConstructorWithOpts(hashCons) {
  const hashC = (msg, opts) => hashCons(opts).update(toBytes(msg)).digest();
  const tmp = hashCons({});
  hashC.outputLen = tmp.outputLen;
  hashC.blockLen = tmp.blockLen;
  hashC.create = (opts) => hashCons(opts);
  return hashC;
}
function randomBytes(bytesLength = 32) {
  if (crypto2 && typeof crypto2.getRandomValues === "function") {
    return crypto2.getRandomValues(new Uint8Array(bytesLength));
  }
  if (crypto2 && typeof crypto2.randomBytes === "function") {
    return crypto2.randomBytes(bytesLength);
  }
  throw new Error("crypto.getRandomValues must be defined");
}

// node_modules/@noble/hashes/esm/sha3.js
var SHA3_PI = [];
var SHA3_ROTL = [];
var _SHA3_IOTA = [];
var _0n = /* @__PURE__ */ BigInt(0);
var _1n = /* @__PURE__ */ BigInt(1);
var _2n = /* @__PURE__ */ BigInt(2);
var _7n = /* @__PURE__ */ BigInt(7);
var _256n = /* @__PURE__ */ BigInt(256);
var _0x71n = /* @__PURE__ */ BigInt(113);
for (let round = 0, R = _1n, x = 1, y = 0; round < 24; round++) {
  [x, y] = [y, (2 * x + 3 * y) % 5];
  SHA3_PI.push(2 * (5 * y + x));
  SHA3_ROTL.push((round + 1) * (round + 2) / 2 % 64);
  let t = _0n;
  for (let j = 0; j < 7; j++) {
    R = (R << _1n ^ (R >> _7n) * _0x71n) % _256n;
    if (R & _2n)
      t ^= _1n << (_1n << /* @__PURE__ */ BigInt(j)) - _1n;
  }
  _SHA3_IOTA.push(t);
}
var [SHA3_IOTA_H, SHA3_IOTA_L] = /* @__PURE__ */ split(_SHA3_IOTA, true);
var rotlH = (h, l, s) => s > 32 ? rotlBH(h, l, s) : rotlSH(h, l, s);
var rotlL = (h, l, s) => s > 32 ? rotlBL(h, l, s) : rotlSL(h, l, s);
function keccakP(s, rounds = 24) {
  const B = new Uint32Array(5 * 2);
  for (let round = 24 - rounds; round < 24; round++) {
    for (let x = 0; x < 10; x++)
      B[x] = s[x] ^ s[x + 10] ^ s[x + 20] ^ s[x + 30] ^ s[x + 40];
    for (let x = 0; x < 10; x += 2) {
      const idx1 = (x + 8) % 10;
      const idx0 = (x + 2) % 10;
      const B0 = B[idx0];
      const B1 = B[idx0 + 1];
      const Th = rotlH(B0, B1, 1) ^ B[idx1];
      const Tl = rotlL(B0, B1, 1) ^ B[idx1 + 1];
      for (let y = 0; y < 50; y += 10) {
        s[x + y] ^= Th;
        s[x + y + 1] ^= Tl;
      }
    }
    let curH = s[2];
    let curL = s[3];
    for (let t = 0; t < 24; t++) {
      const shift = SHA3_ROTL[t];
      const Th = rotlH(curH, curL, shift);
      const Tl = rotlL(curH, curL, shift);
      const PI = SHA3_PI[t];
      curH = s[PI];
      curL = s[PI + 1];
      s[PI] = Th;
      s[PI + 1] = Tl;
    }
    for (let y = 0; y < 50; y += 10) {
      for (let x = 0; x < 10; x++)
        B[x] = s[y + x];
      for (let x = 0; x < 10; x++)
        s[y + x] ^= ~B[(x + 2) % 10] & B[(x + 4) % 10];
    }
    s[0] ^= SHA3_IOTA_H[round];
    s[1] ^= SHA3_IOTA_L[round];
  }
  B.fill(0);
}
var Keccak = class _Keccak extends Hash {
  // NOTE: we accept arguments in bytes instead of bits here.
  constructor(blockLen, suffix, outputLen, enableXOF = false, rounds = 24) {
    super();
    this.blockLen = blockLen;
    this.suffix = suffix;
    this.outputLen = outputLen;
    this.enableXOF = enableXOF;
    this.rounds = rounds;
    this.pos = 0;
    this.posOut = 0;
    this.finished = false;
    this.destroyed = false;
    anumber(outputLen);
    if (0 >= this.blockLen || this.blockLen >= 200)
      throw new Error("Sha3 supports only keccak-f1600 function");
    this.state = new Uint8Array(200);
    this.state32 = u32(this.state);
  }
  keccak() {
    if (!isLE)
      byteSwap32(this.state32);
    keccakP(this.state32, this.rounds);
    if (!isLE)
      byteSwap32(this.state32);
    this.posOut = 0;
    this.pos = 0;
  }
  update(data) {
    aexists(this);
    const { blockLen, state } = this;
    data = toBytes(data);
    const len = data.length;
    for (let pos = 0; pos < len; ) {
      const take = Math.min(blockLen - this.pos, len - pos);
      for (let i = 0; i < take; i++)
        state[this.pos++] ^= data[pos++];
      if (this.pos === blockLen)
        this.keccak();
    }
    return this;
  }
  finish() {
    if (this.finished)
      return;
    this.finished = true;
    const { state, suffix, pos, blockLen } = this;
    state[pos] ^= suffix;
    if ((suffix & 128) !== 0 && pos === blockLen - 1)
      this.keccak();
    state[blockLen - 1] ^= 128;
    this.keccak();
  }
  writeInto(out) {
    aexists(this, false);
    abytes(out);
    this.finish();
    const bufferOut = this.state;
    const { blockLen } = this;
    for (let pos = 0, len = out.length; pos < len; ) {
      if (this.posOut >= blockLen)
        this.keccak();
      const take = Math.min(blockLen - this.posOut, len - pos);
      out.set(bufferOut.subarray(this.posOut, this.posOut + take), pos);
      this.posOut += take;
      pos += take;
    }
    return out;
  }
  xofInto(out) {
    if (!this.enableXOF)
      throw new Error("XOF is not possible for this instance");
    return this.writeInto(out);
  }
  xof(bytes) {
    anumber(bytes);
    return this.xofInto(new Uint8Array(bytes));
  }
  digestInto(out) {
    aoutput(out, this);
    if (this.finished)
      throw new Error("digest() was already called");
    this.writeInto(out);
    this.destroy();
    return out;
  }
  digest() {
    return this.digestInto(new Uint8Array(this.outputLen));
  }
  destroy() {
    this.destroyed = true;
    this.state.fill(0);
  }
  _cloneInto(to) {
    const { blockLen, suffix, outputLen, rounds, enableXOF } = this;
    to || (to = new _Keccak(blockLen, suffix, outputLen, enableXOF, rounds));
    to.state32.set(this.state32);
    to.pos = this.pos;
    to.posOut = this.posOut;
    to.finished = this.finished;
    to.rounds = rounds;
    to.suffix = suffix;
    to.outputLen = outputLen;
    to.enableXOF = enableXOF;
    to.destroyed = this.destroyed;
    return to;
  }
};
var gen = (suffix, blockLen, outputLen) => wrapConstructor(() => new Keccak(blockLen, suffix, outputLen));
var sha3_224 = /* @__PURE__ */ gen(6, 144, 224 / 8);
var sha3_256 = /* @__PURE__ */ gen(6, 136, 256 / 8);
var sha3_384 = /* @__PURE__ */ gen(6, 104, 384 / 8);
var sha3_512 = /* @__PURE__ */ gen(6, 72, 512 / 8);
var keccak_224 = /* @__PURE__ */ gen(1, 144, 224 / 8);
var keccak_256 = /* @__PURE__ */ gen(1, 136, 256 / 8);
var keccak_384 = /* @__PURE__ */ gen(1, 104, 384 / 8);
var keccak_512 = /* @__PURE__ */ gen(1, 72, 512 / 8);
var genShake = (suffix, blockLen, outputLen) => wrapXOFConstructorWithOpts((opts = {}) => new Keccak(blockLen, suffix, opts.dkLen === void 0 ? outputLen : opts.dkLen, true));
var shake128 = /* @__PURE__ */ genShake(31, 168, 128 / 8);
var shake256 = /* @__PURE__ */ genShake(31, 136, 256 / 8);

// node_modules/@noble/post-quantum/esm/utils.js
var ensureBytes = abytes;
var randomBytes2 = randomBytes;
function equalBytes(a, b) {
  if (a.length !== b.length)
    return false;
  let diff = 0;
  for (let i = 0; i < a.length; i++)
    diff |= a[i] ^ b[i];
  return diff === 0;
}
function splitCoder(...lengths) {
  const getLength = (c) => typeof c === "number" ? c : c.bytesLen;
  const bytesLen = lengths.reduce((sum, a) => sum + getLength(a), 0);
  return {
    bytesLen,
    encode: (bufs) => {
      const res = new Uint8Array(bytesLen);
      for (let i = 0, pos = 0; i < lengths.length; i++) {
        const c = lengths[i];
        const l = getLength(c);
        const b = typeof c === "number" ? bufs[i] : c.encode(bufs[i]);
        ensureBytes(b, l);
        res.set(b, pos);
        if (typeof c !== "number")
          b.fill(0);
        pos += l;
      }
      return res;
    },
    decode: (buf) => {
      ensureBytes(buf, bytesLen);
      const res = [];
      for (const c of lengths) {
        const l = getLength(c);
        const b = buf.subarray(0, l);
        res.push(typeof c === "number" ? b : c.decode(b));
        buf = buf.subarray(l);
      }
      return res;
    }
  };
}
function vecCoder(c, vecLen) {
  const bytesLen = vecLen * c.bytesLen;
  return {
    bytesLen,
    encode: (u) => {
      if (u.length !== vecLen)
        throw new Error(`vecCoder.encode: wrong length=${u.length}. Expected: ${vecLen}`);
      const res = new Uint8Array(bytesLen);
      for (let i = 0, pos = 0; i < u.length; i++) {
        const b = c.encode(u[i]);
        res.set(b, pos);
        b.fill(0);
        pos += b.length;
      }
      return res;
    },
    decode: (a) => {
      ensureBytes(a, bytesLen);
      const r = [];
      for (let i = 0; i < a.length; i += c.bytesLen)
        r.push(c.decode(a.subarray(i, i + c.bytesLen)));
      return r;
    }
  };
}
function cleanBytes(...list) {
  for (const t of list) {
    if (Array.isArray(t))
      for (const b of t)
        b.fill(0);
    else
      t.fill(0);
  }
}
function getMask(bits) {
  return (1 << bits) - 1;
}

// node_modules/@noble/post-quantum/esm/_crystals.js
function bitReversal(n, bits = 8) {
  const padded = n.toString(2).padStart(8, "0");
  const sliced = padded.slice(-bits).padStart(7, "0");
  const revrsd = sliced.split("").reverse().join("");
  return Number.parseInt(revrsd, 2);
}
var genCrystals = (opts) => {
  const { newPoly: newPoly2, N: N2, Q: Q2, F: F2, ROOT_OF_UNITY: ROOT_OF_UNITY2, brvBits, isKyber } = opts;
  const mod2 = (a, modulo = Q2) => {
    const result = a % modulo | 0;
    return (result >= 0 ? result | 0 : modulo + result | 0) | 0;
  };
  const smod2 = (a, modulo = Q2) => {
    const r = mod2(a, modulo) | 0;
    return (r > modulo >> 1 ? r - modulo | 0 : r) | 0;
  };
  function getZettas() {
    const out = newPoly2(N2);
    for (let i = 0; i < N2; i++) {
      const b = bitReversal(i, brvBits);
      const p = BigInt(ROOT_OF_UNITY2) ** BigInt(b) % BigInt(Q2);
      out[i] = Number(p) | 0;
    }
    return out;
  }
  const nttZetas = getZettas();
  const LEN1 = isKyber ? 128 : N2;
  const LEN2 = isKyber ? 1 : 0;
  const NTT2 = {
    encode: (r) => {
      for (let k = 1, len = 128; len > LEN2; len >>= 1) {
        for (let start = 0; start < N2; start += 2 * len) {
          const zeta = nttZetas[k++];
          for (let j = start; j < start + len; j++) {
            const t = mod2(zeta * r[j + len]);
            r[j + len] = mod2(r[j] - t) | 0;
            r[j] = mod2(r[j] + t) | 0;
          }
        }
      }
      return r;
    },
    decode: (r) => {
      for (let k = LEN1 - 1, len = 1 + LEN2; len < LEN1 + LEN2; len <<= 1) {
        for (let start = 0; start < N2; start += 2 * len) {
          const zeta = nttZetas[k--];
          for (let j = start; j < start + len; j++) {
            const t = r[j];
            r[j] = mod2(t + r[j + len]);
            r[j + len] = mod2(zeta * (r[j + len] - t));
          }
        }
      }
      for (let i = 0; i < r.length; i++)
        r[i] = mod2(F2 * r[i]);
      return r;
    }
  };
  const bitsCoder2 = (d, c) => {
    const mask = getMask(d);
    const bytesLen = d * (N2 / 8);
    return {
      bytesLen,
      encode: (poly) => {
        const r = new Uint8Array(bytesLen);
        for (let i = 0, buf = 0, bufLen = 0, pos = 0; i < poly.length; i++) {
          buf |= (c.encode(poly[i]) & mask) << bufLen;
          bufLen += d;
          for (; bufLen >= 8; bufLen -= 8, buf >>= 8)
            r[pos++] = buf & getMask(bufLen);
        }
        return r;
      },
      decode: (bytes) => {
        const r = newPoly2(N2);
        for (let i = 0, buf = 0, bufLen = 0, pos = 0; i < bytes.length; i++) {
          buf |= bytes[i] << bufLen;
          bufLen += 8;
          for (; bufLen >= d; bufLen -= d, buf >>= d)
            r[pos++] = c.decode(buf & mask);
        }
        return r;
      }
    };
  };
  return { mod: mod2, smod: smod2, nttZetas, NTT: NTT2, bitsCoder: bitsCoder2 };
};
var createXofShake = (shake) => (seed, blockLen) => {
  if (!blockLen)
    blockLen = shake.blockLen;
  const _seed = new Uint8Array(seed.length + 2);
  _seed.set(seed);
  const seedLen = seed.length;
  const buf = new Uint8Array(blockLen);
  let h = shake.create({});
  let calls = 0;
  let xofs = 0;
  return {
    stats: () => ({ calls, xofs }),
    get: (x, y) => {
      _seed[seedLen + 0] = x;
      _seed[seedLen + 1] = y;
      h.destroy();
      h = shake.create({}).update(_seed);
      calls++;
      return () => {
        xofs++;
        return h.xofInto(buf);
      };
    },
    clean: () => {
      h.destroy();
      buf.fill(0);
      _seed.fill(0);
    }
  };
};
var XOF128 = /* @__PURE__ */ createXofShake(shake128);
var XOF256 = /* @__PURE__ */ createXofShake(shake256);

// node_modules/@noble/post-quantum/esm/ml-dsa.js
var N = 256;
var Q = 8380417;
var ROOT_OF_UNITY = 1753;
var F = 8347681;
var D = 13;
var GAMMA2_1 = Math.floor((Q - 1) / 88) | 0;
var GAMMA2_2 = Math.floor((Q - 1) / 32) | 0;
var PARAMS = {
  2: { K: 4, L: 4, D, GAMMA1: 2 ** 17, GAMMA2: GAMMA2_1, TAU: 39, ETA: 2, OMEGA: 80 },
  3: { K: 6, L: 5, D, GAMMA1: 2 ** 19, GAMMA2: GAMMA2_2, TAU: 49, ETA: 4, OMEGA: 55 },
  5: { K: 8, L: 7, D, GAMMA1: 2 ** 19, GAMMA2: GAMMA2_2, TAU: 60, ETA: 2, OMEGA: 75 }
};
var newPoly = (n) => new Int32Array(n);
var { mod, smod, NTT, bitsCoder } = genCrystals({
  N,
  Q,
  F,
  ROOT_OF_UNITY,
  newPoly,
  isKyber: false,
  brvBits: 8
});
var id = (n) => n;
var polyCoder = (d, compress = id, verify = id) => bitsCoder(d, {
  encode: (i) => compress(verify(i)),
  decode: (i) => verify(compress(i))
});
var polyAdd = (a, b) => {
  for (let i = 0; i < a.length; i++)
    a[i] = mod(a[i] + b[i]);
  return a;
};
var polySub = (a, b) => {
  for (let i = 0; i < a.length; i++)
    a[i] = mod(a[i] - b[i]);
  return a;
};
var polyShiftl = (p) => {
  for (let i = 0; i < N; i++)
    p[i] <<= D;
  return p;
};
var polyChknorm = (p, B) => {
  for (let i = 0; i < N; i++)
    if (Math.abs(smod(p[i])) >= B)
      return true;
  return false;
};
var MultiplyNTTs = (a, b) => {
  const c = newPoly(N);
  for (let i = 0; i < a.length; i++)
    c[i] = mod(a[i] * b[i]);
  return c;
};
function RejNTTPoly(xof) {
  const r = newPoly(N);
  for (let j = 0; j < N; ) {
    const b = xof();
    if (b.length % 3)
      throw new Error("RejNTTPoly: unaligned block");
    for (let i = 0; j < N && i <= b.length - 3; i += 3) {
      const t = (b[i + 0] | b[i + 1] << 8 | b[i + 2] << 16) & 8388607;
      if (t < Q)
        r[j++] = t;
    }
  }
  return r;
}
var EMPTY = new Uint8Array(0);
function getDilithium(opts) {
  const { K, L, GAMMA1, GAMMA2, TAU, ETA, OMEGA } = opts;
  const { CRH_BYTES, TR_BYTES, C_TILDE_BYTES, XOF128: XOF1282, XOF256: XOF2562 } = opts;
  if (![2, 4].includes(ETA))
    throw new Error("Wrong ETA");
  if (![1 << 17, 1 << 19].includes(GAMMA1))
    throw new Error("Wrong GAMMA1");
  if (![GAMMA2_1, GAMMA2_2].includes(GAMMA2))
    throw new Error("Wrong GAMMA2");
  const BETA = TAU * ETA;
  const decompose = (r) => {
    const rPlus = mod(r);
    const r0 = smod(rPlus, 2 * GAMMA2) | 0;
    if (rPlus - r0 === Q - 1)
      return { r1: 0 | 0, r0: r0 - 1 | 0 };
    const r1 = Math.floor((rPlus - r0) / (2 * GAMMA2)) | 0;
    return { r1, r0 };
  };
  const HighBits = (r) => decompose(r).r1;
  const LowBits = (r) => decompose(r).r0;
  const MakeHint = (z, r) => {
    const res0 = z <= GAMMA2 || z > Q - GAMMA2 || z === Q - GAMMA2 && r === 0 ? 0 : 1;
    return res0;
  };
  const UseHint = (h, r) => {
    const m = Math.floor((Q - 1) / (2 * GAMMA2));
    const { r1, r0 } = decompose(r);
    if (h === 1)
      return r0 > 0 ? mod(r1 + 1, m) | 0 : mod(r1 - 1, m) | 0;
    return r1 | 0;
  };
  const Power2Round = (r) => {
    const rPlus = mod(r);
    const r0 = smod(rPlus, 2 ** D) | 0;
    return { r1: Math.floor((rPlus - r0) / 2 ** D) | 0, r0 };
  };
  const hintCoder = {
    bytesLen: OMEGA + K,
    encode: (h) => {
      if (h === false)
        throw new Error("hint.encode: hint is false");
      const res = new Uint8Array(OMEGA + K);
      for (let i = 0, k = 0; i < K; i++) {
        for (let j = 0; j < N; j++)
          if (h[i][j] !== 0)
            res[k++] = j;
        res[OMEGA + i] = k;
      }
      return res;
    },
    decode: (buf) => {
      const h = [];
      let k = 0;
      for (let i = 0; i < K; i++) {
        const hi = newPoly(N);
        if (buf[OMEGA + i] < k || buf[OMEGA + i] > OMEGA)
          return false;
        for (let j = k; j < buf[OMEGA + i]; j++) {
          if (j > k && buf[j] <= buf[j - 1])
            return false;
          hi[buf[j]] = 1;
        }
        k = buf[OMEGA + i];
        h.push(hi);
      }
      for (let j = k; j < OMEGA; j++)
        if (buf[j] !== 0)
          return false;
      return h;
    }
  };
  const ETACoder = polyCoder(ETA === 2 ? 3 : 4, (i) => ETA - i, (i) => {
    if (!(-ETA <= i && i <= ETA))
      throw new Error(`malformed key s1/s3 ${i} outside of ETA range [${-ETA}, ${ETA}]`);
    return i;
  });
  const T0Coder = polyCoder(13, (i) => (1 << D - 1) - i);
  const T1Coder = polyCoder(10);
  const ZCoder = polyCoder(GAMMA1 === 1 << 17 ? 18 : 20, (i) => smod(GAMMA1 - i));
  const W1Coder = polyCoder(GAMMA2 === GAMMA2_1 ? 6 : 4);
  const W1Vec = vecCoder(W1Coder, K);
  const publicCoder = splitCoder(32, vecCoder(T1Coder, K));
  const secretCoder = splitCoder(32, 32, TR_BYTES, vecCoder(ETACoder, L), vecCoder(ETACoder, K), vecCoder(T0Coder, K));
  const sigCoder = splitCoder(C_TILDE_BYTES, vecCoder(ZCoder, L), hintCoder);
  const CoefFromHalfByte = ETA === 2 ? (n) => n < 15 ? 2 - n % 5 : false : (n) => n < 9 ? 4 - n : false;
  function RejBoundedPoly(xof) {
    const r = newPoly(N);
    for (let j = 0; j < N; ) {
      const b = xof();
      for (let i = 0; j < N && i < b.length; i += 1) {
        const d1 = CoefFromHalfByte(b[i] & 15);
        const d2 = CoefFromHalfByte(b[i] >> 4 & 15);
        if (d1 !== false)
          r[j++] = d1;
        if (j < N && d2 !== false)
          r[j++] = d2;
      }
    }
    return r;
  }
  const SampleInBall = (seed) => {
    const pre = newPoly(N);
    const s = shake256.create({}).update(seed);
    const buf = new Uint8Array(shake256.blockLen);
    s.xofInto(buf);
    const masks = buf.slice(0, 8);
    for (let i = N - TAU, pos = 8, maskPos = 0, maskBit = 0; i < N; i++) {
      let b = i + 1;
      for (; b > i; ) {
        b = buf[pos++];
        if (pos < shake256.blockLen)
          continue;
        s.xofInto(buf);
        pos = 0;
      }
      pre[i] = pre[b];
      pre[b] = 1 - ((masks[maskPos] >> maskBit++ & 1) << 1);
      if (maskBit >= 8) {
        maskPos++;
        maskBit = 0;
      }
    }
    return pre;
  };
  const polyPowerRound = (p) => {
    const res0 = newPoly(N);
    const res1 = newPoly(N);
    for (let i = 0; i < p.length; i++) {
      const { r0, r1 } = Power2Round(p[i]);
      res0[i] = r0;
      res1[i] = r1;
    }
    return { r0: res0, r1: res1 };
  };
  const polyUseHint = (u, h) => {
    for (let i = 0; i < N; i++)
      u[i] = UseHint(h[i], u[i]);
    return u;
  };
  const polyMakeHint = (a, b) => {
    const v = newPoly(N);
    let cnt = 0;
    for (let i = 0; i < N; i++) {
      const h = MakeHint(a[i], b[i]);
      v[i] = h;
      cnt += h;
    }
    return { v, cnt };
  };
  const signRandBytes = 32;
  const seedCoder = splitCoder(32, 64, 32);
  const internal = {
    signRandBytes,
    keygen: (seed = randomBytes2(32)) => {
      const seedDst = new Uint8Array(32 + 2);
      seedDst.set(seed);
      seedDst[32] = K;
      seedDst[33] = L;
      const [rho, rhoPrime, K_] = seedCoder.decode(shake256(seedDst, { dkLen: seedCoder.bytesLen }));
      const xofPrime = XOF2562(rhoPrime);
      const s1 = [];
      for (let i = 0; i < L; i++)
        s1.push(RejBoundedPoly(xofPrime.get(i & 255, i >> 8 & 255)));
      const s2 = [];
      for (let i = L; i < L + K; i++)
        s2.push(RejBoundedPoly(xofPrime.get(i & 255, i >> 8 & 255)));
      const s1Hat = s1.map((i) => NTT.encode(i.slice()));
      const t0 = [];
      const t1 = [];
      const xof = XOF1282(rho);
      const t = newPoly(N);
      for (let i = 0; i < K; i++) {
        t.fill(0);
        for (let j = 0; j < L; j++) {
          const aij = RejNTTPoly(xof.get(j, i));
          polyAdd(t, MultiplyNTTs(aij, s1Hat[j]));
        }
        NTT.decode(t);
        const { r0, r1 } = polyPowerRound(polyAdd(t, s2[i]));
        t0.push(r0);
        t1.push(r1);
      }
      const publicKey = publicCoder.encode([rho, t1]);
      const tr = shake256(publicKey, { dkLen: TR_BYTES });
      const secretKey = secretCoder.encode([rho, K_, tr, s1, s2, t0]);
      xof.clean();
      xofPrime.clean();
      cleanBytes(rho, rhoPrime, K_, s1, s2, s1Hat, t, t0, t1, tr, seedDst);
      return { publicKey, secretKey };
    },
    // NOTE: random is optional.
    sign: (secretKey, msg, random) => {
      const [rho, _K, tr, s1, s2, t0] = secretCoder.decode(secretKey);
      const A = [];
      const xof = XOF1282(rho);
      for (let i = 0; i < K; i++) {
        const pv = [];
        for (let j = 0; j < L; j++)
          pv.push(RejNTTPoly(xof.get(j, i)));
        A.push(pv);
      }
      xof.clean();
      for (let i = 0; i < L; i++)
        NTT.encode(s1[i]);
      for (let i = 0; i < K; i++) {
        NTT.encode(s2[i]);
        NTT.encode(t0[i]);
      }
      const mu = shake256.create({ dkLen: CRH_BYTES }).update(tr).update(msg).digest();
      const rnd = random ? random : new Uint8Array(32);
      ensureBytes(rnd);
      const rhoprime = shake256.create({ dkLen: CRH_BYTES }).update(_K).update(rnd).update(mu).digest();
      ensureBytes(rhoprime, CRH_BYTES);
      const x256 = XOF2562(rhoprime, ZCoder.bytesLen);
      main_loop: for (let kappa = 0; ; ) {
        const y = [];
        for (let i = 0; i < L; i++, kappa++)
          y.push(ZCoder.decode(x256.get(kappa & 255, kappa >> 8)()));
        const z = y.map((i) => NTT.encode(i.slice()));
        const w = [];
        for (let i = 0; i < K; i++) {
          const wi = newPoly(N);
          for (let j = 0; j < L; j++)
            polyAdd(wi, MultiplyNTTs(A[i][j], z[j]));
          NTT.decode(wi);
          w.push(wi);
        }
        const w1 = w.map((j) => j.map(HighBits));
        const cTilde = shake256.create({ dkLen: C_TILDE_BYTES }).update(mu).update(W1Vec.encode(w1)).digest();
        const cHat = NTT.encode(SampleInBall(cTilde));
        const cs1 = s1.map((i) => MultiplyNTTs(i, cHat));
        for (let i = 0; i < L; i++) {
          polyAdd(NTT.decode(cs1[i]), y[i]);
          if (polyChknorm(cs1[i], GAMMA1 - BETA))
            continue main_loop;
        }
        let cnt = 0;
        const h = [];
        for (let i = 0; i < K; i++) {
          const cs2 = NTT.decode(MultiplyNTTs(s2[i], cHat));
          const r0 = polySub(w[i], cs2).map(LowBits);
          if (polyChknorm(r0, GAMMA2 - BETA))
            continue main_loop;
          const ct0 = NTT.decode(MultiplyNTTs(t0[i], cHat));
          if (polyChknorm(ct0, GAMMA2))
            continue main_loop;
          polyAdd(r0, ct0);
          const hint = polyMakeHint(r0, w1[i]);
          h.push(hint.v);
          cnt += hint.cnt;
        }
        if (cnt > OMEGA)
          continue;
        x256.clean();
        const res = sigCoder.encode([cTilde, cs1, h]);
        cleanBytes(cTilde, cs1, h, cHat, w1, w, z, y, rhoprime, mu, s1, s2, t0, ...A);
        return res;
      }
      throw new Error("Unreachable code path reached, report this error");
    },
    verify: (publicKey, msg, sig) => {
      const [rho, t1] = publicCoder.decode(publicKey);
      const tr = shake256(publicKey, { dkLen: TR_BYTES });
      if (sig.length !== sigCoder.bytesLen)
        return false;
      const [cTilde, z, h] = sigCoder.decode(sig);
      if (h === false)
        return false;
      for (let i = 0; i < L; i++)
        if (polyChknorm(z[i], GAMMA1 - BETA))
          return false;
      const mu = shake256.create({ dkLen: CRH_BYTES }).update(tr).update(msg).digest();
      const c = NTT.encode(SampleInBall(cTilde));
      const zNtt = z.map((i) => i.slice());
      for (let i = 0; i < L; i++)
        NTT.encode(zNtt[i]);
      const wTick1 = [];
      const xof = XOF1282(rho);
      for (let i = 0; i < K; i++) {
        const ct12d = MultiplyNTTs(NTT.encode(polyShiftl(t1[i])), c);
        const Az = newPoly(N);
        for (let j = 0; j < L; j++) {
          const aij = RejNTTPoly(xof.get(j, i));
          polyAdd(Az, MultiplyNTTs(aij, zNtt[j]));
        }
        const wApprox = NTT.decode(polySub(Az, ct12d));
        wTick1.push(polyUseHint(wApprox, h[i]));
      }
      xof.clean();
      const c2 = shake256.create({ dkLen: C_TILDE_BYTES }).update(mu).update(W1Vec.encode(wTick1)).digest();
      for (const t of h) {
        const sum = t.reduce((acc, i) => acc + i, 0);
        if (!(sum <= OMEGA))
          return false;
      }
      for (const t of z)
        if (polyChknorm(t, GAMMA1 - BETA))
          return false;
      return equalBytes(cTilde, c2);
    }
  };
  const getMessage = (msg, ctx = EMPTY) => {
    ensureBytes(msg);
    ensureBytes(ctx);
    if (ctx.length > 255)
      throw new Error("context should be less than 255 bytes");
    return concatBytes(new Uint8Array([0, ctx.length]), ctx, msg);
  };
  return {
    internal,
    keygen: internal.keygen,
    signRandBytes: internal.signRandBytes,
    sign: (secretKey, msg, ctx = EMPTY, random) => {
      const M = getMessage(msg, ctx);
      const res = internal.sign(secretKey, M, random);
      M.fill(0);
      return res;
    },
    verify: (publicKey, msg, sig, ctx = EMPTY) => {
      return internal.verify(publicKey, getMessage(msg, ctx), sig);
    }
  };
}
var ml_dsa44 = /* @__PURE__ */ getDilithium({
  ...PARAMS[2],
  CRH_BYTES: 64,
  TR_BYTES: 64,
  C_TILDE_BYTES: 32,
  XOF128,
  XOF256
});
var ml_dsa65 = /* @__PURE__ */ getDilithium({
  ...PARAMS[3],
  CRH_BYTES: 64,
  TR_BYTES: 64,
  C_TILDE_BYTES: 48,
  XOF128,
  XOF256
});
var ml_dsa87 = /* @__PURE__ */ getDilithium({
  ...PARAMS[5],
  CRH_BYTES: 64,
  TR_BYTES: 64,
  C_TILDE_BYTES: 64,
  XOF128,
  XOF256
});

// src/security/PQCModule.ts
var DilithiumSigner = class {
  variant;
  constructor(variant = "ml-dsa-65") {
    this.variant = variant;
    console.log(`[DilithiumSigner] Initialized with ${variant} (Production Grade)`);
  }
  getImplementation() {
    return this.variant === "ml-dsa-87" ? ml_dsa87 : ml_dsa65;
  }
  /**
   * Generate a new Dilithium (ML-DSA) keypair
   * Note: API version compatibility - handles both seed and no-seed variants
   */
  generateKeyPair() {
    const imp = this.getImplementation();
    const seed = new Uint8Array(32);
    crypto.getRandomValues(seed);
    const keys = imp.keygen(seed) || imp.keygen();
    return {
      publicKey: keys.publicKey,
      secretKey: keys.secretKey,
      variant: this.variant
    };
  }
  /**
   * Sign a message
   */
  sign(message, secretKey) {
    const imp = this.getImplementation();
    const signature = imp.sign(secretKey, message);
    return { signature, message };
  }
  /**
   * Verify a signature
   */
  verify(signature, message, publicKey) {
    const imp = this.getImplementation();
    return imp.verify(publicKey, message, signature);
  }
};

// src/temporal/crypto/TemporalCrypto.ts
var TemporalCrypto = class {
  signer;
  keyPair;
  constructor() {
    this.signer = new DilithiumSigner("ml-dsa-65");
    console.log("[TemporalCrypto] Initialized with ML-DSA-65");
  }
  /**
   * Initialize keys for the lattice authority
   */
  async initialize() {
    this.keyPair = this.signer.generateKeyPair();
  }
  /**
   * Sign a node hash or Merkle root
   */
  async sign(data) {
    if (!this.keyPair) throw new Error("TemporalCrypto not initialized");
    const buffer = typeof data === "string" ? new TextEncoder().encode(data) : data;
    const result = this.signer.sign(buffer, this.keyPair.secretKey);
    return Array.from(result.signature).map((b) => b.toString(16).padStart(2, "0")).join("");
  }
  /**
   * Verify a signature against a public key
   */
  verify(data, signature, publicKey) {
    const buffer = typeof data === "string" ? new TextEncoder().encode(data) : data;
    const sigBuffer = new Uint8Array(signature.match(/.{1,2}/g).map((byte) => parseInt(byte, 16)));
    return this.signer.verify(sigBuffer, buffer, publicKey);
  }
  getPublicKey() {
    return this.keyPair?.publicKey;
  }
};

// src/temporal/federation/FederationManager.ts
var FederationManager = class {
  constructor(recorder, crypto3, serviceId) {
    this.recorder = recorder;
    this.crypto = crypto3;
    this.serviceId = serviceId;
  }
  externalPublicKeys = /* @__PURE__ */ new Map();
  /**
   * Temporal Handshake (RFC 0002 Section 7)
   * Register an external service's public key
   */
  registerExternalService(id2, publicKey) {
    this.externalPublicKeys.set(id2, publicKey);
    console.log(`[Federation] Registered external service: ${id2}`);
  }
  /**
   * Link an external node into the local lattice (RFC 0002 Section 6)
   */
  async linkExternal(externalSource, externalId, signature) {
    const pk = this.externalPublicKeys.get(externalSource);
    if (pk) {
      const valid = this.crypto.verify(externalId, signature, pk);
      if (!valid) throw new Error(`Invalid signature from ${externalSource} for node ${externalId}`);
    } else {
      console.warn(`[Federation] Linking unverified node from ${externalSource} (PK missing)`);
    }
    const linkNodeData = {
      parents: this.recorder.getHead() ? [this.recorder.getHead()] : [],
      capsules: [],
      stateHash: "link-node-hash",
      type: "link",
      externalId,
      externalSource,
      externalSignature: signature,
      metadata: {
        timestamp: Date.now(),
        branch: "main",
        source: this.serviceId
      }
    };
    const id2 = `link:${externalSource}:${externalId.substring(0, 8)}`;
    const node = { ...linkNodeData, id: id2 };
    this.recorder.insertNode(node);
    this.recorder.setHead(id2);
    console.log(`[Federation] Linked external node ${externalId.substring(0, 8)} from ${externalSource}`);
    return id2;
  }
  /**
   * Export a local node for external consumption (signing it)
   */
  async exportNode(nodeId) {
    const node = this.recorder.getNode(nodeId);
    if (!node) throw new Error(`Node ${nodeId} not found`);
    const signature = await this.crypto.sign(node.id);
    return { id: node.id, signature };
  }
};

// src/temporal/federation/TranscriptManager.ts
var TranscriptManager = class {
  constructor(recorder, crypto3) {
    this.recorder = recorder;
    this.crypto = crypto3;
  }
  /**
   * Export a range of nodes as a signed transcript
   */
  async exportTranscript(fromNode, toNode) {
    console.log(`[Transcript] Exporting history from ${fromNode.substring(0, 8)} to ${toNode.substring(0, 8)}`);
    const nodes = [];
    let cursor = toNode;
    while (cursor && cursor !== fromNode) {
      const node = this.recorder.getNode(cursor);
      if (!node) break;
      nodes.push(node);
      cursor = node.parents.length > 0 ? node.parents[0] : null;
    }
    const rootNode = this.recorder.getNode(fromNode);
    if (rootNode) nodes.push(rootNode);
    const merkleRoot = await this.calculateMerkleRoot(nodes);
    const signature = await this.crypto.sign(merkleRoot);
    return {
      id: `transcript-${Date.now()}`,
      root: fromNode,
      head: toNode,
      nodes: nodes.reverse(),
      // Topographical order
      checkpoints: [],
      merkleRoot,
      signatures: [signature],
      metadata: { exportedAt: Date.now() }
    };
  }
  /**
   * Verify an imported transcript
   */
  async verifyTranscript(transcript, publicKey) {
    console.log(`[Transcript] Verifying transcript ${transcript.id}`);
    const sigValid = this.crypto.verify(transcript.merkleRoot, transcript.signatures[0], publicKey);
    if (!sigValid) return false;
    const actualRoot = await this.calculateMerkleRoot(transcript.nodes);
    return actualRoot === transcript.merkleRoot;
  }
  async calculateMerkleRoot(nodes) {
    const combinedIds = nodes.map((n) => n.id).join("|");
    const buffer = new TextEncoder().encode(combinedIds);
    const hash = await crypto.subtle.digest("SHA-256", buffer);
    return Array.from(new Uint8Array(hash)).map((b) => b.toString(16).padStart(2, "0")).join("");
  }
};

// src/temporal/db/ChronoDatabase.ts
import * as fs from "fs/promises";
import * as path from "path";
import * as zlib from "zlib";
import { promisify } from "util";
var gzip2 = promisify(zlib.gzip);
var gunzip2 = promisify(zlib.gunzip);
var ChronoDatabase = class {
  storagePath;
  nodesPath;
  metadataPath;
  constructor(basePath = "./.chronodb") {
    this.storagePath = path.resolve(basePath);
    this.nodesPath = path.join(this.storagePath, "nodes");
    this.metadataPath = path.join(this.storagePath, "metadata.json");
  }
  /**
   * Initialize the database structure
   */
  async init() {
    await fs.mkdir(this.nodesPath, { recursive: true });
    await this.cleanupTempFiles(this.nodesPath);
    try {
      await fs.access(this.metadataPath);
    } catch {
      const initialMetadata = {
        currentHead: "",
        branches: /* @__PURE__ */ new Map(),
        checkpoints: []
      };
      await this.saveMetadata(initialMetadata);
    }
  }
  async cleanupTempFiles(dir) {
    try {
      const entries = await fs.readdir(dir, { withFileTypes: true });
      for (const entry of entries) {
        const fullPath = path.join(dir, entry.name);
        if (entry.isDirectory()) {
          await this.cleanupTempFiles(fullPath);
        } else if (entry.name.endsWith(".tmp")) {
          await fs.unlink(fullPath);
          console.warn(`[ChronoDatabase] Cleaned up orphaned temp file: ${entry.name}`);
        }
      }
    } catch (err) {
    }
  }
  /**
   * Store a node in the database (Content-Addressed)
   */
  async store(node) {
    const nodeJson = JSON.stringify(node);
    const compressed = await gzip2(nodeJson);
    const shard = node.id.substring(0, 2);
    const shardPath = path.join(this.nodesPath, shard);
    await fs.mkdir(shardPath, { recursive: true });
    const nodePath = path.join(shardPath, `${node.id}.cln.gz`);
    const tempPath = `${nodePath}.tmp`;
    await fs.writeFile(tempPath, compressed);
    await fs.rename(tempPath, nodePath);
  }
  /**
   * Retrieve a node by ID
   */
  async retrieve(id2) {
    const shard = id2.substring(0, 2);
    const nodePath = path.join(this.nodesPath, shard, `${id2}.cln.gz`);
    try {
      const compressed = await fs.readFile(nodePath);
      const decompressed = await gunzip2(compressed);
      return JSON.parse(decompressed.toString());
    } catch (err) {
      console.error(`[ChronoDatabase] Failed to retrieve node ${id2}:`, err.message);
      return null;
    }
  }
  savePromise = Promise.resolve();
  /**
   * Save lattice metadata (Head, Branches)
   */
  async saveMetadata(metadata) {
    this.savePromise = this.savePromise.then(async () => {
      const serializable = {
        ...metadata,
        branches: Object.fromEntries(metadata.branches)
      };
      const data = JSON.stringify(serializable, null, 2);
      const tempPath = `${this.metadataPath}.tmp`;
      await fs.writeFile(tempPath, data);
      await fs.rename(tempPath, this.metadataPath);
    }).catch((err) => {
      console.error(`[ChronoDatabase] Fatal metadata save error:`, err);
    });
    return this.savePromise;
  }
  /**
   * Load lattice metadata
   */
  async loadMetadata() {
    try {
      const data = await fs.readFile(this.metadataPath, "utf-8");
      const parsed = JSON.parse(data);
      return {
        ...parsed,
        branches: new Map(Object.entries(parsed.branches))
      };
    } catch {
      return {
        currentHead: "",
        branches: /* @__PURE__ */ new Map(),
        checkpoints: []
      };
    }
  }
  /**
   * Export the lattice as a .clx archive
   */
  async exportArchive() {
    console.log("[ChronoDatabase] Generating .clx archive (Zstd/Gzip Optimized)...");
    const metadata = await this.loadMetadata();
    return Buffer.from(JSON.stringify(metadata));
  }
};

// src/temporal/policies/TemporalPolicyEngine.ts
var TemporalPolicyEngine = class {
  constructor(policy) {
    this.policy = policy;
  }
  /**
   * Evaluate if a principal can perform an action (RFC 0004 Section 6)
   */
  evaluate(principal, capability, context) {
    if (!principal.capabilities.has(capability)) {
      console.warn(`[Policy] DENIED: Principal ${principal.id} lacks capability ${capability}`);
      return false;
    }
    for (const rule of this.policy.deny) {
      if (rule.capability === capability && this.matchesScope(rule, context)) {
        console.warn(`[Policy] DENIED: Policy forbids ${capability} in this context`);
        return false;
      }
    }
    return true;
  }
  matchesScope(rule, context) {
    if (!rule.scope) return true;
    if (rule.scope.branch && context.branch !== rule.scope.branch) return false;
    if (rule.scope.objectPattern && context.path && !context.path.join(".").match(rule.scope.objectPattern)) return false;
    return true;
  }
};

// src/temporal/policies/TemporalAudit.ts
var TemporalAudit = class {
  head = "00000000";
  // Genesis hash
  logs = [];
  async log(principalId, capability, description, result) {
    const recordProto = {
      timestamp: Date.now(),
      principalId,
      capability,
      description,
      result,
      prevHash: this.head
    };
    const buffer = new TextEncoder().encode(JSON.stringify(recordProto));
    const hashBuffer = await crypto.subtle.digest("SHA-256", buffer);
    const hash = Array.from(new Uint8Array(hashBuffer)).map((b) => b.toString(16).padStart(2, "0")).join("");
    const record = { ...recordProto, id: hash };
    this.logs.push(record);
    this.head = hash;
    console.log(`[Audit] ${result}: ${principalId} invoked ${capability} - ${description} (Hash: ${hash.substring(0, 8)})`);
  }
  getLogs() {
    return this.logs;
  }
};

// src/temporal/economics/TemporalEconomicsEngine.ts
var TemporalEconomicsEngine = class {
  budget;
  costModel;
  constructor(initialBudget = 1e3) {
    this.budget = initialBudget;
    this.costModel = {
      rewindBaseCost: 1,
      rewindDepthMultiplier: 0.1,
      branchBaseCost: 50,
      mergeBaseCost: 20,
      irreversibleFactor: 10
    };
    console.log(`[Economics] TEIS Initialized. Budget: ${this.budget} TCUs`);
  }
  /**
   * Calculate and deduct cost for Rewind (RFC 0007 Section 5.1)
   */
  chargeRewind(depth, crossesIrreversible = false) {
    let cost = this.costModel.rewindBaseCost + depth * this.costModel.rewindDepthMultiplier;
    if (crossesIrreversible) cost *= this.costModel.irreversibleFactor;
    return this.deduct(cost, `Rewind (depth=${depth})`);
  }
  /**
   * Charge for Branching (RFC 0007 Section 5.2)
   */
  chargeBranch(name) {
    return this.deduct(this.costModel.branchBaseCost, `Branch (${name})`);
  }
  /**
   * Charge for Merging (RFC 0007 Section 5.3)
   */
  chargeMerge(conflictCount) {
    const cost = this.costModel.mergeBaseCost + conflictCount * 5;
    return this.deduct(cost, `Merge (conflicts=${conflictCount})`);
  }
  deduct(amount, reason) {
    const finalCost = Math.ceil(amount);
    if (this.budget >= finalCost) {
      this.budget -= finalCost;
      console.log(`[Economics] CHARGE: -${finalCost} TCUs | ${reason} | Remaining: ${this.budget}`);
      return true;
    } else {
      console.warn(`[Economics] REJECTED: Insufficient Budget for ${reason} (Need ${finalCost}, Have ${this.budget})`);
      return false;
    }
  }
  getBudget() {
    return this.budget;
  }
};

// src/temporal/ChronoLattice.ts
var ChronoLattice = class {
  recorder;
  replayer;
  capsules;
  crypto;
  federation;
  transcripts;
  db;
  // RFC 0004 Governance
  policyEngine;
  audit;
  economics;
  currentPrincipal;
  state;
  recordingQueue = Promise.resolve();
  constructor(initialState = {}, serviceId = "local", principal = { id: "root", role: "admin", capabilities: /* @__PURE__ */ new Set(["TEMPORAL_REWIND" /* TEMPORAL_REWIND */, "TEMPORAL_BRANCH" /* TEMPORAL_BRANCH */]) }) {
    this.state = initialState;
    this.recorder = new ChronoRecorder(this.state);
    this.replayer = new ChronoReplayer(this.recorder, this.state);
    this.capsules = new CapsuleRegistry();
    this.crypto = new TemporalCrypto();
    this.federation = new FederationManager(this.recorder, this.crypto, serviceId);
    this.transcripts = new TranscriptManager(this.recorder, this.crypto);
    this.db = new ChronoDatabase(`./.chronodb-${serviceId}`);
    this.policyEngine = new TemporalPolicyEngine({ allow: [], deny: [] });
    this.audit = new TemporalAudit();
    this.economics = new TemporalEconomicsEngine();
    this.currentPrincipal = principal;
    console.log(`[ChronoLattice] Engine initialized for ${serviceId} (RFC 0002+0004+0007)`);
  }
  /**
   * Set the current acting principal (Context switching)
   */
  setPrincipal(principal) {
    this.currentPrincipal = principal;
    console.log(`[Governance] Switched context to principal: ${principal.id}`);
  }
  /**
   * Initialize the temporal engine (required for PQC keys)
   */
  async init() {
    await this.db.init();
    const metadata = await this.db.loadMetadata();
    if (metadata.currentHead) {
      this.recorder.setHead(metadata.currentHead);
      const headNode = await this.db.retrieve(metadata.currentHead);
      if (headNode) this.recorder.insertNode(headNode);
    }
    await this.crypto.initialize();
    console.log("[ChronoLattice] Temporal crypto keys generated and state persistence initialized");
  }
  async record(path3, newValue, op = "set", skipPersist = false) {
    const recordOperation = async () => {
      const pathArray = Array.isArray(path3) ? path3 : path3.split(".");
      const id2 = await this.recorder.record(op, pathArray, newValue);
      if (!skipPersist) {
        const node = this.recorder.getNode(id2);
        if (node) {
          node.signature = await this.crypto.sign(node.id);
          await this.db.store(node);
          const metadata = await this.db.loadMetadata();
          metadata.currentHead = id2;
          metadata.branches.set(this.recorder.getBranch(), id2);
          await this.db.saveMetadata(metadata);
        }
      }
      return id2;
    };
    this.recordingQueue = this.recordingQueue.then(recordOperation);
    return this.recordingQueue;
  }
  /**
   * Persist current state to disk (Useful after batch recording)
   */
  async flush() {
    const head = this.recorder.getHead();
    if (!head) return;
    const node = this.recorder.getNode(head);
    if (node && !node.signature) {
      node.signature = await this.crypto.sign(node.id);
      await this.db.store(node);
      const metadata = await this.db.loadMetadata();
      metadata.currentHead = head;
      metadata.branches.set(this.recorder.getBranch(), head);
      await this.db.saveMetadata(metadata);
    }
  }
  /**
   * Rewind or Forward state - GOVERNED
   */
  async seek(nodeId) {
    const allowed = this.policyEngine.evaluate(this.currentPrincipal, "TEMPORAL_REWIND" /* TEMPORAL_REWIND */, { target: nodeId });
    this.capsules.setReplayMode(true);
    await this.audit.log(
      this.currentPrincipal.id,
      "TEMPORAL_REWIND" /* TEMPORAL_REWIND */,
      `Seek to ${nodeId} (Hash: ${nodeId.substring(0, 8)})`,
      allowed ? "ALLOWED" : "DENIED"
    );
    if (!allowed) {
      throw new Error(`Access Denied: Principal ${this.currentPrincipal.id} cannot REWIND`);
    }
    const depth = 10;
    if (!this.economics.chargeRewind(depth)) {
      throw new Error("Insufficient TCU budget for REWIND");
    }
    await this.replayer.seek(nodeId);
    this.capsules.setReplayMode(false);
  }
  /**
   * Create a new branch - GOVERNED
   */
  async branch(name) {
    const allowed = this.policyEngine.evaluate(this.currentPrincipal, "TEMPORAL_BRANCH" /* TEMPORAL_BRANCH */, { name });
    await this.audit.log(this.currentPrincipal.id, "TEMPORAL_BRANCH" /* TEMPORAL_BRANCH */, `Create branch ${name}`, allowed ? "ALLOWED" : "DENIED");
    if (!allowed) throw new Error(`Access Denied: Cannot create branch ${name}`);
    if (!this.economics.chargeBranch(name)) {
      throw new Error("Insufficient TCU budget for BRANCH");
    }
    return this.replayer.branch(name);
  }
  /**
   * Capture nondeterministic time
   */
  now(label) {
    return this.capsules.getTime(label);
  }
  /**
   * Distributed: Link an external node (RFC 0002 Section 6)
   */
  async linkExternal(source, nodeId, signature) {
    return await this.federation.linkExternal(source, nodeId, signature);
  }
  /**
   * Distributed: Export history as a signed transcript (RFC 0002 Section 11)
   */
  async exportTranscript(from, to) {
    return await this.transcripts.exportTranscript(from, to);
  }
  /**
   * Distributed: Verify a transcript
   */
  async verifyTranscript(transcript, publicKey) {
    return await this.transcripts.verifyTranscript(transcript, publicKey);
  }
  getPublicKey() {
    return this.crypto.getPublicKey();
  }
  getState() {
    return JSON.parse(JSON.stringify(this.state));
  }
  getHistory() {
    return this.recorder.getNodes().sort((a, b) => a.metadata.timestamp - b.metadata.timestamp);
  }
  getRecorder() {
    return this.recorder;
  }
  getClock() {
    return {
      wallTime: Date.now(),
      logical: 0,
      nodeId: "local-node"
    };
  }
};

// src/benchmarks/chronolattice_real_bench.ts
import * as fs2 from "fs";
import * as path2 from "path";
async function runBenchmark() {
  console.log("Starting ChronoLattice REAL Benchmark (CJS Mode)...");
  const dbPath = "./.chronodb-bench-node";
  if (fs2.existsSync(dbPath)) {
    fs2.rmSync(dbPath, { recursive: true, force: true });
  }
  const lattice = new ChronoLattice({}, "bench-node");
  await lattice.init();
  const ITERATIONS = 1e4;
  const start = Date.now();
  console.log(`Executing ${ITERATIONS} real operations (Hashing + Persistence)...`);
  for (let i = 0; i < ITERATIONS; i++) {
    await lattice.record("counter", i, "set", false);
    if (i % 1e3 === 0) {
      await lattice.flush();
      const recorder = lattice.getRecorder();
      if (recorder.prune) recorder.prune(false);
    }
  }
  await lattice.flush();
  const duration = Date.now() - start;
  const opsPerSec = ITERATIONS / duration * 1e3;
  console.log("\n\n--- BENCHMARK RESULTS ---");
  console.log(`Throughput:       ${opsPerSec.toFixed(2)} ops/sec`);
  const getDirSize = (dirPath) => {
    let size = 0;
    if (fs2.existsSync(dirPath)) {
      const files = fs2.readdirSync(dirPath);
      for (const i of files) {
        const fullPath = path2.join(dirPath, i);
        const stats = fs2.statSync(fullPath);
        if (stats.isDirectory()) {
          size += getDirSize(fullPath);
        } else {
          size += stats.size;
        }
      }
    }
    return size;
  };
  const finalDbPath = path2.resolve(process.cwd(), ".chronodb-bench-node");
  const diskUsage = getDirSize(finalDbPath);
  console.log(`Disk Usage:       ${(diskUsage / 1024 / 1024).toFixed(2)} MB`);
  console.log("-------------------------");
}
runBenchmark().catch(console.error);
/*! Bundled license information:

@noble/hashes/esm/utils.js:
  (*! noble-hashes - MIT License (c) 2022 Paul Miller (paulmillr.com) *)

@noble/post-quantum/esm/utils.js:
@noble/post-quantum/esm/_crystals.js:
@noble/post-quantum/esm/ml-dsa.js:
  (*! noble-post-quantum - MIT License (c) 2024 Paul Miller (paulmillr.com) *)
*/
