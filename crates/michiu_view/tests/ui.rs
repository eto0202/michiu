//#[path = "ui/narrow_temporary_chain.rs"]
//#[allow(dead_code)]
//mod _edit_tmp;

// $env:TRYBUILD="overwrite"; cargo test --test ui; Remove-Item Env:TRYBUILD

#[test]
#[cfg_attr(miri, ignore)]
fn ui() {
    let t = trybuild::TestCases::new();
    // const アサートを使っているため、cargo build を走らせるためにダミーのテストを配置
    t.pass("tests/ui/pass_dummy.rs");
    t.compile_fail("tests/ui/narrow.rs");
    t.compile_fail("tests/ui/pair_split.rs");
    t.compile_fail("tests/ui/run.rs");
    t.compile_fail("tests/ui/split.rs");
    t.compile_fail("tests/ui/store.rs");
    t.compile_fail("tests/ui/derive_store.rs");
    t.compile_fail("tests/ui/conflict.rs");
    t.compile_fail("tests/ui/view_fn.rs");
    t.compile_fail("tests/ui/view_fn_conflict.rs");
    t.compile_fail("tests/ui/view_fn_method.rs");
    t.compile_fail("tests/ui/view_fn_type_check.rs");
    t.compile_fail("tests/ui/visit_fail.rs");
    t.compile_fail("tests/ui/borrow_mut_conflict.rs");
    t.compile_fail("tests/ui/narrow_temporary_chain.rs");
}
