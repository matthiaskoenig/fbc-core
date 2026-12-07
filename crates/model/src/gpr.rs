//! Gene-protein-reaction evaluation.
//!
//! A reaction's association says which gene products it needs. Knocking a gene out asks one
//! question of that tree: can the reaction still carry flux? An `or` survives while any branch
//! does, an `and` only while all of them do.
//!
//! Two cases decide whether this is right, and both were wrong in cameo for years (issue #108
//! of `fbc_curation`). A reaction with an `or` over isozymes must survive the loss of one of
//! them. A reaction with **no association at all** must never be knocked out: an empty tree is
//! not a false one, and treating it as false made every gene deletion return the wild type.

use crate::FbcModel;
use sbmlsim_sbml::Gpr;

/// Whether a reaction with this association can still carry flux once `knocked_out` is gone.
pub fn active(gpr: &Gpr, knocked_out: &str) -> bool {
    match gpr {
        Gpr::Ref(id) => id != knocked_out,
        Gpr::And(children) => children.iter().all(|c| active(c, knocked_out)),
        Gpr::Or(children) => children.iter().any(|c| active(c, knocked_out)),
    }
}

impl FbcModel {
    /// The index of a gene product, by its `fbc:id` or by its `fbc:label`.
    ///
    /// Both resolve because the two differ in practice - `G_b0008` against `b0008` - and
    /// cobrapy reports the label where the document says the identifier. A caller that passes
    /// the wrong one would otherwise knock out nothing at all and see every gene deletion come
    /// back as the wild type.
    pub fn gene_index(&self, id_or_label: &str) -> Option<usize> {
        self.gene_products
            .iter()
            .position(|g| g.id == id_or_label)
            .or_else(|| {
                self.gene_products
                    .iter()
                    .position(|g| g.label == id_or_label)
            })
    }

    /// The reactions a gene's loss disables, as indices into [`FbcModel::reactions`].
    ///
    /// A reaction with no association is never among them. A gene the model does not declare
    /// disables nothing.
    pub fn knockouts(&self, gene: &str) -> Vec<usize> {
        let Some(i) = self.gene_index(gene) else {
            return Vec::new();
        };
        let id = &self.gene_products[i].id;
        self.associations
            .iter()
            .enumerate()
            .filter_map(|(r, a)| match a {
                Some(gpr) if !active(gpr, id) => Some(r),
                _ => None,
            })
            .collect()
    }
}
