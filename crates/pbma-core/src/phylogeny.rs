//! Phylogenetic tree tracking live and extinct lineages, distribution-aware
//! trait distances, Neighbor-Joining & UPGMA reconstruction, tree-comparison
//! metrics, compatibility regimes, and bifurcating Newick export.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use serde::{Deserialize, Serialize};

use crate::model::{
    CoreTrait, CustomTraitId, NeutralDrift, SpeciesId, TraitKey, TraitSchema, TraitVector,
};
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

/// Branch length units used when exporting [`PhylogeneticTree`] to Newick format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum BranchLengthMode {
    /// Elapsed simulation ticks along each internode and terminal branch.
    #[default]
    ChronogramTicks,
    /// Accumulated phenotypic trait path length along each lineage.
    PhenotypicPath,
    /// Neutral genetic drift distance from parent origin.
    NeutralDrift,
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
    /// Live biomass-weighted global trait mean (frozen at extinction when extinct).
    pub current_traits: TraitVector,
    /// Live global standing trait variance via the law of total variance.
    pub current_variance: TraitVector,
    /// Live biomass-weighted neutral genetic loci.
    pub current_neutral: NeutralDrift,
    /// Most recent total global biomass of this lineage.
    pub current_biomass: f64,
    /// Cumulative phenotypic trait distance traversed since origin.
    pub cumulative_phenotypic_path: f64,
    /// Initial trait divergence from parent at the speciation split.
    pub split_divergence: f64,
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
        let custom_len = centroid_traits.custom.len();
        let idx = self.nodes.len();
        self.nodes.push(LineageNode {
            id,
            name,
            parent: None,
            children: Vec::new(),
            spawn_tick,
            extinct_tick: None,
            cause: SpeciationCause::RootSeed,
            current_traits: centroid_traits.clone(),
            current_variance: TraitVector::default_standing_variance(custom_len),
            current_neutral: centroid_neutral,
            current_biomass: 0.0,
            cumulative_phenotypic_path: 0.0,
            split_divergence: 0.0,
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
        let custom_len = centroid_traits.custom.len();
        let idx = self.nodes.len();
        self.nodes.push(LineageNode {
            id,
            name,
            parent: Some(parent),
            children: Vec::new(),
            spawn_tick,
            extinct_tick: None,
            cause,
            current_traits: centroid_traits.clone(),
            current_variance: TraitVector::default_standing_variance(custom_len),
            current_neutral: centroid_neutral,
            current_biomass: 0.0,
            cumulative_phenotypic_path: 0.0,
            split_divergence: 0.0,
            centroid_traits,
            centroid_neutral,
        });
        self.index_by_raw.insert(id.raw, idx);
        self.nodes[parent_idx].children.push(id);
        Ok(())
    }

    /// Sets the initial split divergence recorded on a newly branched lineage.
    pub fn set_split_divergence(&mut self, id: SpeciesId, divergence: f64) {
        if let Some(&idx) = self.index_by_raw.get(&id.raw) {
            self.nodes[idx].split_divergence = divergence.max(0.0);
        }
    }

    /// Updates live global distribution statistics for lineage `id` and accumulates
    /// its phenotypic path length.
    pub fn update_live_state(
        &mut self,
        id: SpeciesId,
        mean_traits: &TraitVector,
        variance: &TraitVector,
        neutral: NeutralDrift,
        biomass: f64,
        schema: &TraitSchema,
    ) {
        if let Some(&idx) = self.index_by_raw.get(&id.raw) {
            let node = &mut self.nodes[idx];
            if node.current_biomass > 0.0 {
                let step = node.current_traits.weighted_distance(mean_traits, schema);
                node.cumulative_phenotypic_path += step;
            }
            node.current_traits.copy_from(mean_traits);
            node.current_variance.copy_from(variance);
            node.current_neutral = neutral;
            node.current_biomass = biomass.max(0.0);
        }
    }

    /// Marks `id` as extinct at `tick` (preserving its historical record).
    pub fn mark_extinct(&mut self, id: SpeciesId, tick: u64) {
        if let Some(&idx) = self.index_by_raw.get(&id.raw)
            && self.nodes[idx].extinct_tick.is_none()
        {
            self.nodes[idx].extinct_tick = Some(tick);
            self.nodes[idx].current_biomass = 0.0;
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

    fn depth_of(&self, mut id: SpeciesId) -> Option<usize> {
        let mut depth = 0usize;
        while let Some(node) = self.get(id) {
            match node.parent {
                Some(p) => {
                    depth += 1;
                    id = p;
                }
                None => return Some(depth),
            }
        }
        None
    }

    /// Finds the most recent common ancestor (MRCA) of `a` and `b` in $O(\mathrm{depth})$
    /// time with zero heap allocation, if both belong to the same connected clade.
    #[must_use]
    pub fn common_ancestor(&self, a: SpeciesId, b: SpeciesId) -> Option<SpeciesId> {
        if a == b {
            return self.get(a).map(|_| a);
        }
        let mut da = self.depth_of(a)?;
        let mut db = self.depth_of(b)?;
        let mut cur_a = a;
        let mut cur_b = b;

        while da > db {
            cur_a = self.get(cur_a)?.parent?;
            da -= 1;
        }
        while db > da {
            cur_b = self.get(cur_b)?.parent?;
            db -= 1;
        }
        while cur_a != cur_b {
            cur_a = self.get(cur_a)?.parent?;
            cur_b = self.get(cur_b)?.parent?;
        }
        Some(cur_a)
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
    /// current centroids.
    #[must_use]
    pub fn trait_distance(&self, a: SpeciesId, b: SpeciesId, schema: &TraitSchema) -> Option<f64> {
        let na = self.get(a)?;
        let nb = self.get(b)?;
        let functional = na
            .current_traits
            .weighted_distance(&nb.current_traits, schema);
        let neutral = na.current_neutral.distance(&nb.current_neutral);
        Some(functional + 0.5 * neutral)
    }

    /// Classifies compatibility between `a` and `b` using genetic/trait divergence
    /// and a sublinearly saturating patristic distance penalty.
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
            .map_or(0.5, |p| 0.001 * p / (1.0 + p / 1000.0));
        let total = trait_dist + patristic_bonus;
        if total <= hybrid_threshold {
            CompatibilityRegime::Hybridizable
        } else if total <= hgt_threshold {
            CompatibilityRegime::HorizontalGeneTransfer
        } else {
            CompatibilityRegime::Isolated
        }
    }

    /// Builds a pairwise [`DistanceMatrix`] across either live lineages only
    /// (`live_only = true`) or all recorded lineages (`live_only = false`).
    #[must_use]
    pub fn distance_matrix(
        &self,
        schema: &TraitSchema,
        metric: DistanceMetric,
        live_only: bool,
    ) -> DistanceMatrix {
        let selected: Vec<&LineageNode> = self
            .nodes
            .iter()
            .filter(|n| !live_only || n.extinct_tick.is_none())
            .collect();
        let n = selected.len();
        let labels: Vec<String> = selected.iter().map(|node| node.name.clone()).collect();
        let species_ids: Vec<Option<SpeciesId>> =
            selected.iter().map(|node| Some(node.id)).collect();
        let mut values = vec![0.0_f64; n * n];
        for i in 0..n {
            for j in (i + 1)..n {
                let d = distribution_distance(
                    &selected[i].current_traits,
                    &selected[i].current_variance,
                    &selected[j].current_traits,
                    &selected[j].current_variance,
                    schema,
                    metric,
                );
                values[i * n + j] = d;
                values[j * n + i] = d;
            }
        }
        DistanceMatrix {
            labels,
            species_ids,
            values,
        }
    }

    /// Exports the genealogical tree as strictly bifurcating Newick strings (one
    /// semicolon-terminated tree per root seed) using `mode` branch lengths.
    #[must_use]
    pub fn to_newick(&self, current_tick: u64, mode: BranchLengthMode) -> String {
        let mut out = String::new();
        for node in &self.nodes {
            if node.parent.is_none() {
                let (subtree, stem_len) = self.build_bifurcating_newick(node, current_tick, mode);
                out.push_str(&subtree);
                if stem_len > 0.0 {
                    out.push(':');
                    write_branch_len(stem_len, mode, &mut out);
                }
                out.push(';');
            }
        }
        out
    }

    fn lineage_branch_totals(
        &self,
        node: &LineageNode,
        current_tick: u64,
        mode: BranchLengthMode,
    ) -> (f64, f64) {
        let end_tick = node.extinct_tick.unwrap_or(current_tick).min(current_tick);
        let span_ticks = end_tick.saturating_sub(node.spawn_tick) as f64;
        match mode {
            BranchLengthMode::ChronogramTicks => (span_ticks, 0.0),
            BranchLengthMode::PhenotypicPath => {
                (node.cumulative_phenotypic_path, node.split_divergence)
            }
            BranchLengthMode::NeutralDrift => {
                let base_neutral = node
                    .parent
                    .and_then(|pid| self.get(pid))
                    .map_or(NeutralDrift::ZERO, |p| p.centroid_neutral);
                (node.current_neutral.distance(&base_neutral), 0.0)
            }
        }
    }

    fn build_bifurcating_newick(
        &self,
        node: &LineageNode,
        current_tick: u64,
        mode: BranchLengthMode,
    ) -> (String, f64) {
        let end_tick = node.extinct_tick.unwrap_or(current_tick).min(current_tick);
        let total_ticks = end_tick.saturating_sub(node.spawn_tick) as f64;
        let (total_len, stem_extra) = self.lineage_branch_totals(node, current_tick, mode);

        let mut children: Vec<&LineageNode> = node
            .children
            .iter()
            .filter_map(|cid| self.get(*cid))
            .collect();
        children.sort_by_key(|c| (c.spawn_tick, c.id.raw));

        let scale_seg = |seg_ticks: f64| -> f64 {
            if total_ticks > 0.0 {
                (seg_ticks / total_ticks) * total_len
            } else {
                0.0
            }
        };

        if children.is_empty() {
            return (node.name.clone(), total_len + stem_extra);
        }

        let last_spawn = children.last().map_or(node.spawn_tick, |c| {
            c.spawn_tick.clamp(node.spawn_tick, end_tick)
        });
        let tip_ticks = end_tick.saturating_sub(last_spawn) as f64;
        let mut tip_len = scale_seg(tip_ticks);
        if total_ticks == 0.0 {
            tip_len = total_len;
        }

        let mut acc = String::new();
        let _ = write!(acc, "{}:", node.name);
        write_branch_len(tip_len, mode, &mut acc);

        for idx in (0..children.len()).rev() {
            let child = children[idx];
            let (child_repr, child_len) = self.build_bifurcating_newick(child, current_tick, mode);
            let split_t = child.spawn_tick.clamp(node.spawn_tick, end_tick);
            let prev_t = if idx == 0 {
                node.spawn_tick
            } else {
                children[idx - 1].spawn_tick.clamp(node.spawn_tick, split_t)
            };
            let seg_ticks = split_t.saturating_sub(prev_t) as f64;
            let mut seg_len = scale_seg(seg_ticks);
            if idx == 0 {
                seg_len += stem_extra;
            }

            let mut combined = String::with_capacity(child_repr.len() + acc.len() + 24);
            combined.push('(');
            combined.push_str(&child_repr);
            combined.push(':');
            write_branch_len(child_len, mode, &mut combined);
            combined.push(',');
            combined.push_str(&acc);
            combined.push(')');

            if idx == 0 {
                return (combined, seg_len);
            }
            combined.push(':');
            write_branch_len(seg_len, mode, &mut combined);
            acc = combined;
        }

        (acc, stem_extra)
    }

    /// Converts a single-root (or multi-root joined) genealogical tree into a
    /// [`ClusterTree`] so topological metrics such as [`robinson_foulds_distance`]
    /// and [`faith_pd`] can compare exact genealogy against inferred distance trees.
    ///
    /// # Errors
    /// Returns [`Error::InvalidParams`] if no eligible taxa exist.
    pub fn to_cluster_tree(
        &self,
        current_tick: u64,
        mode: BranchLengthMode,
        live_only: bool,
    ) -> Result<ClusterTree> {
        let roots: Vec<&LineageNode> = self.nodes.iter().filter(|n| n.parent.is_none()).collect();
        if roots.is_empty() {
            return Err(Error::InvalidParams("phylogenetic tree is empty".into()));
        }

        let mut nodes: Vec<ClusterNode> = Vec::new();
        let mut root_indices: Vec<(usize, f64)> = Vec::new();
        for root in roots {
            if let Some((r_idx, r_len)) =
                self.build_cluster_subtree(root, current_tick, mode, live_only, &mut nodes)
            {
                root_indices.push((r_idx, r_len));
            }
        }

        if root_indices.is_empty() {
            return Err(Error::InvalidParams(
                "no taxa match cluster tree filter".into(),
            ));
        }

        let root_idx = if root_indices.len() == 1 {
            let idx = root_indices[0].0;
            nodes[idx].parent = None;
            idx
        } else {
            // Iteratively join multiple roots left-to-right into a bifurcating super-root.
            let mut cur = root_indices[0];
            for next in root_indices.into_iter().skip(1) {
                let new_idx = nodes.len();
                nodes[cur.0].parent = Some(new_idx);
                nodes[next.0].parent = Some(new_idx);
                nodes.push(ClusterNode {
                    index: new_idx,
                    label: None,
                    children: vec![cur, next],
                    parent: None,
                });
                cur = (new_idx, 0.0);
            }
            cur.0
        };

        let leaf_count = nodes.iter().filter(|n| n.label.is_some()).count();
        Ok(ClusterTree {
            nodes,
            root: root_idx,
            leaf_count,
        })
    }

    fn build_cluster_subtree(
        &self,
        node: &LineageNode,
        current_tick: u64,
        mode: BranchLengthMode,
        live_only: bool,
        out_nodes: &mut Vec<ClusterNode>,
    ) -> Option<(usize, f64)> {
        let end_tick = node.extinct_tick.unwrap_or(current_tick).min(current_tick);
        let total_ticks = end_tick.saturating_sub(node.spawn_tick) as f64;
        let (total_len, stem_extra) = self.lineage_branch_totals(node, current_tick, mode);

        let scale_seg = |seg_ticks: f64| -> f64 {
            if total_ticks > 0.0 {
                (seg_ticks / total_ticks) * total_len
            } else {
                0.0
            }
        };

        let mut children: Vec<&LineageNode> = node
            .children
            .iter()
            .filter_map(|cid| self.get(*cid))
            .collect();
        children.sort_by_key(|c| (c.spawn_tick, c.id.raw));

        let self_is_kept = !live_only || node.extinct_tick.is_none();

        let last_spawn = children.last().map_or(node.spawn_tick, |c| {
            c.spawn_tick.clamp(node.spawn_tick, end_tick)
        });
        let tip_ticks = end_tick.saturating_sub(last_spawn) as f64;
        let tip_len = if total_ticks == 0.0 {
            total_len
        } else {
            scale_seg(tip_ticks)
        };

        let mut current: Option<(usize, f64)> = if self_is_kept {
            let idx = out_nodes.len();
            out_nodes.push(ClusterNode {
                index: idx,
                label: Some(node.name.clone()),
                children: Vec::new(),
                parent: None,
            });
            Some((idx, tip_len))
        } else {
            None
        };

        for idx in (0..children.len()).rev() {
            let child = children[idx];
            let child_sub =
                self.build_cluster_subtree(child, current_tick, mode, live_only, out_nodes);
            let split_t = child.spawn_tick.clamp(node.spawn_tick, end_tick);
            let prev_t = if idx == 0 {
                node.spawn_tick
            } else {
                children[idx - 1].spawn_tick.clamp(node.spawn_tick, split_t)
            };
            let seg_ticks = split_t.saturating_sub(prev_t) as f64;
            let mut seg_len = scale_seg(seg_ticks);
            if idx == 0 {
                seg_len += stem_extra;
            }

            current = match (child_sub, current) {
                (Some((c_idx, c_len)), Some((r_idx, r_len))) => {
                    let parent_idx = out_nodes.len();
                    out_nodes[c_idx].parent = Some(parent_idx);
                    out_nodes[r_idx].parent = Some(parent_idx);
                    out_nodes.push(ClusterNode {
                        index: parent_idx,
                        label: None,
                        children: vec![(c_idx, c_len), (r_idx, r_len)],
                        parent: None,
                    });
                    Some((parent_idx, seg_len))
                }
                (Some((c_idx, c_len)), None) => Some((c_idx, c_len + seg_len)),
                (None, Some((r_idx, r_len))) => Some((r_idx, r_len + seg_len)),
                (None, None) => None,
            };
        }

        if children.is_empty()
            && let Some((idx, len)) = current
        {
            return Some((idx, len + stem_extra));
        }

        current
    }
}

fn write_branch_len(len: f64, mode: BranchLengthMode, out: &mut String) {
    let clamped = len.max(0.0);
    match mode {
        BranchLengthMode::ChronogramTicks => {
            if (clamped - clamped.round()).abs() < 1e-6 {
                let _ = write!(out, "{}", clamped.round() as u64);
            } else {
                let _ = write!(out, "{clamped:.4}");
            }
        }
        BranchLengthMode::PhenotypicPath | BranchLengthMode::NeutralDrift => {
            let _ = write!(out, "{clamped:.6}");
        }
    }
}

/// Pairwise distance metric comparing two continuous Gaussian trait distributions
/// $\mathcal{N}(\boldsymbol{\mu}_a, \mathrm{diag}(\boldsymbol{\sigma}_a^2))$ and
/// $\mathcal{N}(\boldsymbol{\mu}_b, \mathrm{diag}(\boldsymbol{\sigma}_b^2))$.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum DistanceMetric {
    /// Pooled-variance-normalized Euclidean distance between trait means.
    VarianceScaledEuclidean,
    /// Closed-form diagonal Gaussian Hellinger distance $D_H \in [0, 1]$ derived
    /// from the Bhattacharyya divergence.
    #[default]
    Hellinger,
    /// Closed-form diagonal Gaussian 2-Wasserstein distance combining mean and
    /// standard-deviation shifts.
    Wasserstein2,
}

/// Computes the scale-normalized distribution distance between `(mean_a, var_a)` and
/// `(mean_b, var_b)` under [`DistanceMetric`].
#[must_use]
pub fn distribution_distance(
    mean_a: &TraitVector,
    var_a: &TraitVector,
    mean_b: &TraitVector,
    var_b: &TraitVector,
    schema: &TraitSchema,
    metric: DistanceMetric,
) -> f64 {
    let mut acc = 0.0_f64;
    let mut dims = 0usize;

    let mut step_dim = |ma: f64, va: f64, mb: f64, vb: f64, scale: f64| {
        let s = scale.max(1e-6);
        let inv_s = 1.0 / s;
        let inv_s2 = inv_s * inv_s;
        let dm = (ma - mb) * inv_s;
        let va_s = (va.max(0.0) * inv_s2).max(1e-6);
        let vb_s = (vb.max(0.0) * inv_s2).max(1e-6);
        let term = match metric {
            DistanceMetric::VarianceScaledEuclidean => {
                let v_pool = 0.5 * (va_s + vb_s);
                (dm * dm) / (v_pool + 1e-6)
            }
            DistanceMetric::Hellinger => {
                let v_mean = 0.5 * (va_s + vb_s);
                let mean_part = (dm * dm) / (8.0 * v_mean);
                let var_part = 0.5 * (v_mean / (va_s * vb_s).sqrt()).ln().max(0.0);
                mean_part + var_part
            }
            DistanceMetric::Wasserstein2 => {
                let d_sd = va_s.sqrt() - vb_s.sqrt();
                dm * dm + d_sd * d_sd
            }
        };
        acc += term;
        dims += 1;
    };

    for t in CoreTrait::ALL {
        let scale = schema.get_core(t).distance_scale;
        step_dim(
            mean_a.core.get(t),
            var_a.core.get(t),
            mean_b.core.get(t),
            var_b.core.get(t),
            scale,
        );
    }

    let custom_len = schema.custom_len();
    for i in 0..custom_len {
        let key = TraitKey::Custom(CustomTraitId(i as u16));
        let scale = schema.get(key).map_or(1.0, |def| def.distance_scale);
        let ma = mean_a.custom.get(i).copied().unwrap_or(0.0);
        let mb = mean_b.custom.get(i).copied().unwrap_or(0.0);
        let va = var_a.custom.get(i).copied().unwrap_or(0.0);
        let vb = var_b.custom.get(i).copied().unwrap_or(0.0);
        step_dim(ma, va, mb, vb, scale);
    }

    let d_f64 = dims.max(1) as f64;
    match metric {
        DistanceMetric::VarianceScaledEuclidean | DistanceMetric::Wasserstein2 => {
            (acc / d_f64).sqrt()
        }
        DistanceMetric::Hellinger => (1.0 - (-(acc / d_f64)).exp()).max(0.0).sqrt(),
    }
}

/// Symmetric pairwise distance matrix over named taxa.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DistanceMatrix {
    /// Ordered taxon labels.
    pub labels: Vec<String>,
    /// Optional species ids aligned with `labels`.
    pub species_ids: Vec<Option<SpeciesId>>,
    /// Row-major `n x n` symmetric distances (`0.0` on diagonal).
    pub values: Vec<f64>,
}

