"""fbc-core: FROG curation of SBML fbc models.

Five calls, one per algorithm. Each takes the SBML document as text and gives back plain Python
data - lists and dictionaries straight out of the engine's JSON - so nothing here needs a
class to be understood.

Every call also takes ``mode``. The default, ``"float"``, is the floating point solve a FROG
report is made of today. ``"exact"`` solves the same program in exact rational arithmetic: the
same numbers on every platform, at a cost of about 1.6x, and the optimum additionally as a
``"numerator/denominator"`` string. It is an alternative mode a caller asks for, never the
default.

Two more calls write a FROG report, the tables and the record of what produced them, as a
COMBINE archive and read one back.

Example:
    >>> import fbc_core
    >>> model_text = open("e_coli_core.xml").read()
    >>> tables = fbc_core.frog(model_text)
    >>> len(tables["fva"])
    95
    >>> omex = fbc_core.archive(model_text, tables, filename="e_coli_core.xml")
"""

from __future__ import annotations

import datetime
import json
import platform
from importlib.metadata import PackageNotFoundError, version
from typing import Any

from fbc_core import _core

__all__ = [
    "ABI_VERSION",
    "SOLVER",
    "SOLVER_VERSION",
    "FbcCoreError",
    "__version__",
    "archive",
    "fba",
    "frog",
    "fva",
    "gene_deletion",
    "reaction_deletion",
    "read_archive",
]

#: The version of the engine's JSON contract, which every answer carries.
try:
    __version__: str = version("fbc_core")
except (
    PackageNotFoundError
):  # pragma: no cover - only when run from a source tree uninstalled
    __version__ = "0.0.0"
"""The version of this package, which a FROG report names as the software it came from."""

ABI_VERSION: int = _core.ABI_VERSION

SOLVER: str = _core.SOLVER
"""The linear programming solver compiled into this package."""

SOLVER_VERSION: str = _core.SOLVER_VERSION
"""Its version, fixed when this package was built, because it is linked in rather than installed."""

#: One row of a table, as the engine writes it.
type Row = dict[str, Any]


class FbcCoreError(Exception):
    """The engine refused the request, and this is what it said.

    Every refusal arrives as this exception: a document the reader will not read, an identifier
    the model does not carry, a request the contract does not understand. The engine itself
    raises nothing and reports the reason instead, because a panic in an extension module would
    abort the interpreter; this is where that reported reason becomes a Python exception.
    """


def _run(model_text: str, request: dict[str, Any]) -> Any:
    """Runs one request and unwraps the answer.

    Args:
        model_text: The SBML document.
        request: The request, in the shape the engine's contract fixes.

    Returns:
        Whatever the algorithm produced.

    Raises:
        FbcCoreError: The engine reported a reason instead of a result.
    """
    answer = json.loads(_core.run_json(model_text, json.dumps(request)))
    result = answer["result"]
    if "error" in result:
        raise FbcCoreError(result["error"]["message"])
    return result["ok"]


def fba(
    model_text: str,
    objective: str | None = None,
    mode: str = "float",
) -> list[Row]:
    """Flux balance analysis.

    Args:
        model_text: The SBML document.
        objective: The ``fbc:id`` of the objective. By default every objective of the model is
            analysed, in document order, which is what a FROG report asks for.
        mode: ``"float"`` or ``"exact"``.

    Returns:
        One row per objective analysed, each with its ``objective_id``, ``status``, ``value``,
        ``exact_value`` and the ``fluxes`` of every reaction.

    Raises:
        FbcCoreError: The document was refused, or the model has no such objective.
    """
    return _run(
        model_text,
        {"algorithm": "fba", "objective": objective, "mode": mode},
    )


def fva(
    model_text: str,
    fraction_of_optimum: float = 1.0,
    reactions: list[str] | None = None,
    objective: str | None = None,
    mode: str = "float",
) -> list[Row]:
    """Flux variability analysis.

    Args:
        model_text: The SBML document.
        fraction_of_optimum: The fraction of the optimum the objective is held at while every
            flux is measured. A FROG report asks for 1.0, the optimal face itself.
        reactions: The reactions to analyse, by identifier. Every reaction by default.
        objective: The ``fbc:id`` of the objective. The model's active one by default.
        mode: ``"float"`` or ``"exact"``.

    Returns:
        One row per reaction, each with its ``reaction``, ``flux``, ``status``, ``minimum`` and
        ``maximum``. A direction with no optimum is ``None`` rather than a number.

    Raises:
        FbcCoreError: The document was refused, or the model has no such reaction or objective.
    """
    return _run(
        model_text,
        {
            "algorithm": "fva",
            "objective": objective,
            "fraction_of_optimum": fraction_of_optimum,
            "reactions": reactions,
            "mode": mode,
        },
    )


