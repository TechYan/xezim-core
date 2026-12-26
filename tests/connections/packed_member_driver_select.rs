//! §6.6.1, §7.2.1, §11.5.1: overlapping member selects share resolution
//! with a whole-net driver. A disjoint pair remains separate.

fn driver_counts(extra: &str) -> (usize, usize) {
    let src = format!(
        r#"
module top;
  typedef struct packed {{ logic [6:2] a; logic [1:4] b; }} fields_t;
  wire fields_t pins;
  bit en;
  assign pins.a[2]=en ? 1'b0 : 1'bz;
  assign pins.b[1 +: 2]=en ? 2'b11 : 2'bzz;
  {extra}
endmodule
"#
    );
    let mut m =
        xezim_core::parse_and_elaborate_multi(&[src], Some("top"), &[], &["t.sv".to_string()], &[])
            .expect("elaborate")
            .1;
    m.materialize_pending();
    let whole = m
        .continuous_assigns
        .iter()
        .filter(|ca| ca.lhs_ident_name().as_deref() == Some("pins"))
        .count();
    (m.continuous_assigns.len(), whole)
}

#[test]
fn member_select_drivers_are_widened_only_on_overlap() {
    assert_eq!(driver_counts(""), (2, 0));
    assert_eq!(driver_counts("assign pins='0;"), (1, 1));
}