impl DistanceMatrix {
    /// Builds a validated symmetric distance matrix from `labels` and row-major `values`.
    ///
    /// # Errors
    /// Returns [`Error::InvalidParams`] if `values.len() != labels.len()^2` or
    /// any entry is non-finite or negative.
    pub fn new(labels: Vec<String>, values: Vec<f64>) -> Result<Self> {
        let n = labels.len();
        if values.len() != n * n {
            return Err(Error::InvalidParams(format!(
                "distance matrix length {} does not match {}x{}",
                values.len(),
                n,
                n
            )));
        }
        if values.iter().any(|v| !v.is_finite() || *v < 0.0) {
            return Err(Error::InvalidParams(
                "distance matrix entries must be finite and >= 0".into(),
            ));
        }
        let species_ids = vec![None; n];
        Ok(Self {
            labels,
            species_ids,
            values,
        })
    }

    /// Number of taxa.
    #[must_use]
    pub fn len(&self) -> usize {
        self.labels.len()
    }

    /// True if empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.labels.is_empty()
    }

    /// Reads distance `(i, j)`.
    #[must_use]
    pub fn get(&self, i: usize, j: usize) -> f64 {
        let n = self.labels.len();
        self.values.get(i * n + j).copied().unwrap_or(0.0)
    }

    /// Sets symmetric distance `(i, j)` and `(j, i)`.
    pub fn set(&mut self, i: usize, j: usize, value: f64) {
        let n = self.labels.len();
        if i < n && j < n {
            self.values[i * n + j] = value;
            self.values[j * n + i] = value;
        }
    }
}

