fn main() {
    let language = specta_typescript::Typescript::default()
        .bigint(specta_typescript::BigIntExportBehavior::Number)
        .header("// @ts-nocheck\n/* eslint-disable */\n");
    let content = coxinha_lib::build_specta()
        .export_str(language)
        .expect("export IPC types");
    std::fs::write(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../src/lib/bindings.ts"),
        content
            .lines()
            .map(str::trim_end)
            .collect::<Vec<_>>()
            .join("\n")
            + "\n",
    )
    .expect("write IPC bindings");
}
