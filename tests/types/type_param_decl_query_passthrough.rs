//! §6.20.3, §23.10: a type parameter's actual is a type of the instantiating
//! scope. `mid #(.T(logic [$bits(a)-1:0]))` passes T on to `inner #(.T(T))`;
//! the `$bits(a)` was left in the type and evaluated again in mid's scope,
//! where `a` is not declared, so inner's T was one bit wide.

fn width(src: &str, name: &str) -> Option<u32> {
    let mut m = xezim_core::parse_and_elaborate_multi(
        &[src.to_string()],
        Some("top"),
        &[],
        &["t.sv".to_string()],
        &[],
    )
    .expect("elaborate")
    .1;
    m.materialize_pending();
    m.signals.get(name).map(|s| s.width)
}

const LEVELS: &str = r#"
module inner #(parameter type T = logic) (input T i, output T o);
  T v;
  assign o = i;
endmodule
module mid #(parameter type T = logic) (input T i, output T o);
  T v;
  inner #(.T(T)) u (.i(i), .o(o));
endmodule
"#;

#[test]
fn type_of_a_net_uses_the_instantiating_scopes_packed_fields() {
    // §6.23, §6.20.3: both named and positional actuals use the parent's
    // declared type. Two instances of the same parent have different widths.
    let src = r#"
module inner #(parameter type T = logic [7:0]);
  T saved;
endmodule
module mid #(parameter W=12);
  typedef struct packed { logic [W-1:0] data; logic flag; } word_t;
  wire word_t item;
  inner #(.T(type(item))) a();
  inner #(type(item)) b();
endmodule
module top;
  mid #(12) left();
  mid #(17) right();
endmodule
"#;
    for (instance, expected) in [("left", 13), ("right", 18)] {
        for child in ["a", "b"] {
            let name = format!("{instance}.{child}.saved");
            assert_eq!(width(src, &name), Some(expected), "{name}");
        }
    }
}

#[test]
fn a_type_actual_keeps_the_parent_class_specialization() {
    // §6.20.3, §6.23, §8.25: both forms refer to the enclosing
    // instance's specialization, whose parameter is hidden in the child.
    let src = r#"
package defs;
  class formats #(parameter int N=3);
    typedef struct packed { logic [N-1:0] payload; logic flag; } word_t;
  endclass
endpackage
module inner #(parameter type T = logic);
  T saved;
endmodule
module mid #(parameter int W=10);
  import defs::*;
  typedef formats#(W) local_t;
  wire local_t::word_t value;
  inner #(.T(type(value))) a();
  inner #(local_t::word_t) b();
endmodule
module top;
  mid #(12) left();
  mid #(17) right();
endmodule
"#;
    for (instance, expected) in [("left", 13), ("right", 18)] {
        for child in ["a", "b"] {
            let path = format!("{instance}.{child}.saved");
            assert_eq!(width(src, &path), Some(expected), "{path}");
        }
    }
}

#[test]
fn unpacked_class_type_actuals_keep_their_storage_shape() {
    // §6.20.3, §7.4, §8.25: the shape used to declare storage must
    // match the dimensions used by the constant array queries.
    let src = r#"
class formats #(int W=1, int N=2);
  typedef logic [W-1:0] row_t [N];
endclass
module inner #(parameter type T = logic);
  T saved;
  logic [$size(T)-1:0] count;
endmodule
module mid #(parameter int W=12, N=3);
  typedef formats#(W,N) local_t;
  inner #(local_t::row_t) u();
endmodule
module top;
  mid #(7,5) a();
  mid #(13,4) b();
  inner #(bit [5:0]) c();
endmodule
"#;
    let mut m = xezim_core::parse_and_elaborate_multi(
        &[src.to_string()],
        Some("top"),
        &[],
        &["t.sv".to_string()],
        &[],
    )
    .expect("elaborate")
    .1;
    m.materialize_pending();
    for (inst, n, w) in [("a.u", 5, 7), ("b.u", 4, 13)] {
        assert_eq!(m.signals[&format!("{inst}.count")].width, n);
        let key = format!("{inst}.saved");
        assert_eq!(m.arrays.get(&key), Some(&(0, i64::from(n) - 1, w)), "{key}");
    }
    assert!(!m.arrays.contains_key("c.saved"));
    assert_eq!(m.signals["c.saved"].width, 6);
}