/// One node in a reconstructed bifurcating [`ClusterTree`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClusterNode {
    /// Index of this node in [`ClusterTree::nodes`].
    pub index: usize,
    /// Taxon label (`Some` for leaves, `None` for internal nodes).
    pub label: Option<String>,
    /// Child `(node_index, branch_length)` pairs.
    pub children: Vec<(usize, f64)>,
    /// Parent node index (`None` for root).
    pub parent: Option<usize>,
}

/// Reconstructed phylogenetic tree built from a [`DistanceMatrix`] via
/// Neighbor-Joining or UPGMA, or exported from [`PhylogeneticTree`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClusterTree {
    /// All nodes (leaves and internal nodes).
    pub nodes: Vec<ClusterNode>,
    /// Index of the root node in `nodes`.
    pub root: usize,
    /// Number of leaf taxa.
    pub leaf_count: usize,
}

impl ClusterTree {
    /// Exports this tree as a semicolon-terminated Newick string with `:.6` branch lengths.
    #[must_use]
    pub fn to_newick(&self) -> String {
        let mut out = String::new();
        self.write_newick_node(self.root, &mut out);
        out.push(';');
        out
    }

    fn write_newick_node(&self, idx: usize, out: &mut String) {
        let node = &self.nodes[idx];
        if !node.children.is_empty() {
            out.push('(');
            for (ci, &(child_idx, branch_len)) in node.children.iter().enumerate() {
                if ci > 0 {
                    out.push(',');
                }
                self.write_newick_node(child_idx, out);
                let _ = write!(out, ":{:.6}", branch_len.max(0.0));
            }
            out.push(')');
        }
        if let Some(label) = &node.label {
            out.push_str(label);
        }
    }

