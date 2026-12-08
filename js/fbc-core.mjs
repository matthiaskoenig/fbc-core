// fbc-core: FROG curation of SBML fbc models, in a page or in Node.
//
//   import { load } from "fbc-core";
//   const core = await load(new URL("./fbc_core.wasm", import.meta.url));
//   const tables = await core.frog(modelText);
//
// The module this wraps is built for `wasm32-unknown-unknown` and declares no imports at all,
// so it reaches no network, no file and no clock: a page that loads it curates a model with
// nothing behind it. There is no wasm-bindgen here and no generated glue - the interface is the
// C ABI of `allocate`, `run` and `deallocate` (`crates/wasm/src/lib.rs`), and this file is the
// whole of the JavaScript side.
//
// Two things about the boundary are worth knowing if you change this file:
//
//   - Every string crosses as the bytes of its UTF-8 in the module's memory. `TextEncoder` and
//     `TextDecoder` do that, and a length is a count of bytes, never of characters.
//   - A call may grow the module's memory, and growing it detaches every ArrayBuffer onto it.
//     So no view of `memory.buffer` may be held across a call: each is made after the call that
//     could have grown it. A wrapper which held one would read freed or wrong bytes from the
//     second call onwards, which `js/test/wrapper.test.mjs` has a test for.

/** The version of the engine's JSON contract this wrapper speaks. */
export const ABI_VERSION = 1;

/** The size of a `usize` in `wasm32`, which is what `run` writes the answer's length as. */
const WORD = 4;

const encoder = new TextEncoder();
const decoder = new TextDecoder();

/**
 * The engine refused the request, and this is what it said.
 *
 * Every refusal arrives as this error: a document the reader will not read, an identifier the
 * model does not carry, a request the contract does not understand. The module itself throws
 * nothing - a panic in wasm is a trap, and a trapped module is dead - so it reports the reason
 * and this is where that reason becomes an exception.
 */
/**
 * One FROG report to put in an archive: the directory it goes in, what produced it, and the
 * four tables. Without `metadata` the report is this engine's own, and the engine writes the
 * record of it from `key`, `date` and `environment`.
 *
 * @typedef {{key: string, metadata?: object, date?: string, environment?: string, objective: object[], fva: object[], reaction_deletion: object[], gene_deletion: object[]}} ReportSpec
 */

/**
 * What to build an archive from. `into` adds the reports to an archive that exists instead
 * of starting a new one.
 *
 * @typedef {{filename: string, model: string, reports: ReportSpec[], into?: Uint8Array|null}} ArchiveSpec
 */

/**
 * A FROG report an archive held, with the key its directory gave it.
 *
 * @typedef {{key: string, location: string, report: object}} FoundReport
 */

/**
 * What an archive holds: the model it is about, and every FROG report in it.
 *
 * @typedef {{filename: string, model: string, reports: FoundReport[]}} ArchiveContents
 */

/**
 * What a model holds, in document order, which is the order the tables come back in.
 *
 * @typedef {{model: string, reactions: string[], genes: string[], objectives: string[], active_objective: string, species: number}} ModelShape
 */

/**
 * How a call does its arithmetic, and which objective and subset it covers.
 *
 * @typedef {{objective?: string|null, mode?: "float"|"exact"}} Options
 */

/**
 * As [[Options]], and the reactions to cover; absent or null means every reaction.
 *
 * @typedef {{objective?: string|null, mode?: "float"|"exact", reactions?: string[]|null}} ReactionOptions
 */

/**
 * As [[Options]], and the genes to cover; absent or null means every gene product.
 *
 * @typedef {{objective?: string|null, mode?: "float"|"exact", genes?: string[]|null}} GeneOptions
 */

/**
 * As [[ReactionOptions]], and the fraction of the optimum the objective is held at.
 *
 * @typedef {{objective?: string|null, mode?: "float"|"exact", reactions?: string[]|null, fractionOfOptimum?: number}} FvaOptions
 */

/**
 * The four FROG tables.
 *
 * @typedef {{objective: object[], fva: object[], reaction_deletion: object[], gene_deletion: object[]}} FrogTables
 */

