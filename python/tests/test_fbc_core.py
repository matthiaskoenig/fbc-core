"""The Python surface of fbc-core, as a caller uses it."""

import pathlib
import re
import sys

import fbc_core
import pytest

DATA = pathlib.Path(__file__).resolve().parents[2] / "crates/model/tests/data"


@pytest.fixture
def model_text() -> str:
    return (DATA / "e_coli_core.xml").read_text()


@pytest.fixture
def fbc_v1_text() -> str:
    return (DATA / "fbc_v1.xml").read_text()


def test_the_growth_rate_matches_cobrapy(model_text):
    assert abs(fbc_core.fba(model_text)[0]["value"] - 0.8739215069684303) < 1e-9


def test_the_frog_tables_have_a_row_per_objective_reaction_and_gene(model_text):
    t = fbc_core.frog(model_text)
    assert len(t["objective"]) == 1
    assert len(t["fva"]) == 95
    assert len(t["reaction_deletion"]) == 95
    assert len(t["gene_deletion"]) == 137


def test_the_regression_of_issue_108_cannot_recur(model_text):
    # a gene in no association knocks out nothing, so its row carries the wild type's value
    # rather than being reported as a lethal deletion
    wild = fbc_core.fba(model_text)[0]["value"]
    rows = fbc_core.gene_deletion(model_text, genes=["G_b2276", "G_b0008"])
    g = {r["id"]: r["value"] for r in rows}
    assert g["G_b2276"] < 0.5
    assert abs(g["G_b0008"] - wild) < 1e-9


def test_an_unknown_reaction_raises_rather_than_aborting(model_text):
    # Review Focus 1: a panic here would abort the interpreter, so a bad name has to be an
    # exception the caller can catch
    with pytest.raises(fbc_core.FbcCoreError, match="R_nope"):
        fbc_core.fva(model_text, reactions=["R_nope"])


def test_an_fbc_version_1_model_raises_with_its_message(fbc_v1_text):
    with pytest.raises(fbc_core.FbcCoreError, match="fbc version 1"):
        fbc_core.fba(fbc_v1_text)


def test_the_exact_mode_is_asked_for_and_reports_a_fraction(model_text):
    assert fbc_core.fba(model_text)[0]["exact_value"] is None
    exact = fbc_core.fba(model_text, mode="exact")[0]
    assert "/" in exact["exact_value"]
    assert abs(exact["value"] - 0.8739215069684303) < 1e-9


def test_the_wheel_is_abi3():
    # the extension carries no CPython version tag, so one wheel serves every supported version
    name = pathlib.Path(fbc_core._core.__file__).name
    assert "abi3" in name or sys.platform == "win32", name


def test_the_package_reports_its_version() -> None:
    """A tool which writes its name into a report needs its version too.

    FROG metadata names the software that produced a report and its version, so a consumer
    of this package cannot fill that in without asking the package what it is.
    """
    assert re.fullmatch(r"\d+\.\d+\.\d+.*", fbc_core.__version__), fbc_core.__version__


def test_the_package_names_its_solver_and_its_version() -> None:
    """A FROG report names the solver too, and the field is required to be present.

    `feasible` is linked into this wheel rather than installed beside it, so nothing at run
    time can be asked what version it is: it is read from the lock file at build time.
    """
    assert fbc_core.SOLVER == "feasible"
    assert re.fullmatch(r"\d+\.\d+\.\d+.*", fbc_core.SOLVER_VERSION), (
        fbc_core.SOLVER_VERSION
    )


def test_a_report_archive_reads_back_with_the_engine_and_solver_named(model_text):
    tables = fbc_core.frog(model_text)
    omex = fbc_core.archive(
        model_text, tables, filename="e_coli_core.xml", key="curator"
    )
    assert isinstance(omex, bytes)

    contents = fbc_core.read_archive(omex)
    assert contents["filename"] == "e_coli_core.xml"
    assert contents["model"] == model_text
    [found] = contents["reports"]
    assert found["key"] == "curator"
    metadata = found["report"]["metadata"]
    assert metadata["software"]["frog"] == {
        "name": "fbc-core",
        "version": fbc_core.__version__,
        "url": "https://github.com/matthiaskoenig/fbc-core",
    }
    assert metadata["software"]["solver"] == {
        "name": fbc_core.SOLVER,
        "version": fbc_core.SOLVER_VERSION,
    }
    assert re.fullmatch(r"\d{4}-\d{2}-\d{2}", metadata["frog_date"])
    assert len(found["report"]["fva"]) == len(tables["fva"])


def test_what_is_not_an_archive_is_refused_in_words():
    with pytest.raises(fbc_core.FbcCoreError):
        fbc_core.read_archive(b"not a zip")
