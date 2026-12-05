use super::*;

fn bot(id: NodeId, bot: i64) -> Node {
    Node {
        id,
        x: 0.0,
        y: 0.0,
        kind: Kind::Bot {
            bot,
            task: format!("task {id}"),
            files: false,
        },
    }
}

fn check(id: NodeId) -> Node {
    Node {
        id,
        x: 0.0,
        y: 0.0,
        kind: Kind::Check {
            judge: Judge::Bot { bot: 1 },
            condition: "ok".into(),
        },
    }
}

/// trigger 1 → 2 → {3, 4} → 5
fn diamond() -> Graph {
    let mut g = Graph::new();
    g.nodes.extend([bot(2, 1), bot(3, 1), bot(4, 2), bot(5, 1)]);
    for (a, b) in [(1, 2), (2, 3), (2, 4), (3, 5), (4, 5)] {
        g.connect(a, b, None).unwrap();
    }
    g
}

// FR-wf-11
#[test]
fn lines_that_break_a_rule_are_refused_with_the_reason() {
    let mut g = diamond();
    assert_eq!(g.connect(3, 3, None), Err(Invalid::ToItself));
    assert_eq!(g.connect(2, 3, None), Err(Invalid::Twice));
    assert_eq!(g.connect(3, 1, None), Err(Invalid::IntoTrigger));
    assert_eq!(g.connect(5, 2, None), Err(Invalid::Circle));
    assert_eq!(g.connect(2, 9, None), Err(Invalid::NoSuchCard(9)));
    assert_eq!(g.connect(3, 4, Some(Port::No)), Err(Invalid::PortNotCheck));
    assert_eq!(g.edges.len(), 5, "nothing was drawn");
    assert_eq!(Invalid::Circle.code(), "flow_line_circle");
}

// FR-wf-11
#[test]
fn a_condition_has_two_ways_out() {
    let mut g = Graph::new();
    g.nodes.extend([check(2), bot(3, 1), bot(4, 1)]);
    g.connect(1, 2, None).unwrap();
    g.connect(2, 3, Some(Port::Yes)).unwrap();
    g.connect(2, 4, Some(Port::No)).unwrap();
    assert_eq!(g.lines_out(2)[1].way(), Port::No);
    assert!(g.check().is_ok());
}

// FR-wf-4
#[test]
fn there_is_one_trigger_and_it_cannot_be_removed() {
    let mut g = diamond();
    assert_eq!(g.remove(1), Err(Invalid::TriggerStays));
    g.remove(3).unwrap();
    assert!(g.edges.iter().all(|e| e.from != 3 && e.to != 3));
    g.nodes.push(Node {
        id: 9,
        x: 0.0,
        y: 0.0,
        kind: Kind::Trigger {
            on: On::Manual,
            rule: None,
            missed: Missed::Once,
        },
    });
    assert_eq!(g.check(), Err(Invalid::TwoTriggers));
    g.nodes.retain(|n| !matches!(n.kind, Kind::Trigger { .. }));
    assert_eq!(g.check(), Err(Invalid::NoTrigger));
}

#[test]
fn a_saved_picture_with_a_bad_line_or_number_is_refused() {
    let mut g = diamond();
    g.edges.push(Edge {
        from: 5,
        to: 2,
        port: None,
    });
    assert_eq!(g.check(), Err(Invalid::Circle));
    let mut g = diamond();
    g.notes.push(Note {
        id: 3,
        ..Note::default()
    });
    assert_eq!(g.check(), Err(Invalid::SameNumber(3)));
    assert_eq!(diamond().next_id(), 6);
}

#[test]
fn the_picture_reads_back_from_json() {
    let mut g = diamond();
    g.nodes.push(check(6));
    g.connect(5, 6, None).unwrap();
    g.notes.push(Note {
        id: 7,
        kind: NoteKind::Sticky,
        text: "hi".into(),
        ..Note::default()
    });
    let text = serde_json::to_string(&g).unwrap();
    assert!(text.contains(r#""type":"bot""#), "{text}");
    assert_eq!(serde_json::from_str::<Graph>(&text).unwrap(), g);
}

// FR-sch-1: a schedule is a workflow whose trigger has a time rule
#[test]
fn a_scheduled_trigger_needs_a_right_rule() {
    let mut g = Graph::new();
    g.nodes.push(bot(2, 1));
    g.connect(1, 2, None).unwrap();
    assert!(g.check().is_ok());
    assert!(g.schedule().is_none());
    let json = r#"{"type":"trigger","on":"schedule","rule":{"freq":"days","time":"07:30"},"missed":"skip"}"#;
    g.nodes[0].kind = serde_json::from_str(json).unwrap();
    assert!(g.check().is_ok());
    let (rule, missed) = g.schedule().unwrap();
    assert_eq!((rule.time.as_str(), missed), ("07:30", Missed::Skip));
    g.nodes[0].kind = serde_json::from_str(r#"{"type":"trigger","on":"schedule"}"#).unwrap();
    assert_eq!(g.check(), Err(Invalid::RuleMissing));
    let bad = r#"{"type":"trigger","on":"schedule","rule":{"freq":"weeks","time":"09:00"}}"#;
    g.nodes[0].kind = serde_json::from_str(bad).unwrap();
    assert_eq!(g.check(), Err(Invalid::RuleNoDays));
    // an old manual trigger still reads, with missed runs caught up by default
    let old: Kind = serde_json::from_str(r#"{"type":"trigger","on":"manual"}"#).unwrap();
    assert!(matches!(
        old,
        Kind::Trigger {
            on: On::Manual,
            rule: None,
            missed: Missed::Once
        }
    ));
}
