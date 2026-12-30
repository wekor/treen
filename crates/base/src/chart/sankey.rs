/// A node placed in a column of a flow diagram.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SankeyNode {
    /// The column, counted from the sources.
    pub column: usize,
    /// The distance from the top of the diagram.
    pub top: f32,
    /// The height, proportional to [`Self::value`].
    pub height: f32,
    /// The larger of what flows in and what flows out, saturated at `f64::MAX`.
    pub value: f64,
}

/// A band between two nodes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SankeyLink {
    /// The position of this link in the input.
    pub index: usize,
    /// The node the band leaves.
    pub source: usize,
    /// The node the band enters.
    pub target: usize,
    /// The amount that flows.
    pub value: f64,
    /// The thickness of the band.
    pub width: f32,
    /// The center of the band where it leaves the source.
    pub source_y: f32,
    /// The center of the band where it enters the target.
    pub target_y: f32,
}

/// Nodes and links laid out by [`SankeyGraph::layout`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sankey {
    /// The number of columns.
    pub columns: usize,
    /// One entry per input node.
    pub nodes: Vec<SankeyNode>,
    /// The links that are drawn, in drawing order.
    pub links: Vec<SankeyLink>,
}

/// How nodes with more than one possible column are placed.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum SankeyAlign {
    /// Use the earliest column allowed by all predecessors.
    Left,
    /// Use the latest column allowed by all successors.
    Right,
    /// Center nodes between the earliest and latest legal columns.
    Center,
    /// Move terminal nodes to the last column.
    #[default]
    Justify,
}
/// Scale for link widths. Reported values always use the original amounts.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum SankeyValueScale {
    /// Width proportional to the amount.
    #[default]
    Linear,
    /// Compress a wide dynamic range with a square root.
    Sqrt,
}

/// Reusable layout settings for a Sankey graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SankeyOptions {
    /// Horizontal node alignment.
    pub align: SankeyAlign,
    /// Number of relaxation passes, capped at 64. Zero preserves input order.
    pub iterations: usize,
    /// Transformation applied to geometric weights.
    pub scale: SankeyValueScale,
}
impl Default for SankeyOptions {
    fn default() -> Self {
        Self {
            align: SankeyAlign::Justify,
            iterations: 6,
            scale: SankeyValueScale::Linear,
        }
    }
}

#[derive(Default)]
struct Junction {
    incoming: Vec<usize>,
    outgoing: Vec<usize>,
    column: usize,
}

struct Edge {
    index: usize,
    source: usize,
    target: usize,
    value: f64,
    // Use relative weights for geometry, even when the raw total would overflow.
    weight: f64,
}

/// Validated links and their adjacency lists, independent of the drawing area.
/// The same graph supplies the tooltip rows and any number of layouts.
#[derive(Default)]
pub struct SankeyGraph {
    nodes: Vec<Junction>,
    edges: Vec<Edge>,
    columns: usize,
    iterations: usize,
}

impl SankeyGraph {
    /// Keep positive finite links between distinct nodes, skipping cycle closers in input order.
    pub fn new(node_count: usize, links: &[(usize, usize, f64)]) -> Self {
        Self::with_options(node_count, links, SankeyOptions::default())
    }

