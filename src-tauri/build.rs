include!("../crates/analysis/link_ggml.rs");

fn main() {
    link_ggml(std::env::var("DEP_NUZKY_GGML_DIR").ok(), Some("../lib/Breezetake"));
    tauri_build::build();
}
