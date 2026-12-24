//! Entrada do programa.
fn main() {
    if let Err(error) = luma_control::run() {
        eprintln!("Luma Control não abriu: {error}");
        std::process::exit(1);
    }
}
