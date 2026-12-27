use super::{ConnectionError, EdgeId, Graph, NodeId, PortDirection, PortId};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// An inconsistent graph model or persisted graph.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum GraphValidationError {
    /// A node's stored identifier does not match its map key.
    NodeIdMismatch(NodeId),
    /// An edge's stored identifier does not match its map key.
    EdgeIdMismatch(EdgeId),
    /// A port identifier occurs more than once in the graph.
    DuplicatePort(PortId),
    /// A node has non-finite coordinates, invalid dimensions, or overflowing bounds.
    InvalidGeometry(NodeId),
    /// An edge has invalid endpoints or directions.
    InvalidEdge(EdgeId, ConnectionError),
    /// An identifier counter could collide with an existing identifier or is exhausted.
    InvalidCounter(&'static str),
}

impl fmt::Display for GraphValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NodeIdMismatch(id) => write!(f, "node {} has an inconsistent identifier", id.0),
            Self::EdgeIdMismatch(id) => write!(f, "edge {} has an inconsistent identifier", id.0),
            Self::DuplicatePort(id) => write!(f, "duplicate port identifier {}", id.0),
            Self::InvalidGeometry(id) => write!(f, "node {} has invalid geometry", id.0),
            Self::InvalidEdge(id, error) => write!(f, "edge {}: {error}", id.0),
            Self::InvalidCounter(kind) => write!(f, "invalid next {kind} identifier"),
        }
    }
}

impl std::error::Error for GraphValidationError {}

/// Why a graph cannot be ordered topologically.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum GraphOrderError {
    /// The graph failed structural validation.
    InvalidGraph(GraphValidationError),
    /// At least one directed cycle exists.
    Cycle,
}

impl fmt::Display for GraphOrderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGraph(error) => write!(f, "invalid graph: {error}"),
            Self::Cycle => f.write_str("graph contains a directed cycle"),
        }
    }
}

impl std::error::Error for GraphOrderError {}

impl Graph {
    /// Checks graph identifiers, finite positive geometry, and edge endpoints.
    ///
    /// Cycles, parallel edges and different application-defined port kinds are
    /// allowed. This is structural validation, not an application policy.
    ///
    /// # Errors
    ///
    /// Returns the first structural error found in stable identifier order.
    pub fn validate(&self) -> Result<(), GraphValidationError> {
        let mut seen_ports = BTreeSet::new();
        for (&key, node) in &self.nodes {
            if key != node.id {
                return Err(GraphValidationError::NodeIdMismatch(key));
            }
            let bounds = node.bounds();
            if !node.position.x.is_finite()
                || !node.position.y.is_finite()
                || !node.size.width.is_finite()
                || !node.size.height.is_finite()
                || node.size.width <= 0.0
                || node.size.height <= 0.0
                || !bounds.max.x.is_finite()
                || !bounds.max.y.is_finite()
            {
                return Err(GraphValidationError::InvalidGeometry(key));
            }
            for port in &node.ports {
                if !seen_ports.insert(port.id) {
                    return Err(GraphValidationError::DuplicatePort(port.id));
                }
            }
        }
        for (&key, edge) in &self.edges {
            if key != edge.id {
                return Err(GraphValidationError::EdgeIdMismatch(key));
            }
            let from = self
                .find_port(edge.from)
                .ok_or(GraphValidationError::InvalidEdge(
                    key,
                    ConnectionError::MissingPort(edge.from),
                ))?;
            let to = self
                .find_port(edge.to)
                .ok_or(GraphValidationError::InvalidEdge(
                    key,
                    ConnectionError::MissingPort(edge.to),
                ))?;
            if edge.from.node == edge.to.node {
                return Err(GraphValidationError::InvalidEdge(
                    key,
                    ConnectionError::SelfConnection,
                ));
            }
            if from.direction != PortDirection::Output || to.direction != PortDirection::Input {
                return Err(GraphValidationError::InvalidEdge(
                    key,
                    ConnectionError::WrongDirection,
                ));
            }
        }
        for (kind, next, maximum) in [
            (
                "node",
                self.next_node,
                self.nodes.keys().next_back().map(|id| id.0),
            ),
            ("port", self.next_port, seen_ports.last().map(|id| id.0)),
            (
                "edge",
                self.next_edge,
                self.edges.keys().next_back().map(|id| id.0),
            ),
        ] {
            if next == u64::MAX || maximum.is_some_and(|id| next <= id) {
                return Err(GraphValidationError::InvalidCounter(kind));
            }
        }
        Ok(())
    }

    /// Returns a deterministic topological ordering of the graph's nodes.
    ///
    /// Dependencies precede consumers. When several nodes are ready, the
    /// smallest node identifier wins. Disconnected nodes are included.
    /// This method does not execute nodes or modify the graph.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid graph or a directed cycle. Cyclic
    /// graphs remain supported by the editor, for example in state machines.
    pub fn topological_order(&self) -> Result<Vec<NodeId>, GraphOrderError> {
        self.validate().map_err(GraphOrderError::InvalidGraph)?;
        let mut incoming: BTreeMap<NodeId, usize> = self.nodes.keys().map(|&id| (id, 0)).collect();
        let mut outgoing: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
        for edge in self.edges.values() {
            *incoming.entry(edge.to.node).or_default() += 1;
            outgoing
                .entry(edge.from.node)
                .or_default()
                .push(edge.to.node);
        }
        let mut ready: BTreeSet<NodeId> = incoming
            .iter()
            .filter_map(|(&id, &count)| (count == 0).then_some(id))
            .collect();
        let mut order = Vec::with_capacity(incoming.len());
        while let Some(id) = ready.pop_first() {
            order.push(id);
            if let Some(targets) = outgoing.get(&id) {
                for target in targets {
                    let count = incoming.get_mut(target).expect("validated edge endpoint");
                    *count -= 1;
                    if *count == 0 {
                        ready.insert(*target);
                    }
                }
            }
        }
        if order.len() == incoming.len() {
            Ok(order)
        } else {
            Err(GraphOrderError::Cycle)
        }
    }
}
