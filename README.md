# egui-flow-editor

`egui-flow-editor` is a node-based editor widget for [egui](https://github.com/emilk/egui). Its graph model is independent of egui, so the same nodes and edges can be validated, persisted, tested, and rendered in different front ends.

Use it for workflow builders, audio routing, state machines, visual programming tools, and AI pipelines. It is a UI component rather than a workflow runtime, layout solver, or access-control system; applications still own execution, persistence policy, and authorization.

## Installation

```toml
[dependencies]
egui-flow-editor = "0.1"
```

The default `persistence` feature adds JSON graph persistence through `serde_json`. Disable default features when an application supplies its own persistence format.

## 30-second example

```rust
use egui_flow_editor::{EdgeStyle, FlowEditor, Graph, Node, Point, PortRef};

let mut graph = Graph::new();
let source = graph.add_node(Node::new("Source", Point::new(20.0, 20.0)).output("value", "number"));
let sink = graph.add_node(Node::new("Sink", Point::new(280.0, 20.0)).input("value", "number"));
let from = PortRef { node: source, port: graph.node(source).unwrap().ports[0].id };
let to = PortRef { node: sink, port: graph.node(sink).unwrap().ports[0].id };
graph.connect(from, to, EdgeStyle::Bezier)?;

let mut editor = FlowEditor::new();
*editor.editor.graph_mut() = graph;
// In an egui panel: editor.show(ui);
# Ok::<(), egui_flow_editor::ConnectionError>(())
```

The complete runnable model examples are in `examples/`; an application normally calls `editor.show(ui)` from its egui panel.

## Features

The model provides typed input/output ports, connection validation hooks, three edge styles, stable IDs, node metadata, JSON persistence, selection, multi-selection, box selection APIs, node resizing and collapsing, connection-preserving copy/paste, atomic keyboard deletion, undo/redo, grid snapping, viewport transforms, fit-to-view, minimap rendering, context-click reporting, and custom node/port painting hooks. The benchmark covers constructing a 1,000-node graph.

## Tutorial: custom nodes and persistence

Create a node with `Node::new`, add ports with `.input` and `.output`, and place application metadata in `node.metadata`. Keep runtime state outside the graph model. After editing, persist with `Graph::to_json()` and restore with `Graph::from_json()`:

```rust
# #[cfg(feature = "persistence")]
fn save_and_restore(graph: &egui_flow_editor::Graph) -> Result<egui_flow_editor::Graph, Box<dyn std::error::Error>> {
    let json = graph.to_json()?;
    Ok(egui_flow_editor::Graph::from_json(&json)?)
}
```

Implement `ConnectionValidator` when port `kind` strings need application-specific compatibility rules. Implement `NodeRenderer` or `PortRenderer` when the default painter does not match the application’s visual language.

## Validating and ordering graphs (0.1.1)

Use `Graph::validate()` after editing graph data directly, or after loading a graph
through a custom persistence format. Invalid geometry, inconsistent IDs,
duplicate port IDs, dangling edges and invalid identifier counters are reported.

For workflow applications, `Graph::topological_order()` returns all nodes in a
deterministic dependency order, including disconnected nodes. A cycle returns
`GraphOrderError::Cycle`. Cycles remain valid for editors such as state machines.

```rust
use egui_flow_editor::{Graph, Node, Point};

let mut graph = Graph::new();
let first = graph.add_node(Node::new("First", Point::default()));
assert!(graph.validate().is_ok());
assert_eq!(graph.topological_order().unwrap(), vec![first]);
```

Selected nodes copied and pasted together retain connections between them, with
new node, port and edge IDs. Connections to unselected nodes are omitted.
Paste and deletion are each one undoable action.

## Compatibility and security

The MSRV is Rust 1.88 and the crate targets platforms supported by egui. Graph JSON is application data. `Graph::from_json()` and `Graph::to_json()` now check structural validity. For untrusted input, use `Graph::from_json_with_limit(json, max_bytes)` and choose an application-appropriate byte limit; enforce that limit while reading the file too. Custom Serde deserialization should be followed by `Graph::validate()`. Application-specific port typing and metadata validation remain the host's responsibility; do not treat node metadata as executable code. The library uses no unsafe Rust and does not perform I/O, networking, or code execution.

For large graphs, keep expensive application work outside `show`, use stable metadata rather than cloning external resources into nodes, and benchmark the graph shape that matters to your product. The included stress example is a construction smoke test, not a claim about a particular frame rate.

## Alternatives and stability

Use egui’s low-level painter APIs for a one-off diagram, a specialized graph library for automatic layout, or a full workflow engine when execution and scheduling are the primary problem. `egui-flow-editor` follows semantic versioning; the 0.1 API may receive additive changes and will document breaking changes before 1.0.

See [architecture](docs/architecture.md), [design decisions](docs/design-decisions.md), [security](docs/security.md), and [performance](docs/performance.md). The project is dual-licensed under MIT or Apache-2.0.
