//! The stoichiometry in compressed sparse column form.

use fbc_core_model::{FbcModel, ModelError};
use std::collections::BTreeMap;

fn from_str(text: &str) -> Result<FbcModel, ModelError> {
    FbcModel::from_sbml(&sbmlsim_sbml::read(text)?.model)
}

fn ecoli() -> FbcModel {
    from_str(&std::fs::read_to_string("tests/data/e_coli_core.xml").unwrap()).unwrap()
}

/// The column of a reaction as `species -> coefficient`, which is how a test reads it.
fn column(m: &FbcModel, reaction: &str) -> BTreeMap<String, f64> {
    let i = m.reaction_index(reaction).unwrap();
    m.stoichiometry
        .column(i)
        .map(|(r, v)| (m.species[r].clone(), v))
        .collect()
}

/// A document whose single reaction lists the given reactants and products.
fn doc(species: &[&str], reactants: &str, products: &str) -> String {
    let species: String = species
        .iter()
        .map(|s| {
            format!(
                r#"<species id="{s}" compartment="c" hasOnlySubstanceUnits="false"
               boundaryCondition="false" constant="false"/>"#
            )
        })
        .collect::<Vec<_>>()
        .join("\n      ");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<sbml xmlns="http://www.sbml.org/sbml/level3/version1/core"
      xmlns:fbc="http://www.sbml.org/sbml/level3/version1/fbc/version2"
      level="3" version="1" fbc:required="false">
  <model id="m" fbc:strict="true">
    <listOfCompartments><compartment id="c" constant="true"/></listOfCompartments>
    <listOfSpecies>
      {species}
    </listOfSpecies>
    <listOfParameters>
      <parameter id="lb" value="-1000" constant="true"/>
      <parameter id="ub" value="1000" constant="true"/>
    </listOfParameters>
    <listOfReactions>
      <reaction id="R1" reversible="true" fast="false"
                fbc:lowerFluxBound="lb" fbc:upperFluxBound="ub">
        <listOfReactants>{reactants}</listOfReactants>
        <listOfProducts>{products}</listOfProducts>
      </reaction>
    </listOfReactions>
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

fn reference(species: &str, stoichiometry: f64) -> String {
    format!(
        r#"<speciesReference species="{species}" stoichiometry="{stoichiometry}" constant="true"/>"#
    )
}

#[test]
fn the_column_of_a_reaction_is_its_stoichiometry() {
    let m = ecoli();
    let col = column(&m, "R_PGI");
    assert_eq!(
        col,
        BTreeMap::from([("M_g6p_c".to_string(), -1.0), ("M_f6p_c".to_string(), 1.0)])
    );
}

#[test]
fn a_boundary_species_carries_no_row() {
    let text = doc(&["A", "B"], &reference("A", 1.0), &reference("B", 1.0)).replace(
        r#"id="B" compartment="c" hasOnlySubstanceUnits="false"
               boundaryCondition="false""#,
        r#"id="B" compartment="c" hasOnlySubstanceUnits="false"
               boundaryCondition="true""#,
    );
    let m = from_str(&text).unwrap();
    assert_eq!(m.species, vec!["A".to_string()]);
    assert_eq!(m.stoichiometry.n_rows, 1);
    assert_eq!(column(&m, "R1"), BTreeMap::from([("A".to_string(), -1.0)]));
}

#[test]
fn the_same_species_twice_in_one_reaction_sums() {
    // 2 A -> B written as two reactant references of A gives -2.0, not -1.0, and one entry
    let reactants = format!("{}{}", reference("A", 1.0), reference("A", 1.0));
    let m = from_str(&doc(&["A", "B"], &reactants, &reference("B", 1.0))).unwrap();
    assert_eq!(
        column(&m, "R1"),
        BTreeMap::from([("A".to_string(), -2.0), ("B".to_string(), 1.0)])
    );
    assert_eq!(m.stoichiometry.column(0).count(), 2);
}

#[test]
fn a_species_a_reaction_names_but_the_model_does_not_declare_is_refused() {
    let text = doc(&["A"], &reference("A", 1.0), &reference("M_ghost_c", 1.0));
    assert!(matches!(
        from_str(&text).unwrap_err(),
        ModelError::UnknownSpecies { species, .. } if species == "M_ghost_c"
    ));
}

#[test]
fn a_species_on_both_sides_cancels_to_its_net_coefficient() {
    // A + B -> A + C leaves A with 0.0, and the entry is dropped rather than stored as zero
    let reactants = format!("{}{}", reference("A", 1.0), reference("B", 1.0));
    let products = format!("{}{}", reference("A", 1.0), reference("C", 1.0));
    let m = from_str(&doc(&["A", "B", "C"], &reactants, &products)).unwrap();
    assert_eq!(
        column(&m, "R1"),
        BTreeMap::from([("B".to_string(), -1.0), ("C".to_string(), 1.0)])
    );
}

#[test]
fn a_missing_stoichiometry_is_one() {
    let reactants = r#"<speciesReference species="A" constant="true"/>"#;
    let m = from_str(&doc(&["A", "B"], reactants, &reference("B", 1.0))).unwrap();
    assert_eq!(column(&m, "R1")["A"], -1.0);
}

#[test]
fn every_column_of_e_coli_core_is_sorted_by_row() {
    let m = ecoli();
    for i in 0..m.reactions.len() {
        let rows: Vec<usize> = m.stoichiometry.column(i).map(|(r, _)| r).collect();
        assert!(
            rows.windows(2).all(|w| w[0] < w[1]),
            "column {i} is not sorted"
        );
    }
}
