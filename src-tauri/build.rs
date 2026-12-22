include!("../crates/analysis/link_ggml.rs");

fn main() {
    link_ggml(std::env::var("DEP_NUZKY_GGML_DIR").ok(), Some("../lib/Talking Cut"));
    tauri_build::build();
}