/**
 * What the engine is. A FROG report names the software that produced it and the solver that
 * software used, each with a version, and these are those.
 *
 * @typedef {{version: string, solver: string, solverVersion: string, abiVersion: number, frogVersion: string}} About
 */

/**
 * What a report records about itself, beyond what the engine knows. Every field may be left
 * out.
 *
 * @typedef {{filename?: string, key?: string, date?: string, environment?: string}} ReportOptions
 */

/**
 * The engine, instantiated: every call this wrapper offers over one module.
 *
 * Written out rather than left to inference, because the type a caller sees is this
 * annotation: a method missing here is a method a TypeScript caller cannot reach, however
 * well it works at run time.
 *
 * @typedef {object} FbcCore
 * @property {About} about what the engine is: its version and its solver's
 * @property {(modelText: string, tables: FrogTables, options?: ReportOptions) => Promise<Uint8Array>} archive a FROG report as a COMBINE archive
 * @property {(modelText: string) => Promise<ModelShape>} describe what the model holds, without solving
 * @property {(spec: ArchiveSpec) => Promise<Uint8Array>} writeArchive a FROG report into a COMBINE archive
 * @property {(bytes: Uint8Array) => Promise<ArchiveContents>} readArchive the model and reports an archive holds
 * @property {(modelText: string, options?: Options) => Promise<object[]>} fba flux balance analysis
 * @property {(modelText: string, options?: FvaOptions) => Promise<object[]>} fva flux variability analysis
 * @property {(modelText: string, options?: ReactionOptions) => Promise<object[]>} reactionDeletion single reaction deletion
 * @property {(modelText: string, options?: GeneOptions) => Promise<object[]>} geneDeletion single gene deletion
 * @property {(modelText: string, options?: {fractionOfOptimum?: number, mode?: "float"|"exact"}) => Promise<FrogTables>} frog all four tables
 */

export class FbcCoreError extends Error {
  /** @param {string} message what the engine said */
  constructor(message) {
    super(message);
    this.name = "FbcCoreError";
  }
}

/** Today, as a FROG report dates itself: `YYYY-MM-DD`, in UTC. */
function today() {
  return new Date().toISOString().slice(0, 10);
}

/** Where this runs, as a FROG report records it: the browser, or Node and its platform. */
function whereThisRuns() {
  // Node first: it has a `navigator` too, which says less than its own platform does
  if (typeof process !== "undefined" && process.versions?.node) {
    return `Node ${process.versions.node} on ${process.platform}`;
  }
  if (typeof navigator !== "undefined" && typeof navigator.userAgent === "string") {
    return navigator.userAgent;
  }
  return "unknown";
}

/**
 * The source as a URL, or `null` when it is not one.
 *
 * @param {unknown} source whatever the caller gave
 * @returns {URL|null} the URL
 */
function asUrl(source) {
  if (source instanceof URL) {
    return source;
  }
  if (typeof source !== "string") {
    return null;
  }
  try {
    return new URL(source);
  } catch {
    // a relative path, which `fetch` resolves against the page
    return null;
  }
}

/**
 * Instantiates the module from whatever the caller has.
 *
 * @param {BufferSource|WebAssembly.Module|Response|URL|string} source the module, its bytes,
 *   a response carrying it, or where to fetch it from
 * @returns {Promise<WebAssembly.Instance>} the instance
 */
async function instantiate(source) {
  if (source instanceof WebAssembly.Module) {
    return new WebAssembly.Instance(source, {});
  }
  // a file URL is what Node has and what a page never sees, and Node's fetch does not implement
  // the scheme, so the one form of address that works there has to be read rather than fetched
  const url = asUrl(source);
  if (url !== null && url.protocol === "file:") {
    // the specifier is built rather than written, so that a bundler making a browser build does
    // not try to resolve a Node builtin it would refuse
    const { readFile } = await import(`node:${"fs/promises"}`);
    return (await WebAssembly.instantiate(await readFile(url), {})).instance;
  }
  let response = null;
  if (typeof Response !== "undefined" && source instanceof Response) {
    response = source;
  } else if (typeof source === "string" || source instanceof URL) {
    response = await fetch(source);
    if (!response.ok) {
      throw new FbcCoreError(
        `the module could not be fetched from ${source}: ${response.status} ${response.statusText}`,
      );
    }
  }
  if (response === null) {
    return (await WebAssembly.instantiate(source, {})).instance;
  }
  // a static host which does not serve `application/wasm` refuses the streaming compile, and
  // dropping these files on a web host is exactly how this is meant to be used, so the bytes
  // are the fallback rather than an error the caller has to understand
  try {
    return (await WebAssembly.instantiateStreaming(response.clone(), {}))
      .instance;
  } catch {
    return (await WebAssembly.instantiate(await response.arrayBuffer(), {}))
      .instance;
  }
}

