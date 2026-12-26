//! §6.20.3, §8.25: a class specialization may name a module type
//! parameter. Its actual type must outlive the inlining of that instance.

use xezim_core::ast::{
    expr::{ExprKind, Expression},
    stmt::StatementKind,
    types::DataType,
};

fn actual(expr: &Expression) -> &str {
    match &expr.kind {
        ExprKind::Ident(id) => &id.path[0].name.name,
        ExprKind::NamedArg(arg) => actual(arg.expr.as_ref().unwrap()),
        ExprKind::TypeLiteral(ty) => match ty.as_ref() {
            DataType::TypeReference { name, .. } => &name.name.name,
            _ => panic!("expected a type name, got {ty:?}"),
        },
        other => panic!("expected a type argument, got {other:?}"),
    }
}

fn argument(dt: &DataType) -> &str {
    let DataType::TypeReference { type_args, .. } = dt else {
        panic!("expected a specialized class, got {dt:?}");
    };
    actual(&type_args[0])
}

fn design() -> xezim_core::ElaboratedModule {
    let src = r#"
package pkg;
  class writer #(type ITEM = byte); endclass
endpackage
module wrap #(parameter type T = int);
  import pkg::*;
  typedef writer#(T) writer_t;
  writer#(.ITEM(T)) member;
  initial begin
    writer#(T) local_writer;
    local_writer = new;
  end
endmodule
module top;
  typedef struct packed { logic [39:0] code; logic flag; } wide_t;
  wrap #(.T(wide_t)) a();
  wrap #(.T(byte)) b();
endmodule"#;
    let mut model = xezim_core::parse_and_elaborate_multi(
        &[src.to_string()],
        Some("top"),
        &[],
        &["top.sv".into()],
        &[],
    )
    .expect("elaborate")
    .1;
    model.materialize_pending();
    model
}

#[test]
fn typedef_arguments_keep_the_instance_type() {
    let model = design();
    for (scope, width) in [("a", 41), ("b", 8)] {
        let arg = argument(&model.typedef_types[&format!("{scope}.writer_t")]);
        assert_eq!(arg, format!("{scope}.T"));
        assert_eq!(model.typedefs[arg], width);
    }
}

#[test]
fn named_arguments_on_a_module_variable_keep_the_instance_type() {
    let model = design();
    for scope in ["a", "b"] {
        let args = &model.class_type_args[&format!("{scope}.member")];
        assert_eq!(actual(&args[0]), format!("{scope}.T"));
    }
}

#[test]
fn process_local_arguments_keep_the_instance_type() {
    let model = design();
    let mut args = Vec::new();
    for block in &model.initial_blocks {
        let StatementKind::SeqBlock { stmts, .. } = &block.stmt.kind else {
            panic!()
        };
        let StatementKind::VarDecl { data_type, .. } = &stmts[0].kind else {
            panic!()
        };
        args.push(argument(data_type));
    }
    args.sort_unstable();
    assert_eq!(args, ["a.T", "b.T"]);
}