    /// Computes pairwise tree path (cophenetic) distances between all leaves,
    /// ordered deterministically by leaf index.
    #[must_use]
    pub fn cophenetic_distances(&self) -> DistanceMatrix {
        let leaves: Vec<usize> = self
            .nodes
            .iter()
            .filter(|n| n.label.is_some())
            .map(|n| n.index)
            .collect();
        let n = leaves.len();
        let labels: Vec<String> = leaves
            .iter()
            .map(|&idx| self.nodes[idx].label.clone().unwrap_or_default())
            .collect();
        let mut values = vec![0.0_f64; n * n];

        // Compute distance from each leaf to root along parent chain and find LCA.
        for i in 0..n {
            for j in (i + 1)..n {
                let d = self.leaf_pair_distance(leaves[i], leaves[j]);
                values[i * n + j] = d;
                values[j * n + i] = d;
            }
        }
        DistanceMatrix {
            labels,
            species_ids: vec![None; n],
            values,
        }
    }

    fn depth_of(&self, mut idx: usize) -> usize {
        let mut d = 0usize;
        while let Some(p) = self.nodes[idx].parent {
            d += 1;
            idx = p;
        }
        d
    }

    fn parent_edge_len(&self, child: usize, parent: usize) -> f64 {
        self.nodes[parent]
            .children
            .iter()
            .find(|&&(c, _)| c == child)
            .map_or(0.0, |&(_, len)| len.max(0.0))
    }

