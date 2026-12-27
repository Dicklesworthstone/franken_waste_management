/**
 * Just enough WASI preview1 to run FrankenWaste's own Rust in a page: arguments, stdin, stdout and stderr, and one
 * read-only directory tree held in memory and preopened at /data. Nothing reaches the network or a disk.
 */

const OK = 0;
const BADF = 8;
const INVAL = 28;
const NOENT = 44;
const NOSYS = 52;
const NOTDIR = 54;
const DIR = 3;
const FILE = 4;

class Exit {
  constructor(readonly code: number) {}
}

export interface Run {
  code: number;
  out: string;
  err: string;
  ms: number;
}
export type Files = Map<string, Uint8Array>;
interface Open {
  data: Uint8Array;
  at: number;
  /** The directory's path under /data, or undefined for a file. */
  dir?: string;
}

const utf8 = new TextEncoder();
const text = new TextDecoder();
const clean = (path: string) =>
  path
    .split("/")
    .filter((p) => p && p !== ".")
    .join("/");

/** Every directory a set of files implies, with its entries: name to file or directory. */
function tree(files: Files) {
  const dirs = new Map<string, Map<string, number>>([["", new Map()]]);
  for (const path of files.keys()) {
    const parts = path.split("/");
    parts.forEach((name, i) => {
      const parent = parts.slice(0, i).join("/");
      if (!dirs.has(parent)) dirs.set(parent, new Map());
      dirs.get(parent)!.set(name, i === parts.length - 1 ? FILE : DIR);
    });
  }
  return dirs;
}

const join = (parts: Uint8Array[]) => {
  const all = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) {
    all.set(p, at);
    at += p.length;
  }
  return all;
};

