//! Gene-protein-reaction evaluation.
//!
//! This is where cameo was silently wrong for years (issue #108 of fbc_curation): an `or` over
//! isozymes must survive the loss of one branch, an `and` over subunits must not, and a
//! reaction with no association at all must never be knocked out.

use fbc_core_model::{FbcModel, ModelError};

fn from_str(text: &str) -> Result<FbcModel, ModelError> {
    FbcModel::from_sbml(&sbmlsim_sbml::read(text)?.model)
}

fn ecoli() -> FbcModel {
    from_str(&std::fs::read_to_string("tests/data/e_coli_core.xml").unwrap()).unwrap()
}

/// A document with two reactions and the given gene products and associations.
fn doc(gene_products: &str, association_r1: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<sbml xmlns="http://www.sbml.org/sbml/level3/version1/core"
      xmlns:fbc="http://www.sbml.org/sbml/level3/version1/fbc/version2"
      level="3" version="1" fbc:required="false">
  <model id="m" fbc:strict="true">
    <listOfCompartments><compartment id="c" constant="true"/></listOfCompartments>
    <listOfSpecies>
      <species id="A" compartment="c" hasOnlySubstanceUnits="false"
               boundaryCondition="false" constant="false"/>
      <species id="B" compartment="c" hasOnlySubstanceUnits="false"
               boundaryCondition="false" constant="false"/>
    </listOfSpecies>
    <listOfParameters>
      <parameter id="lb" value="-1000" constant="true"/>
      <parameter id="ub" value="1000" constant="true"/>
    </listOfParameters>
    <listOfReactions>
      <reaction id="R1" reversible="true" fast="false"
                fbc:lowerFluxBound="lb" fbc:upperFluxBound="ub">
        <listOfReactants>
          <speciesReference species="A" stoichiometry="1" constant="true"/>
        </listOfReactants>
        <listOfProducts>
          <speciesReference species="B" stoichiometry="1" constant="true"/>
        </listOfProducts>
        {association_r1}
      </reaction>
      <reaction id="R2" reversible="true" fast="false"
                fbc:lowerFluxBound="lb" fbc:upperFluxBound="ub">
        <listOfReactants>
          <speciesReference species="B" stoichiometry="1" constant="true"/>
        </listOfReactants>
        <listOfProducts>
          <speciesReference species="A" stoichiometry="1" constant="true"/>
        </listOfProducts>
      </reaction>
    </listOfReactions>
    <fbc:listOfGeneProducts>
      {gene_products}
    </fbc:listOfGeneProducts>
    <fbc:listOfObjectives fbc:activeObjective="obj">
      <fbc:objective fbc:id="obj" fbc:type="maximize">
        <fbc:listOfFluxObjectives>
          <fbc:fluxObjective fbc:reaction="R1" fbc:coefficient="1"/>
        </fbc:listOfFluxObjectives>
      </fbc:objective>
    </fbc:listOfObjectives>
  </model>
</sbml>"#
    )
}

