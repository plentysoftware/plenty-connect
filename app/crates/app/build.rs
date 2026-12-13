fn main() {
    let config = slint_build::CompilerConfiguration::new().with_library_paths(
        std::collections::HashMap::from([("plenty".to_string(), plenty_ui::slint_dir())]),
    );
    if let Err(e) = slint_build::compile_with_config("ui/connect.slint", config) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
