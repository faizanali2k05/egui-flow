use egui_flow_editor::{
    EdgeStyle, Editor, Graph, GraphOrderError, GraphValidationError, Node, NodeId, Point,
    PortDirection, PortRef, Size,
};

fn add_node(graph: &mut Graph, title: &str) -> NodeId {
    graph.add_node(
        Node::new(title, Point::default())
            .input("in", "value")
            .output("out", "value"),
    )
}

fn endpoint(graph: &Graph, node: NodeId, direction: PortDirection) -> PortRef {
    let port = graph
        .node(node)
        .unwrap()
        .ports
        .iter()
        .find(|port| port.direction == direction)
        .unwrap()
        .id;
    PortRef { node, port }
}

fn link(graph: &mut Graph, from: NodeId, to: NodeId) -> egui_flow_editor::EdgeId {
    graph
        .connect(
            endpoint(graph, from, PortDirection::Output),
            endpoint(graph, to, PortDirection::Input),
            EdgeStyle::Orthogonal,
        )
        .unwrap()
}

#[test]
fn default_graph_allocates_like_new() {
    let mut a = Graph::new();
    let mut b = Graph::default();
    assert_eq!(add_node(&mut a, "A"), add_node(&mut b, "A"));
    assert_eq!(a, b);
    assert!(a.validate().is_ok());
}

#[test]
fn validation_rejects_inconsistent_ids_geometry_and_missing_endpoints() {
    let mut graph = Graph::new();
    let a = add_node(&mut graph, "A");
    let b = add_node(&mut graph, "B");
    let edge = link(&mut graph, a, b);
    assert!(graph.validate().is_ok());

    let mut bad = graph.clone();
    bad.node_mut(a).unwrap().id = b;
    assert_eq!(bad.validate(), Err(GraphValidationError::NodeIdMismatch(a)));

    let mut bad = graph.clone();
    bad.node_mut(a).unwrap().size = Size::new(-1.0, 100.0);
    assert_eq!(
        bad.validate(),
        Err(GraphValidationError::InvalidGeometry(a))
    );

    let mut bad = graph.clone();
    bad.node_mut(a).unwrap().position.x = f32::NAN;
    assert_eq!(
        bad.validate(),
        Err(GraphValidationError::InvalidGeometry(a))
    );

    let mut bad = graph.clone();
    let duplicate = graph.node(a).unwrap().ports[0].id;
    bad.node_mut(b).unwrap().ports[0].id = duplicate;
    assert_eq!(
        bad.validate(),
        Err(GraphValidationError::DuplicatePort(duplicate))
    );

    graph.node_mut(a).unwrap().ports.clear();
    assert!(matches!(
        graph.validate(),
        Err(GraphValidationError::InvalidEdge(id, _)) if id == edge
    ));
}

#[test]
fn ordering_is_deterministic_and_supports_parallel_edges() {
    let mut graph = Graph::new();
    let sink = add_node(&mut graph, "sink");
    let left = add_node(&mut graph, "left");
    let right = add_node(&mut graph, "right");
    let source = add_node(&mut graph, "source");
    let isolated = add_node(&mut graph, "isolated");

    link(&mut graph, left, sink);
    link(&mut graph, right, sink);
    link(&mut graph, source, left);
    link(&mut graph, source, left);
    link(&mut graph, source, right);

    assert_eq!(
        graph.topological_order().unwrap(),
        vec![source, left, right, sink, isolated]
    );
    assert!(Graph::new().topological_order().unwrap().is_empty());
}

#[test]
fn cycles_are_valid_models_but_have_no_topological_order() {
    let mut graph = Graph::new();
    let a = add_node(&mut graph, "A");
    let b = add_node(&mut graph, "B");
    link(&mut graph, a, b);
    link(&mut graph, b, a);
    assert!(graph.validate().is_ok());
    assert_eq!(graph.topological_order(), Err(GraphOrderError::Cycle));

    graph.node_mut(a).unwrap().ports.clear();
    assert!(matches!(
        graph.topological_order(),
        Err(GraphOrderError::InvalidGraph(_))
    ));
}

