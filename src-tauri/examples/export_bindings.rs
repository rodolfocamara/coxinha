fn main() {
    let content =
        coxinha_lib::typescript_bindings(&coxinha_lib::build_specta()).expect("export IPC types");
    std::fs::write(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../src/lib/bindings.ts"),
        content,
    )
    .expect("write IPC bindings");
}