    fn leaf_pair_distance(&self, mut a: usize, mut b: usize) -> f64 {
        let mut da = self.depth_of(a);
        let mut db = self.depth_of(b);
        let mut total = 0.0;

        while da > db {
            if let Some(p) = self.nodes[a].parent {
                total += self.parent_edge_len(a, p);
                a = p;
                da -= 1;
            } else {
                break;
            }
        }
        while db > da {
            if let Some(p) = self.nodes[b].parent {
                total += self.parent_edge_len(b, p);
                b = p;
                db -= 1;
            } else {
                break;
            }
        }
        while a != b {
            let Some(pa) = self.nodes[a].parent else {
                break;
            };
            let Some(pb) = self.nodes[b].parent else {
                break;
            };
            total += self.parent_edge_len(a, pa) + self.parent_edge_len(b, pb);
            a = pa;
            b = pb;
        }
        total
    }
}

/// Reconstructs an additive phylogenetic tree using Saitou & Nei's (1987)
/// Neighbor-Joining algorithm.
///
/// # Errors
/// Returns [`Error::InvalidParams`] if `matrix` is empty or malformed.
pub fn build_neighbor_joining(matrix: &DistanceMatrix) -> Result<ClusterTree> {
    let n = matrix.len();
    if n == 0 {
        return Err(Error::InvalidParams(
            "cannot build Neighbor-Joining tree from empty distance matrix".into(),
        ));
    }
    if matrix.values.len() != n * n {
        return Err(Error::InvalidParams("non-square distance matrix".into()));
    }

    let mut nodes: Vec<ClusterNode> = matrix
        .labels
        .iter()
        .enumerate()
        .map(|(i, label)| ClusterNode {
            index: i,
            label: Some(label.clone()),
            children: Vec::new(),
            parent: None,
        })
        .collect();

    if n == 1 {
        return Ok(ClusterTree {
            nodes,
            root: 0,
            leaf_count: 1,
        });
    }

    let mut active: Vec<usize> = (0..n).collect();
    // Working distance table indexed by node index (max 2n - 1 nodes).
    let max_nodes = 2 * n;
    let mut dist = vec![0.0_f64; max_nodes * max_nodes];
    for i in 0..n {
        for j in 0..n {
            dist[i * max_nodes + j] = matrix.get(i, j);
        }
    }

    while active.len() > 2 {
        let r = active.len() as f64;
        let mut row_sums = vec![0.0_f64; active.len()];
        for (ai, &ni) in active.iter().enumerate() {
            let mut s = 0.0;
            for (aj, &nj) in active.iter().enumerate() {
                if ai != aj {
                    s += dist[ni * max_nodes + nj];
                }
            }
            row_sums[ai] = s;
        }

        let mut best_q = f64::INFINITY;
        let mut best_pair = (0usize, 1usize);
        for ai in 0..active.len() {
            for aj in (ai + 1)..active.len() {
                let d_ij = dist[active[ai] * max_nodes + active[aj]];
                let q = (r - 2.0) * d_ij - row_sums[ai] - row_sums[aj];
                if q < best_q {
                    best_q = q;
                    best_pair = (ai, aj);
                }
            }
        }

        let (ai, aj) = best_pair;
        let ni = active[ai];
        let nj = active[aj];
        let d_ij = dist[ni * max_nodes + nj];
        let delta_i = (0.5 * d_ij + (row_sums[ai] - row_sums[aj]) / (2.0 * (r - 2.0))).max(0.0);
        let delta_j = (d_ij - delta_i).max(0.0);

        let u = nodes.len();
        nodes[ni].parent = Some(u);
        nodes[nj].parent = Some(u);
        nodes.push(ClusterNode {
            index: u,
            label: None,
            children: vec![(ni, delta_i), (nj, delta_j)],
            parent: None,
        });

        for &nk in &active {
            if nk != ni && nk != nj {
                let d_uk = 0.5 * (dist[ni * max_nodes + nk] + dist[nj * max_nodes + nk] - d_ij);
                let d_uk_pos = d_uk.max(0.0);
                dist[u * max_nodes + nk] = d_uk_pos;
                dist[nk * max_nodes + u] = d_uk_pos;
            }
        }

        // Remove larger index first so smaller remains valid, then push new node u.
        active.remove(aj);
        active.remove(ai);
        active.push(u);
    }

    // Join final pair at midpoint root.
    let a = active[0];
    let b = active[1];
    let half = (0.5 * dist[a * max_nodes + b]).max(0.0);
    let root = nodes.len();
    nodes[a].parent = Some(root);
    nodes[b].parent = Some(root);
    nodes.push(ClusterNode {
        index: root,
        label: None,
        children: vec![(a, half), (b, half)],
        parent: None,
    });

    Ok(ClusterTree {
        nodes,
        root,
        leaf_count: n,
    })
}

