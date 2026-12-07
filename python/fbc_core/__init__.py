"""fbc-core: FROG curation of SBML fbc models.

Five calls, one per algorithm. Each takes the SBML document as text and gives back plain Python
data - lists and dictionaries straight out of the engine's JSON - so nothing here needs a
class to be understood.

Every call also takes ``mode``. The default, ``"float"``, is the floating point solve a FROG
report is made of today. ``"exact"`` solves the same program in exact rational arithmetic: the
same numbers on every platform, at a cost of about 1.6x, and the optimum additionally as a
``"numerator/denominator"`` string. It is an alternative mode a caller asks for, never the
default.

Example:
    >>> import fbc_core
    >>> tables = fbc_core.frog(open("e_coli_core.xml").read())
    >>> len(tables["fva"])
    95
"""

from __future__ import annotations

import json
from importlib.metadata import PackageNotFoundError, version
from typing import Any

from fbc_core import _core

__all__ = [
    "ABI_VERSION",
    "SOLVER",
    "SOLVER_VERSION",
    "FbcCoreError",
    "__version__",
    "fba",
    "frog",
    "fva",
    "gene_deletion",
    "reaction_deletion",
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
