"""The Rust extension module.

`py.typed` promises this package is typed, and the wrapper in `__init__.py` is fully
annotated, but without this file the extension itself is `Any` to a type checker: a caller
who misspells `run_json` or passes it a `bytes` gets no warning, and the annotations of
`__init__.py` rest on an untyped foundation.

The module is built from `crates/python/src/lib.rs`, which is the one place to change if
these signatures move.
"""

ABI_VERSION: int
"""The version of the JSON contract this module speaks."""

SOLVER: str
"""The linear programming solver compiled in."""

SOLVER_VERSION: str
"""Its version, which the engine pins exactly."""

def run_json(model_text: str, request_json: str) -> str:
    """Answers one request about one SBML document.

    Both arguments and the answer are text. A refusal is an answer too, carrying the reason
    under `result.error`, so this never raises for a bad model or a bad request.
    """

def write_archive(spec_json: str) -> bytes:
    """Builds a COMBINE archive from the JSON of `fbc_core_abi::archive::ArchiveSpec`.

    Raises `ValueError` with the engine's own words when the archive could not be built.
    """

def read_archive(archive: bytes) -> str:
    """The model and every FROG report a COMBINE archive holds, as JSON.

    Raises `ValueError` with the engine's own words when the archive could not be read.
    """
