//#[path = "ui/pair_split.rs"]
//#[allow(dead_code)]
//mod _edit_tmp;

// $env:TRYBUILD="overwrite"; cargo test --test ui; Remove-Item Env:TRYBUILD

#[test]
fn ui() {
    let t = trybuild::TestCases::new();
    // const アサートを使っているため、cargo build を走らせるためにダミーのテストを配置
    t.pass("tests/ui/pass_dummy.rs");
    t.compile_fail("tests/ui/narrow.rs");
    t.compile_fail("tests/ui/pair_split.rs");
    t.compile_fail("tests/ui/run.rs");
    t.compile_fail("tests/ui/split.rs");
    t.compile_fail("tests/ui/store.rs");
}