/// Reconstructs an ultrametric phylogenetic tree using UPGMA (Unweighted Pair
/// Group Method with Arithmetic Mean).
///
/// # Errors
/// Returns [`Error::InvalidParams`] if `matrix` is empty or malformed.
pub fn build_upgma(matrix: &DistanceMatrix) -> Result<ClusterTree> {
    let n = matrix.len();
    if n == 0 {
        return Err(Error::InvalidParams(
            "cannot build UPGMA tree from empty distance matrix".into(),
        ));
    }
    if matrix.values.len() != n * n {
        return Err(Error::InvalidParams("non-square distance matrix".into()));
    }

    let mut nodes: Vec<ClusterNode> = matrix
        .labels
        .iter()
        .enumerate()
        .map(|(i, label)| ClusterNode {
            index: i,
            label: Some(label.clone()),
            children: Vec::new(),
            parent: None,
        })
        .collect();

    if n == 1 {
        return Ok(ClusterTree {
            nodes,
            root: 0,
            leaf_count: 1,
        });
    }

    let max_nodes = 2 * n;
    let mut dist = vec![0.0_f64; max_nodes * max_nodes];
    for i in 0..n {
        for j in 0..n {
            dist[i * max_nodes + j] = matrix.get(i, j);
        }
    }

    // (node_idx, cluster_size, node_height)
    let mut active: Vec<(usize, usize, f64)> = (0..n).map(|i| (i, 1, 0.0)).collect();

    while active.len() > 1 {
        let mut best_d = f64::INFINITY;
        let mut best_pair = (0usize, 1usize);
        for ai in 0..active.len() {
            for aj in (ai + 1)..active.len() {
                let d = dist[active[ai].0 * max_nodes + active[aj].0];
                if d < best_d {
                    best_d = d;
                    best_pair = (ai, aj);
                }
            }
        }

        let (ai, aj) = best_pair;
        let (ni, si, hi) = active[ai];
        let (nj, sj, hj) = active[aj];
        let new_h = 0.5 * best_d;
        let len_i = (new_h - hi).max(0.0);
        let len_j = (new_h - hj).max(0.0);

        let u = nodes.len();
        nodes[ni].parent = Some(u);
        nodes[nj].parent = Some(u);
        nodes.push(ClusterNode {
            index: u,
            label: None,
            children: vec![(ni, len_i), (nj, len_j)],
            parent: None,
        });

        let sum_s = (si + sj) as f64;
        for &(nk, _, _) in &active {
            if nk != ni && nk != nj {
                let d_uk = (si as f64 * dist[ni * max_nodes + nk]
                    + sj as f64 * dist[nj * max_nodes + nk])
                    / sum_s;
                dist[u * max_nodes + nk] = d_uk;
                dist[nk * max_nodes + u] = d_uk;
            }
        }

        active.remove(aj);
        active.remove(ai);
        active.push((u, si + sj, new_h));
    }

    let root = active[0].0;
    Ok(ClusterTree {
        nodes,
        root,
        leaf_count: n,
    })
}

/// Pearson correlation between `original` pairwise distances and the cophenetic
/// distances implied by `tree` across matching leaf labels.
#[must_use]
pub fn cophenetic_correlation(original: &DistanceMatrix, tree: &ClusterTree) -> Option<f64> {
    let coph = tree.cophenetic_distances();
    let label_to_coph: BTreeMap<&str, usize> = coph
        .labels
        .iter()
        .enumerate()
        .map(|(idx, lbl)| (lbl.as_str(), idx))
        .collect();

    let mut xs = Vec::new();
    let mut ys = Vec::new();
    let n = original.len();
    for i in 0..n {
        let Some(&ci) = label_to_coph.get(original.labels[i].as_str()) else {
            continue;
        };
        for j in (i + 1)..n {
            let Some(&cj) = label_to_coph.get(original.labels[j].as_str()) else {
                continue;
            };
            xs.push(original.get(i, j));
            ys.push(coph.get(ci, cj));
        }
    }

    if xs.len() < 2 {
        return None;
    }
    let m = xs.len() as f64;
    let mean_x = xs.iter().sum::<f64>() / m;
    let mean_y = ys.iter().sum::<f64>() / m;
    let mut cov = 0.0;
    let mut vx = 0.0;
    let mut vy = 0.0;
    for (&x, &y) in xs.iter().zip(ys.iter()) {
        let dx = x - mean_x;
        let dy = y - mean_y;
        cov += dx * dy;
        vx += dx * dx;
        vy += dy * dy;
    }
    let denom = (vx * vy).sqrt();
    if denom <= 1e-15 {
        None
    } else {
        Some((cov / denom).clamp(-1.0, 1.0))
    }
}