/**
 * Loads the engine.
 *
 * @param {BufferSource|WebAssembly.Module|Response|URL|string} source the module, its bytes,
 *   a response carrying it, or where to fetch it from
 * @returns {Promise<FbcCore>} the engine, ready to answer
 * @throws {FbcCoreError} when the module cannot be fetched, or is not this module
 */
export async function load(source) {
  const instance = await instantiate(source);
  const {
    memory,
    allocate,
    deallocate,
    run,
    archive,
    archive_contents,
    last_error,
  } = instance.exports;
  for (const [name, value] of Object.entries({
    memory,
    allocate,
    deallocate,
    run,
    archive,
    archive_contents,
    last_error,
  })) {
    if (value === undefined) {
      throw new FbcCoreError(
        `the module exports no ${name}: it is not fbc_core.wasm`,
      );
    }
  }

  /**
   * Puts bytes into the module's memory.
   *
   * @param {Uint8Array} bytes what to write
   * @returns {[number, number]} the pointer and the length; `[0, 0]` for nothing, which the
   *   module reads as an empty input
   */
  function put(bytes) {
    if (bytes.length === 0) {
      return [0, 0];
    }
    const pointer = allocate(bytes.length) >>> 0;
    if (pointer === 0) {
      throw new FbcCoreError(
        `the module could not allocate ${bytes.length} bytes for the request`,
      );
    }
    // the view is made after `allocate`, which may have grown the memory
    new Uint8Array(memory.buffer, pointer, bytes.length).set(bytes);
    return [pointer, bytes.length];
  }

  /**
   * Runs one request against one document.
   *
   * @param {string} modelText the SBML document
   * @param {object} request the request, in the shape the contract fixes
   * @returns {Promise<any>} whatever the algorithm produced
   * @throws {FbcCoreError} when the engine reported a reason instead of a result
   */
  async function call(modelText, request) {
    // every buffer is claimed inside the guard: a model of tens of megabytes which is written
    // and then followed by a request the module has no room for would otherwise be stranded in
    // the module's memory for the life of the instance
    let model = [0, 0];
    let asked = [0, 0];
    let out = 0;
    let answer;
    try {
      model = put(encoder.encode(modelText));
      asked = put(encoder.encode(JSON.stringify(request)));
      out = allocate(WORD) >>> 0;
      if (out === 0) {
        throw new FbcCoreError(
          "the module could not allocate the answer's length",
        );
      }
      const pointer = run(model[0], model[1], asked[0], asked[1], out) >>> 0;
      // read the length after the call: the memory may have grown and detached any view of it
      const length = new DataView(memory.buffer).getUint32(out, true);
      if (pointer === 0) {
        throw new FbcCoreError("the module gave no answer");
      }
      try {
        answer = decoder.decode(new Uint8Array(memory.buffer, pointer, length));
      } finally {
        deallocate(pointer, length);
      }
    } finally {
      deallocate(model[0], model[1]);
      deallocate(asked[0], asked[1]);
      deallocate(out, WORD);
    }

    const response = JSON.parse(answer);
    if (response.abi_version !== ABI_VERSION) {
      throw new FbcCoreError(
        `this wrapper speaks version ${ABI_VERSION} of the contract and the module speaks ` +
          `${response.abi_version}: they are from different builds`,
      );
    }
    if ("error" in response.result) {
      throw new FbcCoreError(response.result.error.message);
    }
    return response.result.ok;
  }

  /**
   * Reads a buffer the module handed over, and gives it back.
   *
   * @param {number} pointer where it is
   * @param {number} length how long it is
   * @returns {Uint8Array} a copy, owned by the caller
   */
  function take(pointer, length) {
    try {
      // a copy: the module's memory can grow and detach any view of it
      return new Uint8Array(memory.buffer, pointer, length).slice();
    } finally {
      deallocate(pointer, length);
    }
  }

  /** Why the last archive call gave nothing. */
  function reason() {
    let out = 0;
    try {
      out = allocate(WORD) >>> 0;
      if (out === 0) {
        return "the module could not allocate the reason's length";
      }
      const pointer = last_error(out) >>> 0;
      const length = new DataView(memory.buffer).getUint32(out, true);
      if (pointer === 0 || length === 0) {
        if (pointer !== 0) {
          deallocate(pointer, length);
        }
        return "the module gave no reason";
      }
      return decoder.decode(take(pointer, length));
    } finally {
      deallocate(out, WORD);
    }
  }

  /**
   * One call that answers in bytes rather than in the contract's JSON.
   *
   * An archive is a zip, which has no room for a success flag, so a failure is the null
   * pointer and the reason comes from the module separately.
   *
   * @param {Function} entry the module's function
   * @param {Uint8Array} input what to hand it
   * @returns {Uint8Array} what it gave back
   * @throws {FbcCoreError} with the module's own words
   */
  function bytesCall(entry, input) {
    let given = [0, 0];
    let out = 0;
    try {
      given = put(input);
      out = allocate(WORD) >>> 0;
      if (out === 0) {
        throw new FbcCoreError(
          "the module could not allocate the answer's length",
        );
      }
      const pointer = entry(given[0], given[1], out) >>> 0;
      const length = new DataView(memory.buffer).getUint32(out, true);
      if (pointer === 0) {
        throw new FbcCoreError(reason());
      }
      return take(pointer, length);
    } finally {
      deallocate(given[0], given[1]);
      deallocate(out, WORD);
    }
  }

  // asked once: the module cannot change what it is between two calls
  const engine = await call("", { algorithm: "about" });
  /** @type {About} */
  const about = Object.freeze({
    version: engine.version,
    solver: engine.solver,
    solverVersion: engine.solver_version,
    abiVersion: engine.abi_version,
    frogVersion: engine.frog_version,
  });

  /**
   * Writes a FROG report, or several, into a COMBINE archive.
   *
   * @param {ArchiveSpec} spec what to build the archive from
   * @returns {Promise<Uint8Array>} the archive
   */
  async function writeArchive({ filename, model, reports, into = null }) {
    const description = {
      filename,
      model,
      reports,
      into: into === null ? null : Array.from(into),
    };
    return bytesCall(archive, encoder.encode(JSON.stringify(description)));
  }

  return {
    about,

    /**
     * A FROG report of the model, as the bytes of a COMBINE archive.
     *
     * The archive carries the model as its master entry and the report under
     * `./FROG/<key>`: the four tables and `metadata.json`, which names this engine and its
     * solver with their versions. The module has no clock and cannot see where it runs, so
     * the date and the environment are taken here.
     *
     * @param {string} modelText the SBML document the tables are of
     * @param {FrogTables} tables the four tables, as `frog` gave them for this document
     * @param {ReportOptions} [options] what the archive calls the model (`model.xml` by
     *   default), the report's directory and id (`fbc-core`), its date (today) and where it ran
     * @returns {Promise<Uint8Array>} the archive
     * @throws {FbcCoreError} when the engine reported a reason instead of an archive
     */
    async archive(
      modelText,
      tables,
      {
        filename = "model.xml",
        key = "fbc-core",
        date = today(),
        environment = whereThisRuns(),
      } = {},
    ) {
      const { objective, fva, reaction_deletion, gene_deletion } = tables;
      return writeArchive({
        filename,
        model: modelText,
        reports: [
          {
            key,
            date,
            environment,
            objective,
            fva,
            reaction_deletion,
            gene_deletion,
          },
        ],
      });
    },

    /**
     * Writes a FROG report, or several, into a COMBINE archive.
     *
     * Every decision about the archive - where the model goes, which entry is the master,
     * what a report's directory is called, which format URI declares each file - is the
     * engine's. A caller hands over the model and the reports and gets bytes.
     *
     * @param {ArchiveSpec} spec the model, what to call it, the reports to put beside it,
     *   and an archive to add them to rather than starting a new one
     * @returns {Promise<Uint8Array>} the archive
     * @throws {FbcCoreError} when the engine reported a reason instead of an archive
     */
    async writeArchive(spec) {
      return writeArchive(spec);
    },

    /**
     * Reads a COMBINE archive: the model it is about, and every FROG report in it.
     *
     * What counts as a report is the engine's decision, read from the manifest's format
     * URIs. A caller never matches a filename or parses a manifest.
     *
     * @param {Uint8Array} bytes the archive
     * @returns {Promise<ArchiveContents>} what it holds
     * @throws {FbcCoreError} when the archive could not be read
     */
    async readArchive(bytes) {
      return JSON.parse(decoder.decode(bytesCall(archive_contents, bytes)));
    },

    /**
     * What the model holds, without solving anything.
     *
     * The lists are in document order, which is the order the tables come back in, so a
     * caller can split them into contiguous pieces and put the answers back together by
     * position. This is what makes a progress bar and a time estimate possible: how much
     * work a run is, before any of it has been done.
     *
     * @param {string} modelText the SBML document
     * @returns {Promise<ModelShape>} the row names of the variability and deletion tables,
     *   the objectives, and the problem's size
     */
    async describe(modelText) {
      return call(modelText, { algorithm: "describe" });
    },

    /**
     * Flux balance analysis.
     *
     * @param {string} modelText the SBML document
     * @param {{objective?: string|null, mode?: "float"|"exact"}} [options] the objective by its
     *   `fbc:id`, every objective of the model by default, and the arithmetic
     * @returns {Promise<object[]>} one row per objective analysed
     */
    async fba(modelText, { objective = null, mode = "float" } = {}) {
      return call(modelText, { algorithm: "fba", objective, mode });
    },

    /**
     * Flux variability analysis.
     *
     * @param {string} modelText the SBML document
     * @param {{fractionOfOptimum?: number, reactions?: string[]|null,
     *   objective?: string|null, mode?: "float"|"exact"}} [options] the fraction of the optimum
     *   the objective is held at, the reactions to analyse, the objective, and the arithmetic
     * @returns {Promise<object[]>} one row per reaction
     */
    async fva(
      modelText,
      {
        fractionOfOptimum = 1,
        reactions = null,
        objective = null,
        mode = "float",
      } = {},
    ) {
      return call(modelText, {
        algorithm: "fva",
        objective,
        fraction_of_optimum: fractionOfOptimum,
        reactions,
        mode,
      });
    },

    /**
     * Single reaction deletion.
     *
     * @param {string} modelText the SBML document
     * @param {{reactions?: string[]|null, objective?: string|null,
     *   mode?: "float"|"exact"}} [options] the reactions to delete, the objective, the arithmetic
     * @returns {Promise<object[]>} one row per reaction
     */
    async reactionDeletion(
      modelText,
      { reactions = null, objective = null, mode = "float" } = {},
    ) {
      return call(modelText, {
        algorithm: "reaction_deletion",
        objective,
        reactions,
        mode,
      });
    },

    /**
     * Single gene product deletion.
     *
     * @param {string} modelText the SBML document
     * @param {{genes?: string[]|null, objective?: string|null,
     *   mode?: "float"|"exact"}} [options] the gene products to delete, the objective, the
     *   arithmetic
     * @returns {Promise<object[]>} one row per gene product
     */
    async geneDeletion(
      modelText,
      { genes = null, objective = null, mode = "float" } = {},
    ) {
      return call(modelText, {
        algorithm: "gene_deletion",
        objective,
        genes,
        mode,
      });
    },

    /**
     * The four tables of a FROG report.
     *
     * @param {string} modelText the SBML document
     * @param {{fractionOfOptimum?: number, mode?: "float"|"exact"}} [options] the fraction of
     *   the optimum the variability table holds the objective at, and the arithmetic
     * @returns {Promise<{objective: object[], fva: object[], reaction_deletion: object[],
     *   gene_deletion: object[]}>} the four tables
     */
    async frog(modelText, { fractionOfOptimum = 1, mode = "float" } = {}) {
      return call(modelText, {
        algorithm: "frog",
        fraction_of_optimum: fractionOfOptimum,
        mode,
      });
    },
  };
}
