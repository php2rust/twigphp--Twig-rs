//! NodeTraverserTest.php. Names and assertions are PHPUnit's. A
//! `NodeTraverserTestNode` is a list node with a `name` attribute.
//!
//! Upstream: twig/twig tests/NodeTraverserTest.php

use std::cell::RefCell;
use std::rc::Rc;

use twig::node::{Attr, Key, Node};
use twig::node_visitor::{NodeVisitor, traverse};
use twig::{Environment, Error};

type Log = Rc<RefCell<Vec<String>>>;

/// `new NodeTraverserTestNode($name, $nodes)`.
fn node(name: &str, nodes: Vec<(Key, Node)>) -> Node {
    let node = Node::nodes(nodes, 0);
    node.set_attr("name", Attr::str(name));
    node
}

fn name_of(node: &Node) -> String {
    String::from_utf8(node.attr_bytes("name").unwrap()).unwrap()
}

/// `NodeTraverserTestVisitor`.
struct TestVisitor {
    name: &'static str,
    priority: i64,
    log: Log,
    on_enter: Box<dyn Fn(Node) -> Node>,
    on_leave: Box<dyn Fn(Node) -> Option<Node>>,
}

impl TestVisitor {
    fn new(name: &'static str, priority: i64, log: &Log) -> Self {
        Self {
            name,
            priority,
            log: Rc::clone(log),
            on_enter: Box::new(|node| node),
            on_leave: Box::new(Some),
        }
    }
}

impl NodeVisitor for TestVisitor {
    fn enter_node(&mut self, node: Node, _env: &Environment) -> Result<Node, Error> {
        self.log
            .borrow_mut()
            .push(format!("{} enters {}", self.name, name_of(&node)));
        Ok((self.on_enter)(node))
    }

    fn leave_node(&mut self, node: Node, _env: &Environment) -> Result<Option<Node>, Error> {
        self.log
            .borrow_mut()
            .push(format!("{} leaves {}", self.name, name_of(&node)));
        Ok((self.on_leave)(node))
    }

    fn priority(&self) -> i64 {
        self.priority
    }
}

#[test]
fn testVisitorsTraverseTheWholeTreeOneAfterTheOtherByPriority() {
    let log = Log::default();
    let tree = node(
        "root",
        vec![
            ("a".into(), node("a", Vec::new())),
            (
                "b".into(),
                node("b", vec![(0_i64.into(), node("c", Vec::new()))]),
            ),
        ],
    );
    let mut visitors: Vec<Box<dyn NodeVisitor>> = vec![
        Box::new(TestVisitor::new("late", 10, &log)),
        Box::new(TestVisitor::new("early", -10, &log)),
        Box::new(TestVisitor::new("middle", 0, &log)),
    ];

    let traversed = traverse(&Environment::default(), &mut visitors, tree.clone()).unwrap();

    assert!(tree.ptr_eq(&traversed));
    let expected: Vec<String> = ["early", "middle", "late"]
        .iter()
        .flat_map(|visitor| {
            [
                "enters root",
                "enters a",
                "leaves a",
                "enters b",
                "enters c",
                "leaves c",
                "leaves b",
                "leaves root",
            ]
            .map(|step| format!("{visitor} {step}"))
        })
        .collect();
    assert_eq!(expected, *log.borrow());
}

#[test]
fn testVisitorsCanReplaceAndRemoveNodes() {
    let log = Log::default();
    let tree = node(
        "root",
        vec![
            (
                "replacedOnEnter".into(),
                node("old", vec![(0_i64.into(), node("old child", Vec::new()))]),
            ),
            ("removed".into(), node("removed", Vec::new())),
            ("replacedOnLeave".into(), node("leaving", Vec::new())),
        ],
    );

    let mut visitor = TestVisitor::new("visitor", 0, &log);
    visitor.on_enter = Box::new(|entered| {
        if name_of(&entered) == "old" {
            node("new", vec![(0_i64.into(), node("new child", Vec::new()))])
        } else {
            entered
        }
    });
    visitor.on_leave = Box::new(|left| match name_of(&left).as_str() {
        "removed" => None,
        "leaving" => Some(node("left", Vec::new())),
        _ => Some(left),
    });

    traverse(
        &Environment::default(),
        &mut [Box::new(visitor)],
        tree.clone(),
    )
    .unwrap();

    assert_eq!(
        [
            "visitor enters root",
            "visitor enters old",
            "visitor enters new child",
            "visitor leaves new child",
            "visitor leaves new",
            "visitor enters removed",
            "visitor leaves removed",
            "visitor enters leaving",
            "visitor leaves leaving",
            "visitor leaves root",
        ]
        .as_slice(),
        *log.borrow()
    );
    let children: Vec<(Vec<u8>, String)> = tree
        .children()
        .iter()
        .map(|(key, child)| (key.to_php_string(), name_of(child)))
        .collect();
    assert_eq!(
        [
            (b"replacedOnEnter".to_vec(), "new".to_owned()),
            (b"replacedOnLeave".to_vec(), "left".to_owned()),
        ]
        .as_slice(),
        children
    );
}

#[test]
fn testChildrenAreTheOnesTheNodeHadAfterBeingEntered() {
    let log = Log::default();
    let tree = node(
        "root",
        vec![
            ("a".into(), node("a", Vec::new())),
            ("b".into(), node("b", Vec::new())),
        ],
    );

    let mut visitor = TestVisitor::new("visitor", 0, &log);
    let root = tree.clone();
    visitor.on_enter = Box::new(move |entered| {
        if entered.ptr_eq(&root) {
            root.set_node("c", node("c", Vec::new())).unwrap();
        } else if name_of(&entered) == "a" {
            root.remove_node("b");
            root.set_node("d", node("d", Vec::new())).unwrap();
        }
        entered
    });

    traverse(
        &Environment::default(),
        &mut [Box::new(visitor)],
        tree.clone(),
    )
    .unwrap();

    assert_eq!(
        [
            "visitor enters root",
            "visitor enters a",
            "visitor leaves a",
            "visitor enters b",
            "visitor leaves b",
            "visitor enters c",
            "visitor leaves c",
            "visitor leaves root",
        ]
        .as_slice(),
        *log.borrow()
    );
    let keys: Vec<Vec<u8>> = tree
        .children()
        .iter()
        .map(|(key, _)| key.to_php_string())
        .collect();
    assert_eq!(
        [b"a".to_vec(), b"c".to_vec(), b"d".to_vec()].as_slice(),
        keys
    );
}