    /// Prepare a graph once and reuse its topology across size changes.
    pub fn with_options(node_count: usize, links: &[(usize, usize, f64)], options: SankeyOptions) -> Self {
        let mut edges = Vec::with_capacity(links.len());
        for (index, &(source, target, value)) in links.iter().enumerate() {
            if source < node_count && target < node_count && source != target && value.is_finite() && value > 0. {
                edges.push(Edge {
                    index,
                    source,
                    target,
                    value,
                    weight: 0.,
                });
            }
        }
        let mut nodes: Vec<Junction> = (0..node_count).map(|_| Junction::default()).collect();
        // Most diagrams are already acyclic. Only a failed topological sort needs
        // to check individual edges against the prefix accepted so far.
        if !rank(&mut nodes, &edges) {
            remove_cycles(&mut edges, node_count);
            for node in &mut nodes {
                node.incoming.clear();
                node.outgoing.clear();
                node.column = 0;
            }
            let acyclic = rank(&mut nodes, &edges);
            debug_assert!(acyclic);
        }
        let columns = nodes.iter().map(|n| n.column).max().map_or(0, |last| last + 1);
        match options.align {
            SankeyAlign::Left => {}
            SankeyAlign::Justify => {
                for node in &mut nodes {
                    if node.outgoing.is_empty() && !node.incoming.is_empty() {
                        node.column = columns - 1;
                    }
                }
            }
            SankeyAlign::Right | SankeyAlign::Center => {
                let mut pending: Vec<_> = nodes.iter().map(|n| n.outgoing.len()).collect();
                let mut latest = vec![columns.saturating_sub(1); node_count];
                let mut ready: Vec<_> = (0..node_count).filter(|&i| pending[i] == 0).collect();
                while let Some(i) = ready.pop() {
                    for &edge in &nodes[i].incoming {
                        let source = edges[edge].source;
                        latest[source] = latest[source].min(latest[i] - 1);
                        pending[source] -= 1;
                        if pending[source] == 0 {
                            ready.push(source);
                        }
                    }
                    nodes[i].column = if options.align == SankeyAlign::Right {
                        latest[i]
                    } else {
                        nodes[i].column.midpoint(latest[i])
                    };
                }
            }
        }
        let largest = edges.iter().map(|e| e.value).fold(0., f64::max);
        for edge in &mut edges {
            edge.weight = match options.scale {
                SankeyValueScale::Linear => edge.value / largest,
                SankeyValueScale::Sqrt => edge.value.sqrt() / largest.sqrt(),
            };
        }
        Self {
            nodes,
            edges,
            columns,
            iterations: options.iterations.min(64),
        }
    }

    /// Sources and amounts entering a node, in input order.
    pub fn incoming(&self, node: usize) -> impl Iterator<Item = (usize, f64)> {
        self.nodes.get(node).into_iter().flat_map(|n| &n.incoming).map(|&i| {
            let e = &self.edges[i];
            (e.source, e.value)
        })
    }

    /// Targets and amounts leaving a node, in input order.
    pub fn outgoing(&self, node: usize) -> impl Iterator<Item = (usize, f64)> {
        self.nodes.get(node).into_iter().flat_map(|n| &n.outgoing).map(|&i| {
            let e = &self.edges[i];
            (e.target, e.value)
        })
    }

    /// Place the nodes and bands in a diagram `height` tall with `gap` between nodes in a column.
    pub fn layout(&self, height: f32, gap: f32) -> Sankey {
        let height = if height.is_finite() { height.max(0.) } else { 0. };
        let mut members = vec![Vec::new(); self.columns];
        let mut nodes = Vec::with_capacity(self.nodes.len());
        let mut weights = Vec::with_capacity(self.nodes.len());
        let total = |ids: &[usize]| {
            ids.iter().fold((0., 0.), |(value, weight), &i| {
                let edge = &self.edges[i];
                (value + edge.value, weight + edge.weight)
            })
        };
        for (index, node) in self.nodes.iter().enumerate() {
            members[node.column].push(index);
            let (incoming, in_weight) = total(&node.incoming);
            let (outgoing, out_weight) = total(&node.outgoing);
            nodes.push(SankeyNode {
                column: node.column,
                top: 0.,
                height: 0.,
                value: incoming.max(outgoing).min(f64::MAX),
            });
            weights.push(in_weight.max(out_weight));
        }

        // Keep at least half of the height for the nodes themselves.
        let crowded = members.iter().map(Vec::len).max().unwrap_or(0);
        let gap = gap.max(0.).min(height * 0.5 / crowded.saturating_sub(1).max(1) as f32);
        let scale = members
            .iter()
            .filter_map(|group| {
                let sum: f64 = group.iter().map(|&i| weights[i]).sum();
                let room = height - gap * group.len().saturating_sub(1) as f32;
                (sum > 0.).then(|| f64::from(room) / sum)
            })
            .fold(f64::INFINITY, f64::min);
        let scale = if scale.is_finite() { scale } else { 0. };
        for (node, weight) in nodes.iter_mut().zip(weights) {
            node.height = (weight * scale) as f32;
        }
        for group in &members {
            let total =
                group.iter().map(|&i| nodes[i].height).sum::<f32>() + gap * group.len().saturating_sub(1) as f32;
            let mut top = (height - total) / 2.;
            for &i in group {
                nodes[i].top = top;
                top += nodes[i].height + gap;
            }
        }

        for round in 0..self.iterations {
            let pull = 0.99f32.powi(round as i32 + 1);
            for group in &mut members {
                self.relax(&mut nodes, group, true, pull);
                separate(&mut nodes, group, height, gap);
            }
            for group in members.iter_mut().rev() {
                self.relax(&mut nodes, group, false, pull);
                separate(&mut nodes, group, height, gap);
            }
        }

        let mut links: Vec<_> = self
            .edges
            .iter()
            .map(|e| SankeyLink {
                index: e.index,
                source: e.source,
                target: e.target,
                value: e.value,
                width: (e.weight * scale) as f32,
                source_y: 0.,
                target_y: 0.,
            })
            .collect();
        // Sort a scratch list, leaving tooltip rows in input order.
        let mut bands = Vec::new();
        for (i, node) in self.nodes.iter().enumerate() {
            for (leaving, ids) in [(true, &node.outgoing), (false, &node.incoming)] {
                bands.clear();
                bands.extend_from_slice(ids);
                let far = |index: usize| {
                    let edge = &self.edges[index];
                    nodes[if leaving { edge.target } else { edge.source }].top
                };
                bands.sort_unstable_by(|&a, &b| far(a).total_cmp(&far(b)).then(a.cmp(&b)));
                let mut offset = nodes[i].top;
                for &index in &bands {
                    let link = &mut links[index];
                    let middle = offset + link.width / 2.;
                    offset += link.width;
                    if leaving {
                        link.source_y = middle;
                    } else {
                        link.target_y = middle;
                    }
                }
            }
        }
        Sankey {
            columns: self.columns,
            nodes,
            links,
        }
    }

