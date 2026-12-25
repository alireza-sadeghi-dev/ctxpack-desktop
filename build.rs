fn main() {
    if let Err(err) = slint_build::compile("ui/app.slint") {
        eprintln!("failed to compile ui/app.slint: {err}");
        std::process::exit(1);
    }
}
