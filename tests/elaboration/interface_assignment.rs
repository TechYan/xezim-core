//! IEEE 1800-2023 §25.9, §6.22.1: an interface instance must match the
//! parameterization of the virtual interface to which it is assigned.

fn elaborate(body: &str) -> Result<(), String> {
    let src = format!(
        r#"
interface bus #(parameter type T = byte, parameter int N = 1) ();
  T data;
  logic [N-1:0] keep;
  modport tx(output data, keep);
endinterface
interface other(); endinterface
module top;
  typedef int word_t;
  localparam int K = 3;
  bus #(int, K) lane();
  virtual bus #(.N(K), .T(word_t)).tx same;
  {body}
endmodule"#
    );
    xezim_core::parse_and_elaborate_multi(&[src], Some("top"), &[], &["top.sv".into()], &[])
        .map(|_| ())
}

#[test]
fn reject_distinct_interface_specializations() {
    for (ty, why) in [
        ("bus #(int, 1).tx", "N"),
        ("bus #(byte, 3)", "T"),
        ("bus #(.N(3))", "T"),
        ("bus #(word_t)", "N"),
        ("other", "other"),
    ] {
        let err = elaborate(&format!("virtual {ty} dest; initial dest = lane;")).unwrap_err();
        assert!(
            err.contains("virtual interface") && err.contains(why),
            "{err}"
        );
    }
}

#[test]
fn accept_equivalent_specializations_and_respect_local_shadowing() {
    elaborate(
        r#"
  virtual bus #(int, 1 + 2).tx target;
  virtual bus incompatible;
  initial begin
    same = lane;
    target = lane;
    incompatible = null;
    begin
      int lane;
      lane = 1;
    end
    begin
      virtual bus #(int, 3) incompatible;
      incompatible = lane;
    end
  end"#,
    )
    .unwrap();
}