    fn relax(&self, nodes: &mut [SankeyNode], group: &[usize], forward: bool, pull: f32) {
        let center = |node: &SankeyNode| node.top + node.height / 2.;
        for &i in group {
            let node = &self.nodes[i];
            let adjacent = if forward { &node.incoming } else { &node.outgoing };
            let (mut weighted, mut weight) = (0., 0.);
            for &index in adjacent {
                let edge = &self.edges[index];
                let other = if forward { edge.source } else { edge.target };
                weighted += f64::from(center(&nodes[other])) * edge.weight;
                weight += edge.weight;
            }
            if weight > 0. {
                let wanted = (weighted / weight) as f32;
                nodes[i].top += (wanted - center(&nodes[i])) * pull;
            }
        }
    }
}

/// Assign longest-path columns as each node's last predecessor becomes known.
fn rank(nodes: &mut [Junction], edges: &[Edge]) -> bool {
    for (i, edge) in edges.iter().enumerate() {
        nodes[edge.source].outgoing.push(i);
        nodes[edge.target].incoming.push(i);
    }
    let mut pending: Vec<_> = nodes.iter().map(|n| n.incoming.len()).collect();
    let mut ready: Vec<_> = (0..nodes.len()).filter(|&i| pending[i] == 0).collect();
    let mut columns = vec![0; nodes.len()];
    let mut visited = 0;
    while let Some(i) = ready.pop() {
        visited += 1;
        nodes[i].column = columns[i];
        for &index in &nodes[i].outgoing {
            let target = edges[index].target;
            columns[target] = columns[target].max(columns[i] + 1);
            pending[target] -= 1;
            if pending[target] == 0 {
                ready.push(target);
            }
        }
    }
    visited == nodes.len()
}

fn remove_cycles(edges: &mut Vec<Edge>, count: usize) {
    let mut outgoing: Vec<Vec<usize>> = vec![Vec::new(); count];
    let mut seen = vec![None; count];
    let mut pending = Vec::new();
    edges.retain(|edge| {
        pending.clear();
        pending.push(edge.target);
        while let Some(node) = pending.pop() {
            if node == edge.source {
                return false;
            }
            if seen[node] != Some(edge.index) {
                seen[node] = Some(edge.index);
                pending.extend_from_slice(&outgoing[node]);
            }
        }
        outgoing[edge.source].push(edge.target);
        true
    });
}

/// Push overlapping nodes of one column apart and keep them inside the diagram.
fn separate(nodes: &mut [SankeyNode], column: &mut [usize], height: f32, gap: f32) {
    column.sort_by(|&a, &b| nodes[a].top.total_cmp(&nodes[b].top).then(a.cmp(&b)));
    let mut next = 0f32;
    for &node in column.iter() {
        nodes[node].top = nodes[node].top.max(next);
        next = nodes[node].top + nodes[node].height + gap;
    }
    let mut limit = height;
    for &node in column.iter().rev() {
        nodes[node].top = nodes[node].top.min(limit - nodes[node].height);
        limit = nodes[node].top - gap;
    }
}