/// Normalized Robinson–Foulds symmetric topological distance in `[0, 1]` between
/// two [`ClusterTree`]s over their shared leaf labels.
///
/// Returns `None` if fewer than 2 shared leaf labels exist, or `Some(0.0)` when
/// fewer than 4 shared leaves exist (no non-trivial unrooted bipartitions).
#[must_use]
pub fn robinson_foulds_distance(tree_a: &ClusterTree, tree_b: &ClusterTree) -> Option<f64> {
    let labels_a: BTreeSet<&str> = tree_a
        .nodes
        .iter()
        .filter_map(|n| n.label.as_deref())
        .collect();
    let shared: Vec<&str> = tree_b
        .nodes
        .iter()
        .filter_map(|n| n.label.as_deref())
        .filter(|lbl| labels_a.contains(lbl))
        .collect();
    // Deduplicate and sort deterministically.
    let shared_set: BTreeSet<&str> = shared.into_iter().collect();
    let shared_sorted: Vec<&str> = shared_set.into_iter().collect();
    let k = shared_sorted.len();
    if k < 2 {
        return None;
    }
    if k < 4 {
        return Some(0.0);
    }
    let label_id: BTreeMap<&str, usize> = shared_sorted
        .iter()
        .enumerate()
        .map(|(i, &s)| (s, i))
        .collect();

    let splits_a = extract_nontrivial_splits(tree_a, &label_id, k);
    let splits_b = extract_nontrivial_splits(tree_b, &label_id, k);
    let total = splits_a.len() + splits_b.len();
    if total == 0 {
        return Some(0.0);
    }
    let diff_a = splits_a.difference(&splits_b).count();
    let diff_b = splits_b.difference(&splits_a).count();
    Some((diff_a + diff_b) as f64 / total as f64)
}

fn extract_nontrivial_splits(
    tree: &ClusterTree,
    label_id: &BTreeMap<&str, usize>,
    total_shared: usize,
) -> BTreeSet<Vec<usize>> {
    fn collect_leaves(
        tree: &ClusterTree,
        idx: usize,
        label_id: &BTreeMap<&str, usize>,
        total_shared: usize,
        out_splits: &mut BTreeSet<Vec<usize>>,
    ) -> Vec<usize> {
        let node = &tree.nodes[idx];
        let mut leaves = Vec::new();
        if let Some(lbl) = &node.label
            && let Some(&id) = label_id.get(lbl.as_str())
        {
            leaves.push(id);
        }
        for &(child_idx, _) in &node.children {
            let mut sub = collect_leaves(tree, child_idx, label_id, total_shared, out_splits);
            leaves.append(&mut sub);
        }
        leaves.sort_unstable();
        leaves.dedup();
        if leaves.len() >= 2 && leaves.len() <= total_shared - 2 {
            // Canonicalize unrooted split by taking the side containing taxon `0`.
            let canonical = if leaves[0] == 0 {
                leaves.clone()
            } else {
                let mut comp = Vec::with_capacity(total_shared - leaves.len());
                for id in 0..total_shared {
                    if leaves.binary_search(&id).is_err() {
                        comp.push(id);
                    }
                }
                comp
            };
            out_splits.insert(canonical);
        }
        leaves
    }

    let mut splits = BTreeSet::new();
    let _ = collect_leaves(tree, tree.root, label_id, total_shared, &mut splits);
    splits
}

/// Faith's Phylogenetic Diversity (Faith 1992): sum of branch lengths spanning
/// the subtree connecting `present_labels` to the root of `tree`.
#[must_use]
pub fn faith_pd(tree: &ClusterTree, present_labels: &[&str]) -> f64 {
    if present_labels.is_empty() || tree.nodes.is_empty() {
        return 0.0;
    }
    let present: BTreeSet<&str> = present_labels.iter().copied().collect();

    fn sum_spanning(tree: &ClusterTree, idx: usize, present: &BTreeSet<&str>) -> (bool, f64) {
        let node = &tree.nodes[idx];
        let mut has_present = node
            .label
            .as_deref()
            .is_some_and(|lbl| present.contains(lbl));
        let mut pd = 0.0;
        for &(child_idx, branch_len) in &node.children {
            let (child_has, child_pd) = sum_spanning(tree, child_idx, present);
            if child_has {
                has_present = true;
                pd += branch_len.max(0.0) + child_pd;
            }
        }
        (has_present, pd)
    }

    sum_spanning(tree, tree.root, &present).1
}

/// Mean pairwise distance (MPD) across all unordered distinct taxon pairs in `matrix`.
#[must_use]
pub fn mean_pairwise_distance(matrix: &DistanceMatrix) -> f64 {
    let n = matrix.len();
    if n < 2 {
        return 0.0;
    }
    let mut sum = 0.0;
    let mut pairs = 0usize;
    for i in 0..n {
        for j in (i + 1)..n {
            sum += matrix.get(i, j);
            pairs += 1;
        }
    }
    sum / pairs.max(1) as f64
}

/// A pair of distantly related live lineages exhibiting convergent trait similarity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConvergentPair {
    /// First species id.
    pub species_a: SpeciesId,
    /// Second species id.
    pub species_b: SpeciesId,
    /// Genealogical patristic distance in ticks.
    pub patristic_distance: f64,
    /// Current trait distribution distance under [`DistanceMetric`].
    pub trait_distance: f64,
    /// Convergence ratio (`patristic_distance / (trait_distance + 1e-6)`).
    pub convergence_ratio: f64,
}

