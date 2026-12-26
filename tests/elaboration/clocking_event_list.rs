//! IEEE 1800-2023 §14.3 and §9.4.2: every term of a clocking event
//! contributes to the same clock, including changes of a vector.

use xezim_core::ast::stmt::{Edge, EventControl, StatementKind, TimingControl};

#[test]
fn compound_clocks_use_all_terms_in_their_own_instance() {
    let src = r#"
interface sampling(input bit a, b);
  logic [3:0] count;
  bit enabled;
  clocking cb @(posedge a or negedge b iff enabled, count);
    input count;
  endclocking
endinterface
module top;
  bit x, y;
  sampling left(x, y), right(y, x);
endmodule"#;
    let (_, model) = xezim_core::parse_and_elaborate_multi(
        &[src.to_string()],
        Some("top"),
        &[],
        &["top.sv".into()],
        &[],
    )
    .expect("elaborate");
    let left = &model.clocking_blocks["left.cb"];
    let right = &model.clocking_blocks["right.cb"];
    let clock = |c: &xezim_core::ast::decl::ClockingDeclaration| {
        assert_eq!(c.clock_edge, Some(Edge::Edge));
        let name = &c.clock_signal.as_ref().unwrap().name;
        assert_eq!(model.signals[name].width, 1);
        name.clone()
    };
    assert_ne!(clock(left), clock(right));
    assert_eq!(model.always_blocks.len(), 2);
    for block in &model.always_blocks {
        let StatementKind::TimingControl {
            control: TimingControl::Event(EventControl::EventExpr(events)),
            ..
        } = &block.stmt.kind
        else {
            panic!("expected a clock event");
        };
        assert_eq!(events.len(), 3);
        assert_eq!(events[0].edge, Some(Edge::Posedge));
        assert_eq!(events[1].edge, Some(Edge::Negedge));
        assert!(events[1].iff.is_some());
        assert_eq!(events[2].edge, None);
    }
}