fn gene(id: &str, label: &str) -> String {
    format!(r#"<fbc:geneProduct fbc:id="{id}" fbc:label="{label}"/>"#)
}

const GENES_ABC: &str = r#"<fbc:geneProduct fbc:id="G_a" fbc:label="a"/>
      <fbc:geneProduct fbc:id="G_b" fbc:label="b"/>
      <fbc:geneProduct fbc:id="G_c" fbc:label="c"/>"#;

#[test]
fn an_or_survives_the_loss_of_one_branch() {
    // issue #108: G_b0008 has the isozyme talA, so R_TALA survives its loss
    let m = ecoli();
    assert!(
        !m.knockouts("G_b0008")
            .iter()
            .any(|&i| m.reactions[i] == "R_TALA")
    );
}

#[test]
fn an_and_does_not_survive_the_loss_of_one_subunit() {
    // G_b2276 is a subunit of the NADH dehydrogenase complex
    let m = ecoli();
    assert!(
        m.knockouts("G_b2276")
            .iter()
            .any(|&i| m.reactions[i] == "R_NADH16")
    );
}

#[test]
fn a_reaction_with_no_association_is_never_knocked_out() {
    // the shape of #108: an absent association must not evaluate to false for every gene
    let m = ecoli();
    let free: Vec<usize> = (0..m.reactions.len())
        .filter(|&i| m.associations[i].is_none())
        .collect();
    assert!(
        !free.is_empty(),
        "e_coli_core has reactions with no association"
    );
    for g in &m.gene_products {
        for &i in &free {
            assert!(
                !m.knockouts(&g.id).contains(&i),
                "{} knocked out {}, which carries no association",
                g.id,
                m.reactions[i]
            );
        }
    }
}

#[test]
fn a_gene_product_in_no_association_knocks_out_nothing() {
    // declared in listOfGeneProducts, named by no geneProductAssociation
    let genes = format!(
        "{}\n      {}",
        gene("G_used", "used"),
        gene("G_spare", "spare")
    );
    let association = r#"<fbc:geneProductAssociation>
          <fbc:geneProductRef fbc:geneProduct="G_used"/>
        </fbc:geneProductAssociation>"#;
    let m = from_str(&doc(&genes, association)).unwrap();
    assert!(m.gene_index("G_spare").is_some());
    assert!(m.knockouts("G_spare").is_empty());
    assert_eq!(m.knockouts("G_used"), vec![0]);
}

#[test]
fn an_unknown_gene_knocks_out_nothing() {
    assert!(ecoli().knockouts("G_not_a_gene").is_empty());
}

#[test]
fn a_gene_is_found_by_its_id_and_by_its_label() {
    // `G_b0008` is the fbc:id, `b0008` the fbc:label; both resolve and both knock out the same
    // reactions, so a caller using cobrapy's stripped identifiers is not silently a no-op
    let m = ecoli();
    assert_eq!(m.gene_index("G_b0008"), m.gene_index("b0008"));
    assert_eq!(m.knockouts("G_b0008"), m.knockouts("b0008"));
    assert_eq!(m.knockouts("G_b2276"), m.knockouts("b2276"));
    assert!(!m.knockouts("b2276").is_empty());
}

#[test]
fn nested_and_inside_or_evaluates_as_written() {
    // (G_a and G_b) or G_c: losing G_a keeps R1 through G_c, and losing G_c keeps it through
    // the complex, so neither alone knocks it out; the association is false for no single gene
    let association = r#"<fbc:geneProductAssociation>
          <fbc:or>
            <fbc:and>
              <fbc:geneProductRef fbc:geneProduct="G_a"/>
              <fbc:geneProductRef fbc:geneProduct="G_b"/>
            </fbc:and>
            <fbc:geneProductRef fbc:geneProduct="G_c"/>
          </fbc:or>
        </fbc:geneProductAssociation>"#;
    let m = from_str(&doc(GENES_ABC, association)).unwrap();
    for g in ["G_a", "G_b", "G_c"] {
        assert!(m.knockouts(g).is_empty(), "{g} knocked out R1 on its own");
    }
}

#[test]
fn nested_or_inside_and_evaluates_as_written() {
    // (G_a or G_b) and G_c: losing G_c knocks R1 out, losing G_a does not
    let association = r#"<fbc:geneProductAssociation>
          <fbc:and>
            <fbc:or>
              <fbc:geneProductRef fbc:geneProduct="G_a"/>
              <fbc:geneProductRef fbc:geneProduct="G_b"/>
            </fbc:or>
            <fbc:geneProductRef fbc:geneProduct="G_c"/>
          </fbc:and>
        </fbc:geneProductAssociation>"#;
    let m = from_str(&doc(GENES_ABC, association)).unwrap();
    assert_eq!(m.knockouts("G_c"), vec![0]);
    assert!(m.knockouts("G_a").is_empty());
    assert!(m.knockouts("G_b").is_empty());
}

#[test]
fn a_single_gene_reference_is_knocked_out_by_that_gene() {
    let association = r#"<fbc:geneProductAssociation>
          <fbc:geneProductRef fbc:geneProduct="G_a"/>
        </fbc:geneProductAssociation>"#;
    let m = from_str(&doc(GENES_ABC, association)).unwrap();
    assert_eq!(m.knockouts("G_a"), vec![0]);
    assert!(m.knockouts("G_b").is_empty());
}
