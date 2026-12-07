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
export class FbcCoreError extends Error {
  /** @param {string} message what the engine said */
  constructor(message) {
    super(message);
    this.name = "FbcCoreError";
  }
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
    return (await WebAssembly.instantiateStreaming(response.clone(), {})).instance;
  } catch {
    return (await WebAssembly.instantiate(await response.arrayBuffer(), {})).instance;
  }
}

/**
 * Loads the engine.
 *
 * @param {BufferSource|WebAssembly.Module|Response|URL|string} source the module, its bytes,
 *   a response carrying it, or where to fetch it from
 * @returns {Promise<{fba: Function, fva: Function, reactionDeletion: Function,
 *   geneDeletion: Function, frog: Function}>} the five algorithms
 * @throws {FbcCoreError} when the module cannot be fetched, or is not this module
 */
export async function load(source) {
  const instance = await instantiate(source);
  const { memory, allocate, deallocate, run } = instance.exports;
  for (const [name, value] of Object.entries({ memory, allocate, deallocate, run })) {
    if (value === undefined) {
      throw new FbcCoreError(`the module exports no ${name}: it is not fbc_core.wasm`);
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
        throw new FbcCoreError("the module could not allocate the answer's length");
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

  return {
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
      { fractionOfOptimum = 1, reactions = null, objective = null, mode = "float" } = {},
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
    async geneDeletion(modelText, { genes = null, objective = null, mode = "float" } = {}) {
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