#[test]
fn paste_remaps_internal_connections_and_is_undoable() {
    let mut editor = Editor::new();
    let a = add_node(editor.graph_mut(), "A");
    let b = add_node(editor.graph_mut(), "B");
    let outside = add_node(editor.graph_mut(), "external");
    let original = link(editor.graph_mut(), a, b);
    link(editor.graph_mut(), b, outside);
    let before = editor.graph().clone();

    editor.select_node(a, false);
    editor.select_node(b, true);
    assert_eq!(editor.copy_selected(), 2);
    let pasted = editor.paste();
    assert_eq!(pasted.len(), 2);
    assert!(pasted.iter().all(|id| ![a, b, outside].contains(id)));
    assert_eq!(editor.graph().nodes().count(), 5);
    assert_eq!(editor.graph().edges().count(), 3);
    let edge = editor.graph().edges().last().unwrap();
    assert_ne!(edge.id, original);
    assert_eq!(edge.from.node, pasted[0]);
    assert_eq!(edge.to.node, pasted[1]);
    assert_ne!(
        edge.from.port,
        endpoint(&before, a, PortDirection::Output).port
    );
    assert_eq!(edge.style, EdgeStyle::Orthogonal);
    assert!(editor.graph().validate().is_ok());

    let after = editor.graph().clone();
    assert!(editor.undo());
    assert_eq!(editor.graph(), &before);
    assert!(editor.state().selected_nodes().is_empty());
    assert!(editor.redo());
    assert_eq!(editor.graph(), &after);
}

#[test]
fn deleting_nodes_and_separately_selected_edges_is_one_undo() {
    let mut editor = Editor::new();
    let a = add_node(editor.graph_mut(), "A");
    let b = add_node(editor.graph_mut(), "B");
    let c = add_node(editor.graph_mut(), "C");
    link(editor.graph_mut(), a, b);
    let other_edge = link(editor.graph_mut(), b, c);
    let before = editor.graph().clone();

    editor.select_node(a, false);
    editor.select_edge(other_edge, true);
    editor.delete_selected();
    assert_eq!(editor.graph().nodes().count(), 2);
    assert_eq!(editor.graph().edges().count(), 0);
    assert!(editor.undo());
    assert_eq!(editor.graph(), &before);
    assert!(!editor.undo());
}

#[test]
fn empty_paste_does_not_create_history_or_clear_selection() {
    let mut editor = Editor::new();
    let node = add_node(editor.graph_mut(), "A");
    editor.select_node(node, false);
    assert!(editor.paste().is_empty());
    assert!(editor.state().selected_nodes().contains(&node));
    assert!(!editor.undo());
}

#[cfg(feature = "persistence")]
mod persistence {
    use super::*;

    #[test]
    fn valid_round_trip_obeys_byte_limit() {
        let mut graph = Graph::new();
        let a = add_node(&mut graph, "A");
        let b = add_node(&mut graph, "B");
        link(&mut graph, a, b);
        let data = graph.to_json().unwrap();
        assert_eq!(
            Graph::from_json_with_limit(&data, data.len()).unwrap(),
            graph
        );
        assert!(Graph::from_json_with_limit(&data, data.len() - 1).is_err());
    }

    #[test]
    fn corrupted_json_is_rejected_before_editing() {
        let mut graph = Graph::new();
        let a = add_node(&mut graph, "A");
        let b = add_node(&mut graph, "B");
        let edge = link(&mut graph, a, b);
        let original = serde_json::to_value(&graph).unwrap();

        let mut bad = original.clone();
        bad["next_node"] = serde_json::json!(a.0);
        assert!(Graph::from_json(&bad.to_string()).is_err());

        let mut bad = original.clone();
        bad["next_port"] = serde_json::json!(u64::MAX);
        assert!(Graph::from_json(&bad.to_string()).is_err());

        let mut bad = original.clone();
        bad["edges"][edge.0.to_string()]["to"]["node"] = serde_json::json!(999);
        assert!(Graph::from_json(&bad.to_string()).is_err());

        let mut bad = original;
        bad["nodes"][a.0.to_string()]["id"] = serde_json::json!(b.0);
        assert!(Graph::from_json(&bad.to_string()).is_err());
    }

    #[test]
    fn invalid_geometry_cannot_be_saved() {
        let mut graph = Graph::new();
        let a = add_node(&mut graph, "A");
        graph.node_mut(a).unwrap().position.x = f32::INFINITY;
        assert!(graph.to_json().is_err());
    }
}