def reaction_deletion(
    model_text: str,
    reactions: list[str] | None = None,
    objective: str | None = None,
    mode: str = "float",
) -> list[Row]:
    """Single reaction deletion.

    Args:
        model_text: The SBML document.
        reactions: The reactions to delete, one at a time, by identifier. Every reaction by
            default.
        objective: The ``fbc:id`` of the objective. The model's active one by default.
        mode: ``"float"`` or ``"exact"``.

    Returns:
        One row per reaction, each with its ``id``, ``status`` and ``value``. A deletion which
        leaves no feasible point has a ``value`` of ``None``, never a value of zero.

    Raises:
        FbcCoreError: The document was refused, or the model has no such reaction or objective.
    """
    return _run(
        model_text,
        {
            "algorithm": "reaction_deletion",
            "objective": objective,
            "reactions": reactions,
            "mode": mode,
        },
    )


def gene_deletion(
    model_text: str,
    genes: list[str] | None = None,
    objective: str | None = None,
    mode: str = "float",
) -> list[Row]:
    """Single gene product deletion.

    A gene's deletion knocks out the reactions whose gene product association it falsifies,
    which is none for a gene in no association: that row carries the wild type's value.

    Args:
        model_text: The SBML document.
        genes: The gene products to delete, one at a time, by identifier. Every gene product by
            default.
        objective: The ``fbc:id`` of the objective. The model's active one by default.
        mode: ``"float"`` or ``"exact"``.

    Returns:
        One row per gene product, each with its ``id``, ``status`` and ``value``.

    Raises:
        FbcCoreError: The document was refused, or the model has no such gene product or
            objective.
    """
    return _run(
        model_text,
        {
            "algorithm": "gene_deletion",
            "objective": objective,
            "genes": genes,
            "mode": mode,
        },
    )


def frog(
    model_text: str,
    fraction_of_optimum: float = 1.0,
    mode: str = "float",
) -> dict[str, list[Row]]:
    """The four tables of a FROG report.

    Args:
        model_text: The SBML document.
        fraction_of_optimum: The fraction of the optimum the variability table holds the
            objective at. A FROG report asks for 1.0.
        mode: ``"float"`` or ``"exact"``.

    Returns:
        The tables ``objective``, ``fva``, ``reaction_deletion`` and ``gene_deletion``, each a
        list of rows in the shape the FROG specification fixes.

    Raises:
        FbcCoreError: The document was refused.
    """
    return _run(
        model_text,
        {
            "algorithm": "frog",
            "fraction_of_optimum": fraction_of_optimum,
            "mode": mode,
        },
    )


def archive(
    model_text: str,
    tables: dict[str, list[Row]],
    filename: str = "model.xml",
    *,
    key: str = "fbc-core",
    date: str | None = None,
    environment: str | None = None,
) -> bytes:
    """A FROG report of the model, as the bytes of a COMBINE archive.

    The archive carries the model as its master entry and the report under ``./FROG/<key>``:
    the four tables and ``metadata.json``, which names this engine and its solver with their
    versions. Where each file goes and how it is declared is the engine's decision, so the
    archive is the one the command line and a page write.

    Args:
        model_text: The SBML document the tables are of.
        tables: The four tables, as :func:`frog` gave them for this document.
        filename: What the archive calls the model, and what the report is about.
        key: The report's directory under ``./FROG`` and its id; normally the curator's name.
        date: The day the report is dated, as ``YYYY-MM-DD``; today by default.
        environment: Where it ran; the platform by default.

    Returns:
        The archive.

    Raises:
        FbcCoreError: The archive could not be written.
    """
    spec = {
        "filename": filename,
        "model": model_text,
        "reports": [
            {
                "key": key,
                "date": date or datetime.date.today().isoformat(),
                "environment": environment or platform.platform(),
                **tables,
            }
        ],
    }
    try:
        return bytes(_core.write_archive(json.dumps(spec)))
    except ValueError as error:
        raise FbcCoreError(str(error)) from None


def read_archive(data: bytes) -> dict[str, Any]:
    """The model a COMBINE archive is about, and every FROG report in it.

    Args:
        data: The archive.

    Returns:
        ``filename`` and ``model``, the document's name and text, and ``reports``: one entry per
        report, with its ``key``, its ``location`` and the ``report`` itself, whose
        ``metadata`` and four tables are in the shape :func:`frog` gives.

    Raises:
        FbcCoreError: The bytes are not an archive this engine can read.
    """
    try:
        return json.loads(_core.read_archive(data))
    except ValueError as error:
        raise FbcCoreError(str(error)) from None