/// Detects pairs of live lineages whose trait distribution distance is `<= max_trait_distance`
/// despite genealogical `patristic_distance >= min_patristic_distance`.
///
/// Results are sorted deterministically by `convergence_ratio` descending.
#[must_use]
pub fn detect_convergent_pairs(
    tree: &PhylogeneticTree,
    schema: &TraitSchema,
    current_tick: u64,
    metric: DistanceMetric,
    max_trait_distance: f64,
    min_patristic_distance: f64,
) -> Vec<ConvergentPair> {
    let live: Vec<&LineageNode> = tree.live_nodes().collect();
    let mut pairs = Vec::new();
    for i in 0..live.len() {
        for j in (i + 1)..live.len() {
            let a = live[i];
            let b = live[j];
            let Some(patristic) = tree.patristic_distance(a.id, b.id, current_tick) else {
                continue;
            };
            if patristic < min_patristic_distance {
                continue;
            }
            let trait_dist = distribution_distance(
                &a.current_traits,
                &a.current_variance,
                &b.current_traits,
                &b.current_variance,
                schema,
                metric,
            );
            if trait_dist <= max_trait_distance {
                let ratio = patristic / (trait_dist + 1e-6);
                pairs.push(ConvergentPair {
                    species_a: a.id,
                    species_b: b.id,
                    patristic_distance: patristic,
                    trait_distance: trait_dist,
                    convergence_ratio: ratio,
                });
            }
        }
    }
    pairs.sort_by(|x, y| {
        y.convergence_ratio
            .total_cmp(&x.convergence_ratio)
            .then_with(|| x.species_a.raw.cmp(&y.species_a.raw))
            .then_with(|| x.species_b.raw.cmp(&y.species_b.raw))
    });
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::CoreTrait;

    fn sid(raw: u64) -> SpeciesId {
        SpeciesId { raw }
    }

    #[test]
    fn mrca_patristic_and_bifurcating_newick_work_across_clades() {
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
        c1_traits.core.set(CoreTrait::PhototrophyEffort, 0.4);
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
        c2_traits.core.set(CoreTrait::ChemotrophyEffort, 0.8);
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

        let newick = tree.to_newick(100, BranchLengthMode::ChronogramTicks);
        assert!(newick.starts_with('('));
        assert!(newick.ends_with(';'));
        assert!(newick.contains("c1:40"));
        assert!(newick.contains("c2:50"));
        assert!(newick.contains("root:50"));
        assert_eq!(newick.matches('(').count(), newick.matches(')').count());
    }

    #[test]
    fn neighbor_joining_recovers_exact_four_taxon_additive_tree() {
        let labels = vec!["A".into(), "B".into(), "C".into(), "D".into()];
        // Additive tree: a=1, b=2, e=2, c=2, d=3 -> AB=3, AC=5, AD=6, BC=6, BD=7, CD=5.
        let values = vec![
            0.0, 3.0, 5.0, 6.0, //
            3.0, 0.0, 6.0, 7.0, //
            5.0, 6.0, 0.0, 5.0, //
            6.0, 7.0, 5.0, 0.0,
        ];
        let matrix = DistanceMatrix::new(labels, values).unwrap();
        let nj = build_neighbor_joining(&matrix).unwrap();
        let coph = nj.cophenetic_distances();
        for i in 0..4 {
            for j in 0..4 {
                assert!(
                    (coph.get(i, j) - matrix.get(i, j)).abs() < 1e-9,
                    "cophenetic mismatch at ({i}, {j}): {} vs {}",
                    coph.get(i, j),
                    matrix.get(i, j)
                );
            }
        }
        let r = cophenetic_correlation(&matrix, &nj).unwrap();
        assert!((r - 1.0).abs() < 1e-9);
        assert_eq!(robinson_foulds_distance(&nj, &nj), Some(0.0));

        let upgma = build_upgma(&matrix).unwrap();
        assert_eq!(robinson_foulds_distance(&nj, &upgma), Some(0.0));
        let pd_all = faith_pd(&nj, &["A", "B", "C", "D"]);
        let pd_sub = faith_pd(&nj, &["A", "B"]);
        assert!(pd_all > pd_sub);
        assert!(
            (mean_pairwise_distance(&matrix) - (3.0 + 5.0 + 6.0 + 6.0 + 7.0 + 5.0) / 6.0).abs()
                < 1e-9
        );
    }

    #[test]
    fn hellinger_and_wasserstein_satisfy_metric_basics_and_convergence_detection() {
        let schema = TraitSchema::with_defaults();
        let mut tree = PhylogeneticTree::new();
        let root_t = TraitVector::default();
        let mut branch_a = root_t.clone();
        branch_a.core.set(CoreTrait::PhototrophyEffort, 0.8);
        let mut branch_b = root_t.clone();
        branch_b.core.set(CoreTrait::ChemotrophyEffort, 0.8);
        let mut conv_b = branch_b.clone();
        conv_b.core.set(CoreTrait::PhototrophyEffort, 0.8);
        conv_b.core.set(CoreTrait::ChemotrophyEffort, 0.0);

        tree.register_root(sid(1), "r".into(), 0, root_t, NeutralDrift::ZERO)
            .unwrap();
        tree.register_branch(
            sid(2),
            "a".into(),
            sid(1),
            10,
            SpeciationCause::AllopatricDrift,
            branch_a,
            NeutralDrift::ZERO,
        )
        .unwrap();
        tree.register_branch(
            sid(3),
            "b".into(),
            sid(1),
            15,
            SpeciationCause::AllopatricDrift,
            branch_b,
            NeutralDrift::ZERO,
        )
        .unwrap();
        tree.update_live_state(
            sid(3),
            &conv_b,
            &TraitVector::default_standing_variance(0),
            NeutralDrift::ZERO,
            10.0,
            &schema,
        );

        let d_mat = tree.distance_matrix(&schema, DistanceMetric::Hellinger, true);
        assert_eq!(d_mat.len(), 3);
        assert!((d_mat.get(1, 2) - d_mat.get(2, 1)).abs() < 1e-12);
        assert!((d_mat.get(0, 0)).abs() < 1e-12);

        let w_mat = tree.distance_matrix(&schema, DistanceMetric::Wasserstein2, true);
        assert!(w_mat.get(1, 2) < w_mat.get(0, 1));

        let conv =
            detect_convergent_pairs(&tree, &schema, 200, DistanceMetric::Hellinger, 0.05, 100.0);
        assert!(!conv.is_empty());
        assert_eq!(conv[0].species_a, sid(2));
        assert_eq!(conv[0].species_b, sid(3));
    }
}
