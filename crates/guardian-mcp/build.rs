//! Links the Visual C++ runtime into guardian-mcp on Windows, as tauri-build does for the app,
//! so it starts on a computer without the VC++ redistributable (ADR 0027).

fn main() {
    static_vcruntime::metabuild();
}
