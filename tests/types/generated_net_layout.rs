//! §6.6, §7.2.1, §7.4 and §27.5. A generated net needs the same
//! declaration and element shape as a net at module scope.

fn design(src: &str) -> xezim_core::elaborate::ElaboratedModule {
    let mut module = xezim_core::parse_and_elaborate_multi(
        &[src.to_string()],
        Some("top"),
        &[],
        &["layout.sv".to_string()],
        &[],
    )
    .expect("elaborate")
    .1;
    module.materialize_pending();
    module
}

#[test]
fn conditional_net_keeps_the_packed_field_offsets() {
    let m = design(
        r#"
typedef struct packed { logic [2:0] page; logic [4:0] slot; } index_t;
module top;
  wire index_t ref_net;
  if (1) begin : shelf
    wire index_t entry;
  end
endmodule
"#,
    );
    let reference = m.packed_struct_fields.get("ref_net").unwrap();
    assert_eq!(m.signals.get("shelf.entry").unwrap().width, 8);
    assert_eq!(m.packed_struct_fields.get("shelf.entry"), Some(reference));
    assert!(m.var_decl_types.contains_key("shelf.entry"));
}

#[test]
fn each_generated_net_uses_its_own_packed_ranges() {
    let m = design(
        r#"
module top;
  for (genvar k=0; k<2; k++) begin : row
    wire [1:2][k+3:0] cells;
  end
endmodule
"#,
    );
    for k in 0..2 {
        let key = format!("row[{k}].cells");
        assert_eq!(m.signals.get(&key).unwrap().width, 2 * (k + 4));
        assert_eq!(m.packed_signal_elem_widths.get(&key), Some(&(k + 4)));
        assert_eq!(
            m.packed_full_dims.get(&key).unwrap().as_slice(),
            &[(1, 2), (i64::from(k) + 3, 0)]
        );
    }
}

#[test]
fn generated_fixed_net_arrays_retain_their_element_type_and_order() {
    let m = design(
        r#"
typedef struct packed { logic [2:0] page; logic [4:0] slot; } index_t;
module top;
  if (1) begin : shelf
    wire index_t entry[3:2], pile[0:1][5:4];
  end
endmodule
"#,
    );
    assert_eq!(m.arrays.get("shelf.entry"), Some(&(2, 3, 8)));
    assert_eq!(m.arrays_2d.get("shelf.pile"), Some(&((0, 1), (4, 5), 8)));
    assert!(m.descending_arrays.contains("shelf.entry"));
    assert!(m.var_decl_types.contains_key("shelf.entry"));
    assert!(m.packed_struct_fields.contains_key("shelf.entry"));
}