#[test]
fn type_of_a_packed_variable_passes_through_a_type_parameter() {
    let src = format!(
        "{LEVELS}
module top;
  logic [66:0] a, b;
  mid #(.T(type(a))) m (.i(a), .o(b));
endmodule
"
    );
    assert_eq!(width(&src, "m.v"), Some(67));
    assert_eq!(width(&src, "m.u.v"), Some(67));
}

#[test]
fn bits_of_a_variable_reaches_the_grandchild() {
    let src = format!(
        "{LEVELS}
module top;
  logic [7:0] a, b;
  mid #(.T(logic [$bits(a)-1:0])) m (.i(a), .o(b));
endmodule
"
    );
    assert_eq!(width(&src, "m.v"), Some(8));
    assert_eq!(width(&src, "m.u.v"), Some(8));
}

#[test]
fn bits_of_a_concatenation_reaches_the_grandchild() {
    let src = format!(
        "{LEVELS}
module top;
  logic       x;
  logic [2:0] y;
  logic [63:0] z;
  logic [67:0] q;
  mid #(.T(logic [$bits({{x, y, z}})-1:0])) m (.i({{x, y, z}}), .o(q));
endmodule
"
    );
    assert_eq!(width(&src, "m.u.v"), Some(68));
}

#[test]
fn size_of_an_unpacked_array_reaches_the_grandchild() {
    let src = format!(
        "{LEVELS}
module top;
  logic [3:0] arr [0:5];
  logic [5:0] p, q;
  mid #(.T(logic [$size(arr)-1:0])) m (.i(p), .o(q));
endmodule
"
    );
    assert_eq!(width(&src, "m.u.v"), Some(6));
}

#[test]
fn a_parameter_actual_still_folds() {
    let src = format!(
        "{LEVELS}
module top #(parameter int W = 12);
  logic [W-1:0] p, q;
  mid #(.T(logic [W-1:0])) m (.i(p), .o(q));
endmodule
"
    );
    assert_eq!(width(&src, "m.u.v"), Some(12));
}

/// `$bits` of the instantiating module's own type parameter, passed through
/// a module to its child.
#[test]
fn bits_of_a_type_parameter_reaches_the_grandchild() {
    let src = format!(
        "{LEVELS}
module cdc #(parameter type chan_t = logic) (input chan_t i, output chan_t o);
  mid #(.T(logic [$bits(chan_t)-1:0])) m (.i(i), .o(o));
endmodule
module top;
  typedef struct packed {{ logic [3:0] id; logic [31:0] addr; }} aw_t;
  aw_t a, b;
  cdc #(.chan_t(aw_t)) c (.i(a), .o(b));
endmodule
"
    );
    assert_eq!(width(&src, "c.m.v"), Some(36));
    assert_eq!(width(&src, "c.m.u.v"), Some(36));
}

#[test]
fn a_typedef_scope_retains_the_class_specialization_in_a_property() {
    // §6.18, §8.25: either alias names the same specialization, including
    // when an additional packed dimension appears on the reference.
    let src = r#"
package defs;
  class formats #(int W=8);
    typedef struct packed { logic [3:0] kind; logic [W-1:0] bits; } word_t;
  endclass
  typedef formats #(68) full_t;
  typedef full_t alias_t;
  class holder;
    full_t::word_t data;
    alias_t::word_t [1:0] pair;
  endclass
endpackage
module top;
  import defs::*;
  holder h;
endmodule
"#;
    let mut m = xezim_core::parse_and_elaborate_multi(
        &[src.to_string()],
        Some("top"),
        &[],
        &["t.sv".to_string()],
        &[],
    )
    .expect("elaborate")
    .1;
    m.materialize_pending();
    for (name, expected) in [("data", 72), ("pair", 144)] {
        let dt = &m.classes["holder"].property_types[name];
        for resolved in [
            xezim_core::elaborate::specialized_decl_type(dt, &m),
            xezim_core::elaborate::specialized_decl_type_in_design(dt, &m),
        ] {
            let width = resolved.as_ref().map(|ty| {
                xezim_core::elaborate::resolve_type_width(
                    ty,
                    Some(&m.parameters),
                    Some(&m.typedefs),
                )
            });
            assert_eq!(width, Some(expected), "{name}");
        }
    }
}

