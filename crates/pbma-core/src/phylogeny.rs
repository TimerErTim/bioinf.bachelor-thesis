//! Phylogenetic tree tracking live and extinct lineages, patristic distances,
//! reproductive/genetic compatibility regimes, and Newick export.

use std::collections::BTreeMap;
use std::fmt::Write;

use serde::{Deserialize, Serialize};

use crate::model::{NeutralDrift, SpeciesId, TraitSchema, TraitVector};
use crate::{Error, Result};

/// Mechanism that originated a lineage node in [`PhylogeneticTree`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpeciationCause {
    /// Initial seed species present at simulation start.
    RootSeed,
    /// Local deme diverged past the allopatric/phenotypic distance threshold.
    AllopatricDrift,
    /// Disruptive selection broadened standing variance past threshold.
    DisruptiveSelection,
    /// Rare structural trait jump created a distinct ecological strategy.
    TraitJump,
    /// Divergence triggered or assisted by horizontal gene transfer.
    HorizontalGeneTransfer,
}

/// Genetic and reproductive compatibility regime between two species.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CompatibilityRegime {
    /// Identical lineage (`a == b`).
    SameSpecies,
    /// Closely related enough for interbreeding/hybridization.
    Hybridizable,
    /// Diverged beyond hybridization, but capable of microbial horizontal gene transfer.
    HorizontalGeneTransfer,
    /// Genetically and reproductively isolated.
    Isolated,
}

/// Complete historical record of a single evolutionary lineage (live or extinct).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LineageNode {
    /// Slotmap key identifying this lineage.
    pub id: SpeciesId,
    /// Unique lineage name.
    pub name: String,
    /// Parent lineage (`None` for root seeds).
    pub parent: Option<SpeciesId>,
    /// Direct daughter lineages in chronological branching order.
    pub children: Vec<SpeciesId>,
    /// Tick on which this lineage appeared.
    pub spawn_tick: u64,
    /// Tick on which this lineage went extinct (`None` while alive).
    pub extinct_tick: Option<u64>,
    /// Mechanism of origin.
    pub cause: SpeciationCause,
    /// Centroid functional traits at origin.
    pub centroid_traits: TraitVector,
    /// Centroid neutral loci at origin.
    pub centroid_neutral: NeutralDrift,
}

/// Deterministic phylogenetic tree maintaining both live and extinct lineages.
///
/// Uses a `Vec<LineageNode>` plus a `BTreeMap<u64, usize>` index so all
/// traversal and iteration orders are strictly deterministic.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PhylogeneticTree {
    nodes: Vec<LineageNode>,
    index_by_raw: BTreeMap<u64, usize>,
    next_lineage_seq: u64,
}

impl PhylogeneticTree {
    /// Creates an empty phylogenetic tree.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Allocates a deterministic unique lineage sequence number for naming splits.
    pub fn next_sequence_id(&mut self) -> u64 {
        self.next_lineage_seq += 1;
        self.next_lineage_seq
    }

    /// Registers a root seed lineage at `spawn_tick`.
    ///
    /// # Errors
    /// Returns [`Error::DuplicateSpecies`] if `id` is already present in the tree.
    pub fn register_root(
        &mut self,
        id: SpeciesId,
        name: String,
        spawn_tick: u64,
        centroid_traits: TraitVector,
        centroid_neutral: NeutralDrift,
    ) -> Result<()> {
        if self.index_by_raw.contains_key(&id.raw) {
            return Err(Error::DuplicateSpecies(name));
        }
        let idx = self.nodes.len();
        self.nodes.push(LineageNode {
            id,
            name,
            parent: None,
            children: Vec::new(),
            spawn_tick,
            extinct_tick: None,
            cause: SpeciationCause::RootSeed,
            centroid_traits,
            centroid_neutral,
        });
        self.index_by_raw.insert(id.raw, idx);
        Ok(())
    }

    /// Registers a newly speciated daughter lineage branching from `parent`.
    ///
    /// # Errors
    /// Returns [`Error::UnknownSpecies`] if `parent` is not in the tree, or
    /// [`Error::DuplicateSpecies`] if `id` is already registered.
    #[allow(clippy::too_many_arguments)]
    pub fn register_branch(
        &mut self,
        id: SpeciesId,
        name: String,
        parent: SpeciesId,
        spawn_tick: u64,
        cause: SpeciationCause,
        centroid_traits: TraitVector,
        centroid_neutral: NeutralDrift,
    ) -> Result<()> {
        if self.index_by_raw.contains_key(&id.raw) {
            return Err(Error::DuplicateSpecies(name));
        }
        let parent_idx = *self
            .index_by_raw
            .get(&parent.raw)
            .ok_or(Error::UnknownSpecies(parent))?;
        let idx = self.nodes.len();
        self.nodes.push(LineageNode {
            id,
            name,
            parent: Some(parent),
            children: Vec::new(),
            spawn_tick,
            extinct_tick: None,
            cause,
            centroid_traits,
            centroid_neutral,
        });
        self.index_by_raw.insert(id.raw, idx);
        self.nodes[parent_idx].children.push(id);
        Ok(())
    }

