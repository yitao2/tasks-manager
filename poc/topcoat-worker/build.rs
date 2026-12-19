//! TeamWork POC 的编译期测试路由开关。

fn main() {
    println!("cargo:rustc-check-cfg=cfg(poc_session_tests)");
    println!("cargo:rerun-if-env-changed=TEAMWORK_POC_SESSION_TESTS");

    if std::env::var("TEAMWORK_POC_SESSION_TESTS").as_deref() == Ok("1") {
        println!("cargo:rustc-cfg=poc_session_tests");
    }
}