#[test]
fn unpacked_actual_bits_in_a_process_include_every_element() {
    // §6.20.3, §20.6.2: an unpacked type's bit-stream size includes
    // the fixed bounds, once, even in a deferred process body.
    let src = r#"
class formats #(int W=1, int N=2);
  typedef logic [W-1:0] row_t [N];
endclass
module leaf #(parameter type T=logic);
  T row;
  int total;
  initial total=$bits(T);
endmodule
module mid #(int W=7, int N=5);
  typedef formats#(W,N) shape_t;
  typedef logic [W-1:0] local_t [N][3:2];
  leaf #(shape_t::row_t) a();
  leaf #(.T(local_t)) b();
endmodule
module top;
  mid u();
  leaf #(bit [10:0]) c();
endmodule
"#;
    let mut m = xezim_core::parse_and_elaborate_multi(
        &[src.to_string()],
        Some("top"),
        &[],
        &["t.sv".to_string()],
        &[],
    )
    .expect("elaborate")
    .1;
    m.materialize_pending();
    let mut sizes = Vec::new();
    for block in &m.initial_blocks {
        let xezim_core::ast::stmt::StatementKind::BlockingAssign { rvalue, .. } = &block.stmt.kind
        else {
            panic!("expected a blocking assignment");
        };
        sizes.push(xezim_core::elaborate::const_eval_i64_with_params(rvalue, None).unwrap());
    }
    sizes.sort_unstable();
    assert_eq!(sizes, [11, 35, 70]);
    assert_eq!(m.arrays.get("u.a.row"), Some(&(0, 4, 7)));
    // Storage records the lower and upper addresses of each dimension.
    assert_eq!(m.arrays_2d.get("u.b.row"), Some(&((0, 4), (2, 3), 7)));
    assert!(!m.arrays.contains_key("c.row"));
}

#[test]
fn root_net_retains_specialized_struct_fields() {
    // §6.6, §6.23, §7.2.1, §8.25: a class alias can supply some of the
    // actuals and leave others at their defaults. The root wire and the port
    // typed via type(wire) must agree even on the offsets of individual fields.
    let src = r#"
package stencils;
  class stencil #(int H=5, B=9, L=4);
    typedef struct packed { logic [H-1:0] hi; logic [L-1:0] lo; } pattern;
  endclass
endpackage
module see #(parameter type T=logic)(input wire T a);
endmodule
module top;
  import stencils::*;
  localparam W=12;
  typedef stencil#(W, 2) style;
  wire style::pattern sign;
  see #(.T(type(sign))) s(sign);
endmodule
"#;
    let mut m = xezim_core::parse_and_elaborate_multi(
        &[src.to_string()],
        Some("top"),
        &[],
        &["t.sv".to_string()],
        &[],
    )
    .expect("elaborate")
    .1;
    m.materialize_pending();
    for name in ["sign", "s.a"] {
        assert_eq!(m.signals.get(name).unwrap().width, 16, "{name}");
        let fields = m.packed_struct_fields.get(name).unwrap();
        for (field, expected) in [("hi", (4, 12)), ("lo", (0, 4))] {
            let (_, offset, width) = fields.iter().find(|(n, _, _)| n == field).unwrap();
            assert_eq!((*offset, *width), expected, "{name}.{field}");
        }
    }
}

#[test]
fn root_net_retains_specialized_unpacked_dimensions() {
    // §6.6, §7.4.2, §8.25: the dimensions on a declarator are outside
    // the ones in the class typedef. The packed width is per element.
    for bounds in ["[0:N-1]", "[N]"] {
        let src = format!(
            r#"
class stripe #(int W=8, N=2);
  typedef logic [W-1:0] row {bounds};
endclass
module top;
  typedef stripe#(7,5) strip;
  wire strip::row paint, swatch[3:2];
endmodule
"#
        );
        let mut m = xezim_core::parse_and_elaborate_multi(
            &[src],
            Some("top"),
            &[],
            &["t.sv".to_string()],
            &[],
        )
        .expect("elaborate")
        .1;
        m.materialize_pending();
        assert_eq!(m.arrays.get("paint"), Some(&(0, 4, 7)), "{bounds}");
        assert_eq!(
            m.arrays_2d.get("swatch"),
            Some(&((2, 3), (0, 4), 7)),
            "{bounds}"
        );
    }
}