    /// Marks `id` as extinct at `tick` (preserving its historical record).
    pub fn mark_extinct(&mut self, id: SpeciesId, tick: u64) {
        if let Some(&idx) = self.index_by_raw.get(&id.raw)
            && self.nodes[idx].extinct_tick.is_none()
        {
            self.nodes[idx].extinct_tick = Some(tick);
        }
    }

    /// Looks up a lineage node by [`SpeciesId`].
    #[must_use]
    pub fn get(&self, id: SpeciesId) -> Option<&LineageNode> {
        self.index_by_raw.get(&id.raw).map(|&idx| &self.nodes[idx])
    }

    /// True if `id` is recorded in the tree.
    #[must_use]
    pub fn contains(&self, id: SpeciesId) -> bool {
        self.index_by_raw.contains_key(&id.raw)
    }

    /// All lineage nodes (live and extinct) in canonical registration order.
    #[must_use]
    pub fn nodes(&self) -> &[LineageNode] {
        &self.nodes
    }

    /// Iterates currently living lineages.
    pub fn live_nodes(&self) -> impl Iterator<Item = &LineageNode> {
        self.nodes.iter().filter(|n| n.extinct_tick.is_none())
    }

    /// Iterates extinct historical lineages.
    pub fn extinct_nodes(&self) -> impl Iterator<Item = &LineageNode> {
        self.nodes.iter().filter(|n| n.extinct_tick.is_some())
    }

    /// Total number of recorded lineages (live + extinct).
    #[must_use]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// True if no lineages are recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Finds the most recent common ancestor (MRCA) of `a` and `b`, if both
    /// belong to the same connected clade.
    #[must_use]
    pub fn common_ancestor(&self, a: SpeciesId, b: SpeciesId) -> Option<SpeciesId> {
        if a == b {
            return self.get(a).map(|_| a);
        }
        let mut ancestors_a = Vec::new();
        let mut cur = Some(a);
        while let Some(id) = cur {
            let node = self.get(id)?;
            ancestors_a.push(id);
            cur = node.parent;
        }
        let mut cur_b = Some(b);
        while let Some(id_b) = cur_b {
            if ancestors_a.contains(&id_b) {
                return Some(id_b);
            }
            cur_b = self.get(id_b)?.parent;
        }
        None
    }

    /// Computes patristic distance (sum of independent evolutionary branch lengths
    /// in ticks since divergence) between `a` and `b` at `current_tick`.
    ///
    /// Returns `None` if `a` and `b` do not share a common ancestor.
    #[must_use]
    pub fn patristic_distance(&self, a: SpeciesId, b: SpeciesId, current_tick: u64) -> Option<f64> {
        if a == b {
            return self.get(a).map(|_| 0.0);
        }
        let mrca = self.common_ancestor(a, b)?;
        let node_a = self.get(a)?;
        let node_b = self.get(b)?;

        let end_a = node_a
            .extinct_tick
            .unwrap_or(current_tick)
            .min(current_tick);
        let end_b = node_b
            .extinct_tick
            .unwrap_or(current_tick)
            .min(current_tick);

        // Determine the divergence tick as the earliest branch spawn below MRCA.
        let child_a_tick = self.child_below(mrca, a).map(|n| n.spawn_tick);
        let child_b_tick = self.child_below(mrca, b).map(|n| n.spawn_tick);
        let split_tick = match (child_a_tick, child_b_tick) {
            (Some(ta), Some(tb)) => ta.min(tb),
            (Some(ta), None) => ta,
            (None, Some(tb)) => tb,
            (None, None) => self.get(mrca)?.spawn_tick,
        };

        let branch_a = end_a.saturating_sub(split_tick) as f64;
        let branch_b = end_b.saturating_sub(split_tick) as f64;
        Some(branch_a + branch_b)
    }

    fn child_below(&self, ancestor: SpeciesId, descendant: SpeciesId) -> Option<&LineageNode> {
        if ancestor == descendant {
            return None;
        }
        let mut cur = descendant;
        while let Some(node) = self.get(cur) {
            let parent = node.parent?;
            if parent == ancestor {
                return Some(node);
            }
            cur = parent;
        }
        None
    }