/** Runs a WASI command module once. A replay cut fixes only its realtime clock. */
export function run(module: WebAssembly.Module, args: string[], stdin = "", files: Files = new Map(), asOf?: Date): Run {
  const realtime = asOf === undefined ? undefined : BigInt(asOf.getTime()) * 1_000_000n;
  if (realtime !== undefined && BigInt.asUintN(64, realtime) !== realtime) throw RangeError("The replay time is outside the WASI clock range.");
  const argv = ["fwaste", ...args].map((a) => utf8.encode(`${a}\0`));
  const dirs = tree(files);
  const out: Uint8Array[] = [];
  const err: Uint8Array[] = [];
  const none = new Uint8Array();
  const fds = new Map<number, Open>([
    [0, { data: utf8.encode(stdin), at: 0 }],
    [3, { data: none, at: 0, dir: "" }],
  ]);
  let next = 4;
  let memory: WebAssembly.Memory;
  const view = () => new DataView(memory.buffer);
  const bytes = () => new Uint8Array(memory.buffer);
  const string = (ptr: number, len: number) => text.decode(bytes().subarray(ptr, ptr + len));
  /** Where a path relative to an open directory points, and what is there. */
  const find = (fd: number, ptr: number, len: number) => {
    const from = fds.get(fd);
    if (from?.dir === undefined) return { error: from ? NOTDIR : BADF };
    const path = clean(`${from.dir}/${string(ptr, len)}`);
    if (dirs.has(path)) return { path, dir: true, data: none };
    const data = files.get(path);
    return data ? { path, dir: false, data } : { error: NOENT };
  };
  const stat = (ptr: number, dir: boolean, size: number) => {
    const v = view();
    for (let i = 0; i < 64; i += 8) v.setBigUint64(ptr + i, 0n, true);
    v.setUint8(ptr + 16, dir ? DIR : FILE);
    v.setBigUint64(ptr + 24, 1n, true);
    v.setBigUint64(ptr + 32, BigInt(size), true);
    return OK;
  };

  const wasi: Record<string, (...a: any[]) => number> = {
    args_sizes_get(count: number, size: number) {
      view().setUint32(count, argv.length, true);
      view().setUint32(size, argv.reduce((n, a) => n + a.length, 0), true);
      return OK;
    },
    args_get(list: number, buf: number) {
      let at = buf;
      argv.forEach((a, i) => {
        view().setUint32(list + i * 4, at, true);
        bytes().set(a, at);
        at += a.length;
      });
      return OK;
    },
    environ_sizes_get(count: number, size: number) {
      view().setUint32(count, 0, true);
      view().setUint32(size, 0, true);
      return OK;
    },
    environ_get: () => OK,
    fd_write(fd: number, iovs: number, n: number, written: number) {
      if (fd !== 1 && fd !== 2) return BADF;
      let total = 0;
      for (let i = 0; i < n; i++) {
        const ptr = view().getUint32(iovs + i * 8, true);
        const len = view().getUint32(iovs + i * 8 + 4, true);
        (fd === 1 ? out : err).push(bytes().slice(ptr, ptr + len));
        total += len;
      }
      view().setUint32(written, total, true);
      return OK;
    },
    fd_read(fd: number, iovs: number, n: number, read: number) {
      const f = fds.get(fd);
      if (!f || f.dir !== undefined) return BADF;
      let total = 0;
      for (let i = 0; i < n; i++) {
        const ptr = view().getUint32(iovs + i * 8, true);
        const len = view().getUint32(iovs + i * 8 + 4, true);
        const part = f.data.subarray(f.at, f.at + len);
        bytes().set(part, ptr);
        f.at += part.length;
        total += part.length;
        if (part.length < len) break;
      }
      view().setUint32(read, total, true);
      return OK;
    },
    fd_readdir(fd: number, buf: number, room: number, cookie: bigint, used: number) {
      const f = fds.get(fd);
      if (f?.dir === undefined) return f ? NOTDIR : BADF;
      const list = [...dirs.get(f.dir)!];
      const parts: Uint8Array[] = [];
      list.slice(Number(cookie)).forEach(([name, kind], i) => {
        const raw = utf8.encode(name);
        const head = new DataView(new ArrayBuffer(24));
        head.setBigUint64(0, cookie + BigInt(i + 1), true);
        head.setUint32(16, raw.length, true);
        head.setUint8(20, kind);
        parts.push(new Uint8Array(head.buffer), raw);
      });
      // A buffer filled to the brim tells the caller to ask again from the last whole entry.
      const all = join(parts).subarray(0, room);
      bytes().set(all, buf);
      view().setUint32(used, all.length, true);
      return OK;
    },
    fd_close(fd: number) {
      return fds.delete(fd) ? OK : BADF;
    },
    fd_fdstat_get(fd: number, ptr: number) {
      const f = fds.get(fd);
      if (!f && fd > 2) return BADF;
      const v = view();
      v.setUint8(ptr, fd <= 2 ? 2 : f?.dir !== undefined ? DIR : FILE);
      v.setUint16(ptr + 2, 0, true);
      v.setBigUint64(ptr + 8, 0xffffffffn, true);
      v.setBigUint64(ptr + 16, 0xffffffffn, true);
      return OK;
    },
    fd_filestat_get(fd: number, ptr: number) {
      const f = fds.get(fd);
      return f ? stat(ptr, f.dir !== undefined, f.data.length) : BADF;
    },
    path_filestat_get(fd: number, _flags: number, path: number, len: number, ptr: number) {
      const at = find(fd, path, len);
      return at.data ? stat(ptr, at.dir, at.data.length) : at.error;
    },
    fd_prestat_get(fd: number, ptr: number) {
      if (fd !== 3) return BADF;
      view().setUint8(ptr, 0);
      view().setUint32(ptr + 4, "/data".length, true);
      return OK;
    },
    fd_prestat_dir_name(fd: number, ptr: number, len: number) {
      if (fd !== 3) return BADF;
      bytes().set(utf8.encode("/data").subarray(0, len), ptr);
      return OK;
    },
    path_open(fd: number, _look: number, path: number, len: number, flags: number, _r: bigint, _i: bigint, _f: number, opened: number) {
      // Creating, exclusive and truncating opens (1, 4, 8) are refused: the tree is read-only.
      if (flags & 0xd) return INVAL;
      const at = find(fd, path, len);
      if (!at.data) return at.error;
      if (flags & 2 && !at.dir) return NOTDIR;
      fds.set(next, { data: at.data, at: 0, dir: at.dir ? at.path : undefined });
      view().setUint32(opened, next++, true);
      return OK;
    },
    proc_exit(code: number) {
      throw new Exit(code);
    },
    random_get(ptr: number, len: number) {
      crypto.getRandomValues(bytes().subarray(ptr, ptr + len));
      return OK;
    },
    clock_time_get(id: number, _precision: bigint, ptr: number) {
      // WASI clock 0 is CLOCK_REALTIME. Elapsed time must keep advancing during replay.
      const ns = id === 0 && realtime !== undefined ? realtime : BigInt(Math.round(performance.timeOrigin + performance.now())) * 1_000_000n;
      view().setBigUint64(ptr, ns, true);
      return OK;
    },
  };
  const instance = new WebAssembly.Instance(module, {
    wasi_snapshot_preview1: new Proxy(wasi, { get: (all, name: string) => all[name] ?? (() => NOSYS) }),
  });
  memory = instance.exports.memory as WebAssembly.Memory;
  const start = performance.now();
  let code = 0;
  try {
    (instance.exports._start as () => void)();
  } catch (e) {
    if (!(e instanceof Exit)) throw e;
    code = e.code;
  }
  return { code, out: text.decode(join(out)), err: text.decode(join(err)), ms: performance.now() - start };
}