    /// Combined functional trait + neutral locus distance between two lineages'
    /// centroids.
    #[must_use]
    pub fn trait_distance(&self, a: SpeciesId, b: SpeciesId, schema: &TraitSchema) -> Option<f64> {
        let na = self.get(a)?;
        let nb = self.get(b)?;
        let functional = na
            .centroid_traits
            .weighted_distance(&nb.centroid_traits, schema);
        let neutral = na.centroid_neutral.distance(&nb.centroid_neutral);
        Some(functional + 0.5 * neutral)
    }

    /// Classifies compatibility between `a` and `b` using genetic/trait divergence
    /// and patristic distance.
    #[must_use]
    pub fn compatibility(
        &self,
        a: SpeciesId,
        b: SpeciesId,
        current_tick: u64,
        schema: &TraitSchema,
        hybrid_threshold: f64,
        hgt_threshold: f64,
    ) -> CompatibilityRegime {
        if a == b {
            return CompatibilityRegime::SameSpecies;
        }
        let trait_dist = self.trait_distance(a, b, schema).unwrap_or(f64::INFINITY);
        let patristic_bonus = self
            .patristic_distance(a, b, current_tick)
            .map_or(0.5, |p| 0.001 * p);
        let total = trait_dist + patristic_bonus;
        if total <= hybrid_threshold {
            CompatibilityRegime::Hybridizable
        } else if total <= hgt_threshold {
            CompatibilityRegime::HorizontalGeneTransfer
        } else {
            CompatibilityRegime::Isolated
        }
    }

    /// Formats the tree as Newick strings (one semicolon-terminated tree per root)
    /// using `current_tick` for active tip durations.
    #[must_use]
    pub fn to_newick(&self, current_tick: u64) -> String {
        let mut out = String::new();
        for node in &self.nodes {
            if node.parent.is_none() {
                self.write_newick_subtree(node, current_tick, &mut out);
                out.push(';');
            }
        }
        out
    }

    fn write_newick_subtree(&self, node: &LineageNode, current_tick: u64, out: &mut String) {
        if !node.children.is_empty() {
            out.push('(');
            for (idx, child_id) in node.children.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                if let Some(child) = self.get(*child_id) {
                    self.write_newick_subtree(child, current_tick, out);
                }
            }
            out.push(')');
        }
        let end_tick = node.extinct_tick.unwrap_or(current_tick).min(current_tick);
        let len = end_tick.saturating_sub(node.spawn_tick);
        let _ = write!(out, "{}:{len}", node.name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::CoreTrait;

    fn sid(raw: u64) -> SpeciesId {
        SpeciesId { raw }
    }

    #[test]
    fn mrca_patristic_and_newick_work_across_clades() {
        let schema = TraitSchema::with_defaults();
        let mut tree = PhylogeneticTree::new();
        let root_traits = TraitVector::default();
        tree.register_root(
            sid(1),
            "root".into(),
            0,
            root_traits.clone(),
            NeutralDrift::ZERO,
        )
        .unwrap();

        let mut c1_traits = root_traits.clone();
        c1_traits.core.set(CoreTrait::OxygenicPhototrophy, 0.4);
        tree.register_branch(
            sid(2),
            "c1".into(),
            sid(1),
            20,
            SpeciationCause::AllopatricDrift,
            c1_traits,
            NeutralDrift::ZERO,
        )
        .unwrap();

        let mut c2_traits = root_traits;
        c2_traits.core.set(CoreTrait::MethanogenesisEffort, 0.8);
        tree.register_branch(
            sid(3),
            "c2".into(),
            sid(1),
            50,
            SpeciationCause::DisruptiveSelection,
            c2_traits,
            NeutralDrift::ZERO,
        )
        .unwrap();

        assert_eq!(tree.common_ancestor(sid(2), sid(3)), Some(sid(1)));
        assert_eq!(tree.patristic_distance(sid(2), sid(2), 100), Some(0.0));
        assert_eq!(tree.patristic_distance(sid(2), sid(1), 100), Some(160.0));
        assert_eq!(tree.patristic_distance(sid(2), sid(3), 100), Some(160.0));

        tree.mark_extinct(sid(2), 60);
        assert_eq!(tree.live_nodes().count(), 2);
        assert_eq!(tree.extinct_nodes().count(), 1);
        assert_eq!(tree.patristic_distance(sid(2), sid(3), 100), Some(120.0));

        let regime = tree.compatibility(sid(2), sid(3), 100, &schema, 0.3, 1.5);
        assert_ne!(regime, CompatibilityRegime::SameSpecies);

        let newick = tree.to_newick(100);
        assert!(newick.starts_with('('));
        assert!(newick.ends_with(';'));
        assert!(newick.contains("c1:40"));
        assert!(newick.contains("c2:50"));
    }
}
